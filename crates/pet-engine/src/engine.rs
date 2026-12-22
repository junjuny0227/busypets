//! 엔진: hook 요청을 해석해 세션 상태, 수정 범위, 충돌, 경고를 묶는다(계획 2 Task 13).
//!
//! 스레드 구조(`crate::start_with`):
//! - 연결 스레드(`pet_ipc::Server`): `handle`. 수정 직전 요청은 캐시만 보고 곧바로 답한다.
//!   `Capability::PostEditWarning` 연결부(Antigravity)는 수정 직전 대신 수정이 끝난 요청에 같은 규칙으로
//!   캐시만 보고 경고를 답한다(그 이벤트도 아래처럼 큐에 넣는다).
//!   그 밖의 요청은 에이전트 pid만 정하고(hook을 띄운 셸이 살아 있을 때 `ps`) 이벤트 큐에 넣은 뒤
//!   빈 응답을 곧바로 준다. 수정 직전 요청의 상태 반영도 같은 큐에 넣는다.
//! - 이벤트 스레드 하나: 큐를 도착 순서(FIFO)로 처리한다. 헤드리스 판별, 레포 정보(git),
//!   Tracker 반영, 창 식별값(`WindowHint`), Touch, tree-sitter 미리 계산. 한 세션의 이벤트는 도착 순서대로 반영된다.
//! - tick 스레드, 재계산 스레드(머지 확인).
//!
//! `start_with` 없이 `Engine`을 직접 쓰면(테스트) `handle`이 큐를 부른 스레드에서 바로 비운다.
//!
//! 잠금 규칙: 큰 상태는 `state` 하나에 두고, git·tree-sitter·`ps` 호출은 어떤 잠금도 잡지 않은 채 한다.
//! 레포 정보 캐시(`repos`)와 tree-sitter 캐시(`functions`)는 각각 따로 잠그고 짧게만 잡는다.
//! 두 잠금을 겹쳐 잡지 않는다(`publish`·`subscribe`의 `last_sent` → `state`, `subscribers` 순서만 예외).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pet_agents::{Capability, Connector};
use pet_core::classify::BuildPatterns;
use pet_core::conflict::{Conflict, IgnoreRules, Touch, comparable, detect, levels_by_session};
use pet_core::event::{AgentId, CommonEvent, EventKind, SessionKey, ToolInfo, ToolKind};
use pet_core::session::{GuiApp, SessionInfo, Tracker, TrackerConfig};
use pet_core::view::{RepoLabel, SessionView, Snapshot, name_tags};
use pet_core::warning::{ConflictView, WarnPolicy, warning_text};
use pet_git::{
    GitError, RepoInfo, file_matches_head, function_spans, head_commit, head_contains,
    innermost_function, locate_lines, merge_conflict_files, merge_supported, relative_path,
    repo_info,
};
use pet_ipc::{HookReply, HookRequest, TERMINAL_ENV};

use crate::ack::{ActiveApp, app_ack_target};
use crate::config::AppConfig;
use crate::opened::{OPEN_SOURCE, OpenWatcher, Opened, is_app_data_dir};
use crate::touches::{FileFunctions, FunctionCache, TouchStore, repo_info_from_files};

/// 엔진 설정.
#[derive(Clone, Debug)]
pub struct EngineConfig {
    pub data_dir: PathBuf,
    /// 경고 머리글(`⚠ busypets:`).
    pub app_name: String,
    pub app: AppConfig,
    /// 수정 뒤 재계산 디바운스이자 주기 재계산 간격.
    pub recompute_ms: u64,
    /// 머지 확인 한 번이 이 시간을 넘은 레포는 주기 계산에서 뺀다.
    pub merge_slow_ms: u64,
}

impl EngineConfig {
    pub fn new(data_dir: PathBuf, app_name: String, app: AppConfig) -> EngineConfig {
        EngineConfig {
            data_dir,
            app_name,
            app,
            recompute_ms: 10_000,
            merge_slow_ms: 500,
        }
    }
}

/// 프로세스 하나의 부모 pid, 제어 터미널, 명령줄(`ps -o ppid=,tty=,args=`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcInfo {
    pub ppid: u32,
    /// `ttys003`. 터미널이 없으면(`??`) None.
    pub tty: Option<String>,
    pub args: String,
}

type ProcFn = Box<dyn Fn(u32) -> Option<ProcInfo> + Send + Sync>;
type GuiFn = Box<dyn Fn(u32) -> Option<GuiApp> + Send + Sync>;
type MergeFn = Box<dyn Fn(&Path, &Path) -> Result<Vec<String>, GitError> + Send + Sync>;
type RepoFn = Box<dyn Fn(&Path) -> Option<RepoInfo> + Send + Sync>;
/// pid의 시작 시각(없으면 None). `with_alive`.
type AliveFn = Box<dyn Fn(u32) -> Option<u64> + Send + Sync>;
type PairFile = (SessionKey, SessionKey, String);
/// (a, b, a의 worktree, b의 worktree)
type PairWorktrees = (SessionKey, SessionKey, PathBuf, PathBuf);
/// Touch 하나의 자리: (세션, worktree, 파일, 함수). `TouchStore`가 이 자리마다 하나만 둔다.
type TouchId = (SessionKey, PathBuf, String, Option<String>);

fn touch_id(t: &Touch) -> TouchId {
    (
        t.key.clone(),
        t.worktree.clone(),
        t.file.clone(),
        t.function.clone(),
    )
}

/// hook 명령을 띄우는 셸. hook의 부모가 이것이면 한 단계 위가 에이전트다.
const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "fish"];

/// GUI 앱을 찾아 부모를 따라 올라가는 최대 단계.
const MAX_ANCESTORS: usize = 32;

/// 에이전트 프로세스를 이만큼 이어서 못 찾으면(또는 다른 프로세스면) 세션을 끝낸다(tick 1초마다 한 번).
const DEAD_CHECKS: u8 = 2;

/// cwd별 레포 정보를 다시 조회하는 간격(`pet_git::RepoCache`와 같다).
const REPO_CACHE_MS: u64 = 5_000;

/// 경고를 판단하는 때: 수정 직전(`Capability::Full`) 또는 수정이 끝난 뒤(`Capability::PostEditWarning`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditPoint {
    Before,
    After,
}

/// 이벤트 큐의 일 하나.
enum Job {
    /// 수정 직전이 아닌 요청. `pid`는 큐에 넣기 전에 정한 에이전트 pid.
    Observe {
        conn: usize,
        req: HookRequest,
        ev: CommonEvent,
        pid: Option<u32>,
        now_ms: u64,
    },
    /// 이미 답한 수정 직전 요청의 상태 반영.
    PreEdit { ev: CommonEvent },
    /// 세션 열림 감시가 찾은 대화형 세션(첫 프롬프트 전).
    Open { o: Opened, now_ms: u64 },
    /// 완료 확인: 펫 클릭(세션 키, snapshot 키).
    Ack(SessionKey),
    /// 완료 확인: 앞 앱이 된 앱(그 앱에 확인 안 된 완료가 하나뿐일 때만).
    AckApp(ActiveApp),
}

/// 생존 확인 중인 에이전트 프로세스(snapshot 키마다).
#[derive(Clone, Copy, Debug)]
struct Track {
    pid: u32,
    /// 시작 시각. 처음 확인할 때 정한다(감시가 찾은 세션은 처음부터 안다).
    start: Option<u64>,
    misses: u8,
}

#[derive(Default)]
struct Events {
    jobs: VecDeque<Job>,
    /// 꺼낸 일을 처리하는 중.
    busy: bool,
    stop: bool,
}

/// 기본 프로세스 조회: `ps -o ppid=,tty=,args= -p <pid>`(macOS와 Linux에서 같다). 없으면 None.
pub fn default_proc_info(pid: u32) -> Option<ProcInfo> {
    let out = Command::new("ps")
        .args(["-o", "ppid=,tty=,args=", "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_ps_line(text.lines().find(|l| !l.trim().is_empty())?)
}

/// `ps -o ppid=,tty=,args=`의 한 줄. 터미널 없음(macOS `??`, Linux `?`)은 None.
fn parse_ps_line(line: &str) -> Option<ProcInfo> {
    let line = line.trim();
    let (ppid, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim_start();
    let (tty, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    Some(ProcInfo {
        ppid: ppid.parse().ok()?,
        tty: (!tty.is_empty() && !tty.chars().all(|c| c == '?')).then(|| tty.to_string()),
        args: args.trim().to_string(),
    })
}

/// 명령줄의 첫 낱말이 셸인가(`/bin/bash -c …`, 로그인 셸 `-zsh`).
fn is_shell(args: &str) -> bool {
    let first = args.split_whitespace().next().unwrap_or("");
    let base = first.rsplit('/').next().unwrap_or(first);
    SHELLS.contains(&base.trim_start_matches('-'))
}

fn ordered(x: &SessionKey, y: &SessionKey) -> (SessionKey, SessionKey) {
    if x < y {
        (x.clone(), y.clone())
    } else {
        (y.clone(), x.clone())
    }
}

fn ignore_rules(app: &AppConfig) -> IgnoreRules {
    match &app.ignore {
        Some(globs) => IgnoreRules {
            globs: globs.clone(),
        },
        None => IgnoreRules::default(),
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // 다른 스레드가 panic해도 상태는 계속 쓴다(hook 응답이 멈추지 않게).
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `state` 잠금 안의 모든 것.
struct State {
    app: AppConfig,
    ignore: IgnoreRules,
    tracker: Tracker,
    stale_ms: u64,
    touches: TouchStore,
    policy: WarnPolicy,
    /// merge-tree가 확인한 (a, b, 파일). 지금 겹친 파일만 남긴다.
    confirmed: HashSet<PairFile>,
    conflicts: Vec<Conflict>,
    /// 이벤트 키 → 에이전트 pid(처음 한 번 정한다).
    agent_pid: HashMap<SessionKey, u32>,
    /// 이벤트 키 → `interactive()` 결과(처음 한 번 부른다. 모르면 None을 기억).
    interactive: HashMap<SessionKey, Option<bool>>,
    /// pid → `proc_info` 결과.
    procs: HashMap<u32, Option<ProcInfo>>,
    /// Tracker가 다른 세션으로 보낸 이벤트 키(Copilot `call_…`, `/clear` 새 키) → snapshot 키.
    aliases: HashMap<SessionKey, SessionKey>,
    /// snapshot 키 → 세션 폴더의 레포 정보.
    session_repo: HashMap<SessionKey, Option<RepoInfo>>,
    /// 마지막으로 본 cwd별 레포 정보(수정 직전 경로는 git을 부르지 않으므로 이것을 쓴다).
    cwd_repo: HashMap<PathBuf, RepoInfo>,
    /// 끝 이벤트에 도구 정보가 없을 때 쓸 열린 수정 도구.
    pending_edit: HashMap<SessionKey, ToolInfo>,
    /// 머지 확인이 느린 레포(`repo_id`). 앱을 다시 켜면 비어 있다.
    slow_repos: HashSet<String>,
    /// 마지막 재계산 뒤 수정이 끝난 레포.
    edited_repos: HashSet<String>,
    /// Touch 자리 → 그 수정을 기록했을 때 worktree의 HEAD 커밋.
    /// 파일이 HEAD와 같아졌을 때 HEAD가 그대로면 되돌린 것이고, 바뀌었으면 커밋한 것이다.
    edit_heads: HashMap<TouchId, Option<String>>,
    /// snapshot 키 → 생존 확인 중인 에이전트 프로세스(`with_alive`가 있을 때만).
    track: HashMap<SessionKey, Track>,
}

impl State {
    /// Tracker에 넣고 이벤트가 들어간 세션의 snapshot 키(Tracker가 보낸 키)를 돌려준다.
    /// 버려졌으면 None. 이벤트 키와 다른 키로 갔으면(Copilot `call_…`, `/clear` 새 키) 별칭으로 기억한다.
    fn apply(&mut self, ev: &CommonEvent) -> Option<SessionKey> {
        let routed = self.tracker.apply(ev)?;
        if routed != ev.key {
            self.aliases.insert(ev.key.clone(), routed.clone());
        }
        Some(routed)
    }

    /// 이 이벤트의 세션에 경고할 수 있으면 (수정하는 세션, 레포 정보 캐시, 무시 규칙).
    /// 이벤트가 갈 세션(별칭이면 그 세션)이 아직 반영되지 않았으면(앞선 이벤트가 큐에 있음)
    /// 누가 수정하는지 확실하지 않으므로 None. 헤드리스이거나 경고를 껐어도 None. 캐시만 본다.
    fn warn_context(
        &self,
        ev: &CommonEvent,
    ) -> Option<(SessionKey, Option<RepoInfo>, IgnoreRules)> {
        let editor = self.canonical(&ev.key);
        if !self.is_live(&editor)
            || self.is_headless(&ev.key, Some(&editor))
            || !self.app.conflict_warnings
        {
            return None;
        }
        let repo = self
            .cwd_repo
            .get(&ev.cwd)
            .cloned()
            .or_else(|| self.session_repo.get(&editor).cloned().flatten());
        Some((editor, repo, self.ignore.clone()))
    }

    fn is_live(&self, key: &SessionKey) -> bool {
        self.tracker.sessions().iter().any(|s| &s.key == key)
    }

    /// 지금 Touch가 있는 파일의 모든 세션 worktree 절대 경로(tree-sitter 캐시에 남길 것).
    fn touched_paths(&self) -> HashSet<PathBuf> {
        let worktrees = self.worktrees_by_repo();
        let mut keep = HashSet::new();
        for t in self.touches.all() {
            keep.insert(t.worktree.join(&t.file));
            for root in worktrees.get(&t.repo_id).into_iter().flatten() {
                keep.insert(root.join(&t.file));
            }
        }
        keep
    }

    fn canonical(&self, key: &SessionKey) -> SessionKey {
        self.aliases
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.clone())
    }

    fn known_interactive(&self, key: &SessionKey) -> Option<Option<bool>> {
        self.interactive
            .get(key)
            .or_else(|| self.aliases.get(key).and_then(|c| self.interactive.get(c)))
            .copied()
    }

    fn is_headless(&self, key: &SessionKey, canonical: Option<&SessionKey>) -> bool {
        let off = |k: &SessionKey| self.interactive.get(k) == Some(&Some(false));
        off(key) || canonical.is_some_and(off)
    }

    /// 끝난 세션의 Touch와 기록을 지운다.
    fn prune(&mut self) {
        let live: HashSet<SessionKey> =
            self.tracker.sessions().into_iter().map(|s| s.key).collect();
        self.touches.retain_sessions(|k| live.contains(k));
        self.aliases.retain(|_, t| live.contains(t));
        let aliases = &self.aliases;
        let known = |k: &SessionKey| live.contains(k) || aliases.contains_key(k);
        self.agent_pid.retain(|k, _| known(k));
        self.interactive.retain(|k, _| known(k));
        self.session_repo.retain(|k, _| live.contains(k));
        self.pending_edit.retain(|k, _| live.contains(k));
        self.track.retain(|k, _| live.contains(k));
        self.policy.retain_sessions(|k| live.contains(k));
        let pids: HashSet<u32> = self.agent_pid.values().copied().collect();
        self.procs.retain(|p, _| pids.contains(p));
        self.prune_edit_heads();
    }

    /// Touch가 없는 자리의 HEAD 기록을 지운다.
    fn prune_edit_heads(&mut self) {
        let alive: HashSet<TouchId> = self.touches.all().iter().map(touch_id).collect();
        self.edit_heads.retain(|k, _| alive.contains(k));
    }

    /// 지금 Touch로 충돌을 다시 계산한다(git 없음). 확인된 3단계는 아직 겹친 파일만 남긴다.
    fn refresh_conflicts(&mut self) {
        let conflicts = detect(self.touches.all(), &self.ignore, &self.confirmed);
        self.confirmed.retain(|(a, b, f)| {
            conflicts
                .iter()
                .any(|c| &c.a == a && &c.b == b && &c.file == f)
        });
        self.tracker
            .set_conflict_levels(&levels_by_session(&conflicts));
        self.conflicts = conflicts;
    }

    fn label(&self, info: &SessionInfo) -> RepoLabel {
        let repo = self.session_repo.get(&info.key).cloned().flatten();
        let folder_name = info
            .cwd
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| info.cwd.display().to_string());
        match repo {
            Some(r) => RepoLabel {
                repo_id: Some(r.repo_id),
                repo_name: r.repo_name,
                branch: r.branch,
                folder_name,
            },
            None => RepoLabel {
                repo_id: None,
                repo_name: folder_name.clone(),
                branch: None,
                folder_name,
            },
        }
    }

    /// 이름표. 보이는 세션끼리 비교하고, 숨은 세션은 혼자 있는 것처럼 정한다.
    fn tags(&self, infos: &[SessionInfo]) -> HashMap<SessionKey, String> {
        let visible: Vec<(SessionKey, RepoLabel)> = infos
            .iter()
            .filter(|i| i.visible)
            .map(|i| (i.key.clone(), self.label(i)))
            .collect();
        let mut tags = name_tags(&visible);
        for i in infos.iter().filter(|i| !i.visible) {
            tags.extend(name_tags(&[(i.key.clone(), self.label(i))]));
        }
        tags
    }

    fn snapshot(&self) -> Snapshot {
        let infos = self.tracker.sessions();
        let tags = self.tags(&infos);
        let sessions = infos
            .into_iter()
            .map(|info| {
                let repo = self.session_repo.get(&info.key).cloned().flatten();
                SessionView {
                    tag: tags.get(&info.key).cloned().unwrap_or_default(),
                    repo: repo.as_ref().map(|r| r.repo_name.clone()),
                    branch: repo.and_then(|r| r.branch),
                    info,
                }
            })
            .collect();
        let conflicts = self
            .conflicts
            .iter()
            .map(|c| ConflictView {
                a: c.a.clone(),
                b: c.b.clone(),
                file: c.file.clone(),
                function: c.function.clone(),
                level: c.level,
                warned_at_ms: self.policy.last_warned(&c.a, &c.b, &c.file),
            })
            .collect();
        Snapshot {
            sessions,
            conflicts,
        }
    }

    /// 레포별 세션 worktree 루트.
    fn worktrees_by_repo(&self) -> HashMap<String, BTreeSet<PathBuf>> {
        let mut map: HashMap<String, BTreeSet<PathBuf>> = HashMap::new();
        for r in self.session_repo.values().flatten() {
            map.entry(r.repo_id.clone())
                .or_default()
                .insert(r.root.clone());
        }
        map
    }
}

#[derive(Default)]
struct Sched {
    due_ms: Option<u64>,
    stop: bool,
}

/// 세션, Touch, 충돌, 경고를 묶는 엔진. 여러 스레드에서 함께 쓴다(`Send + Sync`).
pub struct Engine {
    data_dir: PathBuf,
    app_name: String,
    recompute_ms: u64,
    merge_slow_ms: u64,
    connectors: Vec<Box<dyn Connector>>,
    proc_info: ProcFn,
    /// pid가 GUI 앱이면 그 앱(앱이 `with_gui_app`으로 넘긴다). None이면 찾지 않는다.
    gui_app: Option<GuiFn>,
    merge_check: MergeFn,
    repo_info: RepoFn,
    /// pid의 시작 시각(앱이 `with_alive`로 넘긴다). None이면 오늘처럼 오래 조용한 세션만 `ps`로 본다.
    alive: Option<AliveFn>,
    /// 세션 열림 감시(앱이 `with_open_watcher`로 넘긴다). tick 스레드가 돌린다.
    opener: Option<Mutex<OpenWatcher>>,
    /// 머지 확인을 쓸 수 있는가(git 2.40 이상, 또는 테스트가 바꿔 끼움).
    merge_available: bool,
    state: Mutex<State>,
    /// cwd → (조회 시각, 레포 정보). git은 이 잠금 밖에서 실행한다.
    repos: Mutex<HashMap<PathBuf, (u64, Option<RepoInfo>)>>,
    functions: Mutex<FunctionCache>,
    /// 재계산은 한 번에 하나만.
    recompute_gate: Mutex<()>,
    sched: Mutex<Sched>,
    sched_cv: Condvar,
    /// 이벤트 큐(FIFO). `queued`면 이벤트 스레드가, 아니면 `handle`을 부른 스레드가 비운다.
    events: Mutex<Events>,
    events_cv: Condvar,
    queued: AtomicBool,
    /// 큐를 부른 스레드에서 비울 때 둘이 동시에 비우지 않게 한다.
    drain_gate: Mutex<()>,
    subscribers: Mutex<Vec<Sender<Snapshot>>>,
    last_sent: Mutex<Option<Snapshot>>,
}

impl Engine {
    pub fn new(cfg: EngineConfig, connectors: Vec<Box<dyn Connector>>) -> Engine {
        let build = cfg
            .app
            .build_patterns
            .as_ref()
            .and_then(|p| BuildPatterns::from_strings(p).ok())
            .unwrap_or_default();
        let tracker_cfg = TrackerConfig {
            build,
            ..TrackerConfig::default()
        };
        let stale_ms = tracker_cfg.stale_ms;
        Engine {
            data_dir: cfg.data_dir,
            app_name: cfg.app_name,
            recompute_ms: cfg.recompute_ms,
            merge_slow_ms: cfg.merge_slow_ms,
            connectors,
            proc_info: Box::new(default_proc_info),
            gui_app: None,
            alive: None,
            opener: None,
            merge_check: Box::new(merge_conflict_files),
            repo_info: Box::new(repo_info),
            merge_available: merge_supported(),
            state: Mutex::new(State {
                ignore: ignore_rules(&cfg.app),
                app: cfg.app,
                tracker: Tracker::new(tracker_cfg),
                stale_ms,
                touches: TouchStore::default(),
                policy: WarnPolicy::new(),
                confirmed: HashSet::new(),
                conflicts: Vec::new(),
                agent_pid: HashMap::new(),
                interactive: HashMap::new(),
                procs: HashMap::new(),
                aliases: HashMap::new(),
                session_repo: HashMap::new(),
                cwd_repo: HashMap::new(),
                pending_edit: HashMap::new(),
                slow_repos: HashSet::new(),
                edited_repos: HashSet::new(),
                edit_heads: HashMap::new(),
                track: HashMap::new(),
            }),
            repos: Mutex::new(HashMap::new()),
            functions: Mutex::new(FunctionCache::default()),
            recompute_gate: Mutex::new(()),
            sched: Mutex::new(Sched::default()),
            sched_cv: Condvar::new(),
            events: Mutex::new(Events::default()),
            events_cv: Condvar::new(),
            queued: AtomicBool::new(false),
            drain_gate: Mutex::new(()),
            subscribers: Mutex::new(Vec::new()),
            last_sent: Mutex::new(None),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// 머지 확인(3단계)을 쓸 수 있는가. 설치된 git이 2.40보다 낮으면 false이고, 충돌은 2단계까지만 낸다.
    pub fn merge_available(&self) -> bool {
        self.merge_available
    }

    /// 레포 정보 조회를 바꾼다(테스트용). 기본은 `pet_git::repo_info`.
    pub fn with_repo_info(
        self,
        f: impl Fn(&Path) -> Option<RepoInfo> + Send + Sync + 'static,
    ) -> Engine {
        Engine {
            repo_info: Box::new(f),
            ..self
        }
    }

    /// 프로세스 조회를 바꾼다(테스트용). 기본은 `ps -o ppid=,tty=,args= -p <pid>`.
    pub fn with_proc_info(
        self,
        f: impl Fn(u32) -> Option<ProcInfo> + Send + Sync + 'static,
    ) -> Engine {
        Engine {
            proc_info: Box::new(f),
            ..self
        }
    }

    /// pid가 GUI 앱(터미널·편집기)인지 판정하는 함수를 둔다. 앱이 `NSRunningApplication`으로 판정해 넘긴다.
    /// 두지 않으면(`serve`) 부모를 따라 올라가지 않고 `WindowHint.gui_app`은 늘 None이다.
    pub fn with_gui_app(self, f: impl Fn(u32) -> Option<GuiApp> + Send + Sync + 'static) -> Engine {
        Engine {
            gui_app: Some(Box::new(f)),
            ..self
        }
    }

    /// 에이전트 프로세스 생존 확인을 둔다: pid의 시작 시각(없거나 좀비면 None). 앱이 `proc_pidinfo`로
    /// 넘긴다(프로세스를 띄우지 않는다). 두면 tick마다 세션의 에이전트 pid를 보고, `DEAD_CHECKS`번 이어서
    /// 없거나 시작 시각이 다르면(pid 재사용) 조용한 시간과 상관없이 세션을 끝낸다(SessionEnd 없이 닫힌
    /// 탭, agy). 두지 않으면(`serve`) 오늘처럼 `stale_ms` 동안 조용한 세션만 `ps`로 본다.
    pub fn with_alive(self, f: impl Fn(u32) -> Option<u64> + Send + Sync + 'static) -> Engine {
        Engine {
            alive: Some(Box::new(f)),
            ..self
        }
    }

    /// 세션 열림 감시를 둔다. tick이 `POLL_MS`마다 돌리고, 찾은 세션은 `open_session`으로 넣는다.
    pub fn with_open_watcher(self, w: OpenWatcher) -> Engine {
        Engine {
            opener: Some(Mutex::new(w)),
            ..self
        }
    }

    /// 첫 프롬프트 전에 열린 대화형 세션의 펫을 띄운다(앞선 이벤트 뒤에 줄 세운다).
    /// 같은 키의 hook 이벤트는 이 펫으로 간다.
    pub fn open_session(&self, o: Opened, now_ms: u64) {
        self.enqueue(Job::Open { o, now_ms });
    }

    /// 머지 충돌 확인을 바꾼다(테스트용). 기본은 `pet_git::merge_conflict_files`.
    pub fn with_merge_check(
        self,
        f: impl Fn(&Path, &Path) -> Result<Vec<String>, GitError> + Send + Sync + 'static,
    ) -> Engine {
        Engine {
            merge_check: Box::new(f),
            merge_available: true,
            ..self
        }
    }

    /// hook 요청 하나를 처리한다. 모르는 에이전트나 쓰지 않는 이벤트는 빈 응답이다.
    ///
    /// 수정 직전 요청만 경고를 답하고(캐시만 본다), 그 밖의 요청은 에이전트 pid를 정한 뒤
    /// 이벤트 큐에 넣고 곧바로 빈 응답을 준다. `Capability::PostEditWarning`이면 수정 직전 요청은
    /// 빈 응답이고, 성공한 수정이 끝난 요청에 경고를 답한다(캐시만 본다).
    pub fn handle(&self, req: HookRequest, now_ms: u64) -> HookReply {
        let Some(ci) = self
            .connectors
            .iter()
            .position(|c| c.id().as_str() == req.agent)
        else {
            return HookReply::empty();
        };
        let conn = self.connectors[ci].as_ref();
        let Some(mut ev) = conn.parse(&req, now_ms) else {
            return HookReply::empty();
        };
        if conn.is_pre_edit(&req) {
            let (reply, ev) = self.pre_edit(conn, &req, ev, now_ms);
            // 상태 반영은 앞선 이벤트 뒤에 줄 세운다.
            self.enqueue(Job::PreEdit { ev });
            self.publish();
            return reply;
        }
        // 수정 뒤 경고는 큐를 기다리지 않고 캐시만 보고 정한다. 이벤트 반영은 아래 큐에서 순서대로 한다.
        let reply = if conn.capability() == Capability::PostEditWarning {
            self.post_edit(conn, &req, &ev, now_ms)
        } else {
            HookReply::empty()
        };
        // 에이전트 pid는 hook을 띄운 셸이 살아 있을 때 정해야 하므로 큐에 넣기 전에 한다(처음 한 번).
        let pid = self.agent_pid(conn, &req, &ev.key);
        ev.ppid = pid.or(req.ppid);
        self.enqueue(Job::Observe {
            conn: ci,
            req,
            ev,
            pid,
            now_ms,
        });
        reply
    }

    /// 지금까지 큐에 들어간 이벤트가 모두 반영될 때까지 기다린다(이벤트 스레드가 멈췄으면 바로 돌아온다).
    pub fn flush(&self) {
        let mut q = lock(&self.events);
        while (!q.jobs.is_empty() || q.busy) && !q.stop {
            q = self.events_cv.wait(q).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn enqueue(&self, job: Job) {
        {
            let mut q = lock(&self.events);
            if q.stop {
                return;
            }
            q.jobs.push_back(job);
        }
        if self.queued.load(Ordering::SeqCst) {
            self.events_cv.notify_all();
        } else {
            self.drain();
        }
    }

    /// 이벤트 스레드 없이 쓸 때: 부른 스레드에서 큐를 비운다.
    fn drain(&self) {
        let _gate = lock(&self.drain_gate);
        while let Some(job) = self.next_job() {
            self.run_job(job);
        }
    }

    /// 큐에서 하나 꺼낸다. 비었으면 busy를 내리고 기다리는 쪽을 깨운다.
    fn next_job(&self) -> Option<Job> {
        let mut q = lock(&self.events);
        let job = q.jobs.pop_front();
        q.busy = job.is_some();
        if job.is_none() {
            self.events_cv.notify_all();
        }
        job
    }

    /// 이벤트 스레드를 쓰게 한다(`start_with`가 서버보다 먼저 부른다).
    pub(crate) fn use_event_thread(&self) {
        self.queued.store(true, Ordering::SeqCst);
    }

    /// 이벤트 스레드 본체. `stop_events`까지 큐를 도착 순서로 처리한다.
    pub(crate) fn run_events(&self) {
        loop {
            let job = {
                let mut q = lock(&self.events);
                loop {
                    if q.stop {
                        q.busy = false;
                        self.events_cv.notify_all();
                        return;
                    }
                    if let Some(job) = q.jobs.pop_front() {
                        q.busy = true;
                        break job;
                    }
                    q.busy = false;
                    self.events_cv.notify_all();
                    q = self.events_cv.wait(q).unwrap_or_else(|e| e.into_inner());
                }
            };
            self.run_job(job);
        }
    }

    /// 이벤트 스레드를 멈춘다. 아직 처리하지 않은 이벤트는 버린다.
    pub(crate) fn stop_events(&self) {
        let mut q = lock(&self.events);
        q.stop = true;
        q.jobs.clear();
        self.events_cv.notify_all();
    }

    fn run_job(&self, job: Job) {
        // 이벤트 하나의 panic이 큐를 멈추지 않게 한다.
        let _ = catch_unwind(AssertUnwindSafe(|| match job {
            Job::Observe {
                conn,
                req,
                ev,
                pid,
                now_ms,
            } => self.observe(self.connectors[conn].as_ref(), &req, ev, pid, now_ms),
            Job::PreEdit { ev } => self.apply_pre_edit(&ev),
            Job::Open { o, now_ms } => self.apply_open(o, now_ms),
            Job::Ack(key) => {
                lock(&self.state).tracker.acknowledge(&key);
            }
            Job::AckApp(app) => {
                let mut st = lock(&self.state);
                if let Some(key) = app_ack_target(&st.tracker.sessions(), &app) {
                    st.tracker.acknowledge(&key);
                }
            }
        }));
        self.publish();
    }

    /// 1초마다: 세션 열림 감시, 일시 상태 만료, 조용한 시간, 끝난 프로세스의 세션 정리.
    pub fn tick(&self, now_ms: u64) {
        if let Some(w) = &self.opener {
            let opened = lock(w).poll(now_ms);
            for o in opened {
                self.open_session(o, now_ms);
            }
        }
        if self.alive.is_some() {
            self.check_alive();
        }
        // 오래 조용한 세션의 에이전트 pid만 살아 있는지 본다(잠금 밖에서 `ps`).
        let pids: Vec<u32> = {
            let st = lock(&self.state);
            let stale: HashSet<SessionKey> = st
                .tracker
                .sessions()
                .into_iter()
                .filter(|s| now_ms.saturating_sub(s.last_event_ms) >= st.stale_ms)
                .map(|s| s.key)
                .collect();
            st.agent_pid
                .iter()
                .filter(|(k, _)| stale.contains(&st.canonical(k)))
                .map(|(_, p)| *p)
                .collect()
        };
        let alive: HashMap<u32, bool> = pids
            .into_iter()
            .map(|p| (p, (self.proc_info)(p).is_some()))
            .collect();
        {
            let mut st = lock(&self.state);
            st.tracker
                .tick(now_ms, &|p| alive.get(&p).copied().unwrap_or(true));
            st.prune();
            st.refresh_conflicts();
        }
        self.prune_functions();
        self.publish();
    }

    /// 세션마다 에이전트 프로세스가 살아 있는지 본다(`with_alive`). 조회는 잠금 밖에서 한다.
    /// 확인하는 pid: 감시가 찾은 pid, 또는 hook으로 정한 pid 중 프로세스 조회로 본 셸이 아닌 것.
    /// 대화형 Codex hook의 pid(공유 `app-server` 데몬)는 TUI보다 오래 살고 스스로 바뀌기도 해서 보지 않는다.
    fn check_alive(&self) {
        let Some(alive) = &self.alive else {
            return;
        };
        let targets: Vec<(SessionKey, Track)> = {
            let mut st = lock(&self.state);
            let live: Vec<SessionKey> = st.tracker.sessions().into_iter().map(|s| s.key).collect();
            for key in live {
                if st.track.contains_key(&key) {
                    continue;
                }
                // 세션 자신의 키를 먼저 본다(별칭은 다른 프로세스의 서브에이전트일 수 있다).
                let pid = st.agent_pid.get(&key).copied().or_else(|| {
                    st.agent_pid
                        .iter()
                        .find(|(k, _)| st.canonical(k) == key)
                        .map(|(_, p)| *p)
                });
                let Some(pid) = pid else {
                    continue;
                };
                let checkable = match st.procs.get(&pid) {
                    Some(Some(info)) => {
                        !is_shell(&info.args)
                            && !(key.agent == AgentId::Codex && info.args.contains("app-server"))
                    }
                    _ => false,
                };
                if checkable {
                    st.track.insert(
                        key,
                        Track {
                            pid,
                            start: None,
                            misses: 0,
                        },
                    );
                }
            }
            st.track.iter().map(|(k, t)| (k.clone(), *t)).collect()
        };
        if targets.is_empty() {
            return;
        }
        let seen: Vec<(SessionKey, Option<u64>)> = targets
            .iter()
            .map(|(k, t)| (k.clone(), alive(t.pid)))
            .collect();
        let mut st = lock(&self.state);
        for (key, start) in seen {
            let Some(t) = st.track.get_mut(&key) else {
                continue;
            };
            match (t.start, start) {
                (_, None) => t.misses += 1,
                (None, Some(s)) => {
                    t.start = Some(s);
                    t.misses = 0;
                }
                (Some(a), Some(b)) if a == b => t.misses = 0,
                (Some(_), Some(_)) => t.misses += 1,
            }
            if t.misses >= DEAD_CHECKS {
                st.track.remove(&key);
                st.tracker.end_session(&key);
            }
        }
    }

    /// 감시가 찾은 세션을 Tracker에 넣는다(이벤트 큐에서). 같은 키의 펫이 이미 있으면 두지 않고, 그 펫의
    /// 생존 확인이 아직 없으면(hook이 먼저 와 Codex 데몬 pid만 안다) 감시가 찾은 pid로 본다. 같은 에이전트
    /// 프로세스(pid와 시작 시각)를 보는 펫이 이미 있으면 새 키를 그 펫에 이어 붙인다(Codex `/new`·`/resume`).
    fn apply_open(&self, o: Opened, now_ms: u64) {
        let ev = CommonEvent {
            key: o.key.clone(),
            at_ms: now_ms,
            cwd: o.cwd.clone(),
            ppid: Some(o.pid),
            interactive: Some(true),
            from_subagent: false,
            creates_session: true,
            kind: EventKind::SessionStart {
                source: Some(OPEN_SOURCE.to_string()),
            },
        };
        {
            let mut st = lock(&self.state);
            let canonical = st.canonical(&o.key);
            if st.is_live(&canonical) {
                if self.alive.is_some() && !st.track.contains_key(&canonical) {
                    st.agent_pid.insert(o.key.clone(), o.pid);
                    st.track.insert(
                        canonical,
                        Track {
                            pid: o.pid,
                            start: Some(o.start_us),
                            misses: 0,
                        },
                    );
                }
                return;
            }
            let same_process = st
                .track
                .iter()
                .filter(|(k, t)| {
                    k.agent == o.key.agent && t.pid == o.pid && t.start == Some(o.start_us)
                })
                .map(|(k, _)| k.clone())
                .find(|k| st.is_live(k));
            if let Some(target) = same_process
                && st.tracker.rekey(&o.key, &target)
            {
                st.aliases.insert(o.key.clone(), target);
                st.agent_pid.insert(o.key.clone(), o.pid);
                st.interactive.insert(o.key.clone(), Some(true));
                return;
            }
            // hook이 같은 키로 오면 이 pid(Codex는 데몬이 아니라 TUI)를 쓴다.
            st.agent_pid.insert(o.key.clone(), o.pid);
            st.interactive.insert(o.key.clone(), Some(true));
        }
        let repo = self.repo_lookup(&o.cwd, now_ms);
        let canonical = {
            let mut st = lock(&self.state);
            let canonical = st.apply(&ev);
            if let Some(k) = &canonical {
                st.session_repo.insert(k.clone(), repo.clone());
                if self.alive.is_some() && k == &o.key {
                    st.track.insert(
                        k.clone(),
                        Track {
                            pid: o.pid,
                            start: Some(o.start_us),
                            misses: 0,
                        },
                    );
                }
            }
            if let Some(r) = &repo {
                st.cwd_repo.insert(o.cwd.clone(), r.clone());
            }
            st.prune();
            st.refresh_conflicts();
            canonical
        };
        if let Some(k) = canonical {
            self.note_window(&k, None, Some(o.pid));
        }
    }

    /// 어느 세션도 Touch로 가리키지 않는 파일의 tree-sitter 결과(파일 내용 포함)를 버린다.
    fn prune_functions(&self) {
        let keep = lock(&self.state).touched_paths();
        lock(&self.functions).retain(|p| keep.contains(p));
    }

    /// 충돌을 다시 계산한다. 먼저 에이전트 밖에서 되돌린 수정(파일이 다시 HEAD와 같고 HEAD는 그대로)의
    /// Touch를 지우고, 이미 상대 worktree에 머지된 수정을 겹침에서 뺀다. 서로 다른 브랜치(detached HEAD면 서로 다른 HEAD 커밋)의 겹친 쌍만
    /// 머지 확인으로 3단계를 확인한다. git이 머지 확인을 지원하지 않으면 2단계까지만 낸다.
    pub fn recompute(&self, now_ms: u64) {
        let _gate = lock(&self.recompute_gate);
        let _ = now_ms;
        let (mut touches, ignore, slow, edited, edit_heads) = {
            let mut st = lock(&self.state);
            let edited = std::mem::take(&mut st.edited_repos);
            (
                st.touches.all().to_vec(),
                st.ignore.clone(),
                st.slow_repos.clone(),
                edited,
                st.edit_heads.clone(),
            )
        };

        // worktree → HEAD 커밋(이번 재계산 안에서 한 번).
        let mut heads: HashMap<PathBuf, Option<String>> = HashMap::new();
        let reverted = Self::reverted_touches(&touches, &edit_heads, &mut heads);
        touches.retain(|t| !reverted.contains(t));
        Self::mark_merged(&mut touches, &ignore, &mut heads);

        // (a, b, a의 worktree, b의 worktree) → 레포, 겹친 파일
        let mut pairs: BTreeMap<PairWorktrees, (String, BTreeSet<String>)> = BTreeMap::new();
        for c in detect(&touches, &ignore, &HashSet::new()) {
            let find = |k: &SessionKey| touches.iter().find(|t| &t.key == k && t.file == c.file);
            let (Some(ta), Some(tb)) = (find(&c.a), find(&c.b)) else {
                continue;
            };
            if !self.merge_available {
                continue;
            }
            match (&ta.branch, &tb.branch) {
                (Some(x), Some(y)) if x == y => continue,
                (Some(_), Some(_)) => {}
                // 한쪽이라도 detached HEAD면 브랜치 이름 대신 HEAD 커밋을 비교한다.
                _ => {
                    let mut head = |w: &PathBuf| {
                        heads
                            .entry(w.clone())
                            .or_insert_with(|| head_commit(w))
                            .clone()
                    };
                    let (ha, hb) = (head(&ta.worktree), head(&tb.worktree));
                    if ha.is_some() && ha == hb {
                        continue;
                    }
                }
            }
            pairs
                .entry((
                    c.a.clone(),
                    c.b.clone(),
                    ta.worktree.clone(),
                    tb.worktree.clone(),
                ))
                .or_insert_with(|| (ta.repo_id.clone(), BTreeSet::new()))
                .1
                .insert(c.file.clone());
        }

        let mut found: HashSet<PairFile> = HashSet::new();
        let mut checked: HashSet<(SessionKey, SessionKey)> = HashSet::new();
        let mut newly_slow: HashSet<String> = HashSet::new();
        for ((a, b, wa, wb), (repo_id, files)) in pairs {
            // 느린 레포는 그 레포의 수정이 끝난 뒤에만 확인한다.
            if (slow.contains(&repo_id) || newly_slow.contains(&repo_id))
                && !edited.contains(&repo_id)
            {
                continue;
            }
            let started = Instant::now();
            let result = (self.merge_check)(&wa, &wb);
            if started.elapsed() > Duration::from_millis(self.merge_slow_ms) {
                newly_slow.insert(repo_id.clone());
            }
            // Err(merge-tree 오류 등)는 "판단 못 함": 단계를 올리지도 내리지도 않는다.
            if let Ok(conflicted) = result {
                for f in conflicted {
                    // 이미 겹친 파일만 확정한다(스펙 8-1).
                    if files.contains(&f) {
                        found.insert((a.clone(), b.clone(), f));
                    }
                }
                checked.insert((a, b));
            }
        }

        {
            let mut st = lock(&self.state);
            // 되돌린 Touch를 지운다. 그 사이 다시 기록된 Touch(시각이 다르다)는 남는다.
            st.touches.retain(|t| !reverted.contains(t));
            st.touches.set_merged(&touches);
            st.confirmed.retain(|(a, b, f)| {
                !reverted
                    .iter()
                    .any(|t| (&t.key == a || &t.key == b) && &t.file == f)
            });
            st.prune_edit_heads();
            st.slow_repos.extend(newly_slow);
            st.confirmed
                .retain(|(a, b, _)| !checked.contains(&(a.clone(), b.clone())));
            st.confirmed.extend(found);
            st.refresh_conflicts();
        }
        if !reverted.is_empty() {
            self.prune_functions();
        }
        self.publish();
    }

    /// 에이전트 밖에서 되돌린 수정의 Touch(잠금 없이 git을 부른다). 파일이 HEAD와 같고, 수정을 기록할 때의
    /// HEAD가 지금과 같아야 한다(HEAD가 바뀌었으면 커밋이나 브랜치 이동이라 되돌린 것이 아니다).
    /// 판단하지 못하면(`Err`, HEAD를 모름) 남긴다.
    fn reverted_touches(
        touches: &[Touch],
        edit_heads: &HashMap<TouchId, Option<String>>,
        heads: &mut HashMap<PathBuf, Option<String>>,
    ) -> Vec<Touch> {
        // (worktree, 파일) → HEAD와 같은가
        let mut same: HashMap<(PathBuf, String), bool> = HashMap::new();
        let mut reverted = Vec::new();
        for t in touches {
            let Some(Some(base)) = edit_heads.get(&touch_id(t)) else {
                continue;
            };
            let head = heads
                .entry(t.worktree.clone())
                .or_insert_with(|| head_commit(&t.worktree));
            if head.as_ref() != Some(base) {
                continue;
            }
            let matches = *same
                .entry((t.worktree.clone(), t.file.clone()))
                .or_insert_with(|| matches!(file_matches_head(&t.worktree, &t.file), Ok(true)));
            if matches {
                reverted.push(t.clone());
            }
        }
        reverted
    }

    /// 겹친 Touch마다 상대 worktree의 HEAD에 이미 들어갔는지 정한다(`Touch::merged_into`, 잠금 없이 git을 부른다).
    /// 파일에 커밋하지 않은 변경이 없고, 그 HEAD의 작업이 상대 HEAD에 있어야 한다(`head_contains`).
    /// 판단하지 못하면(git 오류, HEAD를 모름) 앞의 결과를 그대로 둔다.
    fn mark_merged(
        touches: &mut [Touch],
        ignore: &IgnoreRules,
        heads: &mut HashMap<PathBuf, Option<String>>,
    ) {
        let before: Vec<Vec<PathBuf>> = touches
            .iter_mut()
            .map(|t| std::mem::take(&mut t.merged_into))
            .collect();
        // (수정한 worktree, 상대 worktree, 파일) → 들어갔는가
        let mut known: HashMap<(PathBuf, PathBuf, String), Option<bool>> = HashMap::new();
        let mut after: Vec<Vec<PathBuf>> = Vec::with_capacity(touches.len());
        for (t, before) in touches.iter().zip(before) {
            let others: BTreeSet<&PathBuf> = touches
                .iter()
                .filter(|o| comparable(t, o))
                .map(|o| &o.worktree)
                .collect();
            if others.is_empty() || ignore.is_ignored(&t.file) {
                after.push(before);
                continue;
            }
            let mut merged = Vec::new();
            for other in others {
                let found = *known
                    .entry((t.worktree.clone(), other.clone(), t.file.clone()))
                    .or_insert_with(|| Self::merged_into(&t.worktree, other, &t.file, heads));
                if found.unwrap_or_else(|| before.contains(other)) {
                    merged.push(other.clone());
                }
            }
            after.push(merged);
        }
        for (t, merged) in touches.iter_mut().zip(after) {
            t.merged_into = merged;
        }
    }

    /// `worktree`의 `file` 작업이 모두 커밋되어 `other`의 HEAD에 들어갔는가. 모르면 None.
    fn merged_into(
        worktree: &Path,
        other: &Path,
        file: &str,
        heads: &mut HashMap<PathBuf, Option<String>>,
    ) -> Option<bool> {
        let mut head = |w: &Path| {
            heads
                .entry(w.to_path_buf())
                .or_insert_with(|| head_commit(w))
                .clone()
        };
        let (from, into) = (head(worktree)?, head(other)?);
        if from != into && !head_contains(worktree, &from, &into, file).ok()? {
            return Some(false);
        }
        file_matches_head(worktree, file).ok()
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.state).snapshot()
    }

    /// 펫 클릭으로 그 세션의 완료를 확인한다(스펙 6.3 "완료 확인" ①). 앞선 이벤트 뒤에 줄 세운다.
    pub fn acknowledge(&self, key: &SessionKey) {
        self.enqueue(Job::Ack(key.clone()));
    }

    /// 앞 앱이 바뀌었다("완료 확인" ③). 그 앱에서 도는 확인 안 된 완료가 하나뿐이면 그 세션을 확인한다.
    pub fn acknowledge_app(&self, app: ActiveApp) {
        self.enqueue(Job::AckApp(app));
    }

    /// snapshot이 바뀔 때마다 받는다. 처음에 지금 snapshot을 한 번 보낸다.
    pub fn subscribe(&self) -> Receiver<Snapshot> {
        let (tx, rx) = channel();
        // `publish`와 같은 순서로 잡아, 첫 snapshot과 등록 사이에 나간 변경을 놓치지 않는다.
        let _last = lock(&self.last_sent);
        let _ = tx.send(self.snapshot());
        lock(&self.subscribers).push(tx);
        rx
    }

    /// 앱 설정을 바꾼다. 엔진은 `conflict_warnings`, `ignore`, `build_patterns`를 곧바로 쓴다.
    /// `build_patterns`에 틀린 정규식이 있으면 앞의 패턴을 그대로 둔다. 비우면(None) 기본값이다.
    pub fn set_app_config(&self, app: AppConfig) {
        {
            let mut st = lock(&self.state);
            if app.build_patterns != st.app.build_patterns {
                match &app.build_patterns {
                    None => st.tracker.set_build_patterns(BuildPatterns::default()),
                    Some(p) => match BuildPatterns::from_strings(p) {
                        Ok(b) => st.tracker.set_build_patterns(b),
                        Err(e) => eprintln!(
                            "{}: build_patterns: {e}; keeping the previous patterns",
                            self.app_name
                        ),
                    },
                }
            }
            st.ignore = ignore_rules(&app);
            st.app = app;
            st.refresh_conflicts();
        }
        self.publish();
    }

    /// 재계산 작업 스레드 본체. `stop_worker`까지 돈다.
    pub(crate) fn run_worker(&self, now: impl Fn() -> u64) {
        let mut last_run = now();
        let mut s = lock(&self.sched);
        loop {
            if s.stop {
                return;
            }
            let t = now();
            let periodic = last_run.saturating_add(self.recompute_ms);
            let next = s.due_ms.map_or(periodic, |d| d.min(periodic));
            if t >= next {
                s.due_ms = None;
                drop(s);
                self.recompute(t);
                last_run = now();
                s = lock(&self.sched);
                continue;
            }
            s = self
                .sched_cv
                .wait_timeout(s, Duration::from_millis(next - t))
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    pub(crate) fn stop_worker(&self) {
        lock(&self.sched).stop = true;
        self.sched_cv.notify_all();
    }

    /// 수정이 끝난 뒤 재계산을 예약한다(디바운스: 마지막 수정에서 `recompute_ms` 뒤).
    fn schedule_recompute(&self, now_ms: u64) {
        lock(&self.sched).due_ms = Some(now_ms.saturating_add(self.recompute_ms));
        self.sched_cv.notify_all();
    }

    fn publish(&self) {
        // 보낼 차례를 잡은 뒤 snapshot을 만든다. 먼저 만들면 다른 스레드의 새 snapshot 뒤에 옛것이 나간다.
        let mut last = lock(&self.last_sent);
        let snap = self.snapshot();
        if last.as_ref() == Some(&snap) {
            return;
        }
        *last = Some(snap.clone());
        lock(&self.subscribers).retain(|tx| tx.send(snap.clone()).is_ok());
    }

    /// pid의 프로세스 정보(pid별 캐시). 조회는 잠금 밖에서 한다.
    fn proc(&self, pid: u32) -> Option<ProcInfo> {
        if let Some(info) = lock(&self.state).procs.get(&pid) {
            return info.clone();
        }
        let info = (self.proc_info)(pid);
        lock(&self.state).procs.insert(pid, info.clone());
        info
    }

    /// 세션 키의 에이전트 pid. 처음 한 번 정해 캐시한다(hook의 부모는 셸이다).
    fn agent_pid(&self, conn: &dyn Connector, req: &HookRequest, key: &SessionKey) -> Option<u32> {
        if let Some(p) = lock(&self.state).agent_pid.get(key) {
            return Some(*p);
        }
        let claude_pid = (conn.id() == AgentId::Claude)
            .then(|| {
                req.env
                    .get("CLAUDE_PID")
                    .and_then(|v| v.parse::<u32>().ok())
            })
            .flatten();
        let pid = claude_pid.or_else(|| {
            let p = req.ppid?;
            match self.proc(p) {
                // 셸이면 한 단계만 올라간다.
                Some(info) if is_shell(&info.args) => Some(info.ppid),
                _ => Some(p),
            }
        })?;
        Some(
            *lock(&self.state)
                .agent_pid
                .entry(key.clone())
                .or_insert(pid),
        )
    }

    /// 세션의 창 식별값을 채운다(이벤트 큐에서, hook 응답 뒤). 터미널 식별 키는 처음 키가 하나라도 있던
    /// 이벤트의 값을 두고 바꾸지 않는다. tty와 GUI 앱은 에이전트 pid를 처음 알았을 때 한 번 정한다.
    /// `ps`와 GUI 앱 판정은 잠금 밖에서 한다. 대화형 Codex의 값은 공유 데몬의 것이라 앱이 고쳐 쓴다.
    /// 감시가 찾은 세션(`req` None)은 터미널 식별 키를 모르므로 비워 두고 첫 hook이 채운다.
    fn note_window(&self, key: &SessionKey, req: Option<&HookRequest>, pid: Option<u32>) {
        let current = lock(&self.state).tracker.window(key).cloned();
        let mut hint = current.clone().unwrap_or_default();
        if hint.env.is_empty()
            && let Some(req) = req
        {
            hint.env = req
                .env
                .iter()
                .filter(|(k, _)| TERMINAL_ENV.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
        }
        if hint.agent_pid.is_none()
            && let Some(p) = pid
        {
            hint.agent_pid = Some(p);
            hint.tty = self.proc(p).and_then(|i| i.tty);
            hint.gui_app = self.gui_ancestor(p);
        }
        if current.as_ref() != Some(&hint) {
            lock(&self.state).tracker.set_window(key, hint);
        }
    }

    /// 에이전트 pid에서 부모를 따라 올라가며(최대 `MAX_ANCESTORS`단계, pid 1에서 멈춤) 처음 만난 GUI 앱.
    fn gui_ancestor(&self, agent: u32) -> Option<GuiApp> {
        let gui = self.gui_app.as_ref()?;
        let mut pid = agent;
        for _ in 0..MAX_ANCESTORS {
            if pid <= 1 {
                return None;
            }
            if let Some(app) = gui(pid) {
                return Some(app);
            }
            // 에이전트 pid는 캐시를 쓰고, 조상은 캐시에 남기지 않는다.
            let info = if pid == agent {
                self.proc(pid)
            } else {
                (self.proc_info)(pid)
            };
            pid = info?.ppid;
        }
        None
    }

    /// cwd의 레포 정보. 5초 캐시이고, git은 캐시 잠금 밖에서 실행한다(같은 cwd를 겹쳐 조회할 수는 있다).
    fn repo_lookup(&self, cwd: &Path, now_ms: u64) -> Option<RepoInfo> {
        if let Some((at, info)) = lock(&self.repos).get(cwd)
            && now_ms.saturating_sub(*at) < REPO_CACHE_MS
        {
            return info.clone();
        }
        let info = (self.repo_info)(cwd);
        let mut repos = lock(&self.repos);
        // 오래된 항목은 버린다(오래 도는 앱에서 cwd가 쌓이지 않게).
        repos.retain(|_, (at, _)| now_ms.saturating_sub(*at) < REPO_CACHE_MS);
        repos.insert(cwd.to_path_buf(), (now_ms, info.clone()));
        info
    }

    /// 이미 답한 수정 직전 요청을 Tracker에 반영한다(이벤트 큐에서, 앞선 이벤트 뒤에).
    fn apply_pre_edit(&self, ev: &CommonEvent) {
        let mut st = lock(&self.state);
        let routed = st.apply(ev);
        if let (Some(k), EventKind::ToolStart(t)) = (routed, &ev.kind)
            && t.kind == ToolKind::Edit
        {
            st.pending_edit.insert(k, t.clone());
        }
    }

    /// 수정 직전이 아닌 요청(이벤트 큐에서): 헤드리스 판별, 레포 정보, Tracker, 수정이 끝났으면 Touch.
    /// `ev.ppid`는 큐에 넣기 전에 정했다.
    fn observe(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        mut ev: CommonEvent,
        pid: Option<u32>,
        now_ms: u64,
    ) {
        // 앱 데이터 폴더에서 온 세션은 다른 앱이 뒤에서 띄운 실행이다(헤드리스로 숨긴다).
        let background = is_app_data_dir(&ev.cwd);
        // 감시가 찾아 기다리게 둔 세션이면 hook이 왔으니 기다리지 않고 띄운다.
        let held = match (&self.opener, background) {
            (Some(w), false) => lock(w).take_held(&ev.key, pid),
            _ => None,
        };
        if let Some(o) = held {
            self.apply_open(o, now_ms);
        }
        let known = lock(&self.state).known_interactive(&ev.key);
        ev.interactive = match known {
            Some(v) => v,
            None => {
                let args = pid.and_then(|p| self.proc(p)).map(|i| i.args);
                let v = if background {
                    Some(false)
                } else {
                    conn.interactive(req, args.as_deref())
                };
                lock(&self.state).interactive.insert(ev.key.clone(), v);
                v
            }
        };

        // git은 어떤 잠금도 잡지 않은 채.
        let repo = self.repo_lookup(&ev.cwd, now_ms);

        let (canonical, headless, edit, ignore, own_warm, worktrees) = {
            let mut st = lock(&self.state);
            let canonical = st.apply(&ev);
            if let Some(k) = &canonical {
                st.session_repo.insert(k.clone(), repo.clone());
            }
            if let Some(r) = &repo {
                st.cwd_repo.insert(ev.cwd.clone(), r.clone());
            }
            let headless = st.is_headless(&ev.key, canonical.as_ref());
            let mut edit = None;
            if let Some(k) = &canonical {
                match &ev.kind {
                    EventKind::ToolStart(t) if t.kind == ToolKind::Edit => {
                        st.pending_edit.insert(k.clone(), t.clone());
                    }
                    EventKind::ToolEnd { tool, ok } => {
                        let done = match tool {
                            Some(t) if t.kind == ToolKind::Edit => {
                                st.pending_edit.remove(k);
                                Some(t.clone())
                            }
                            Some(_) => None,
                            None => st.pending_edit.remove(k),
                        };
                        if *ok {
                            edit = done;
                        }
                    }
                    _ => {}
                }
            }
            // 이 세션 worktree에서 미리 계산해 둘 파일: 같은 레포에서 누군가 수정한 파일.
            let own_warm: Vec<PathBuf> = match (&repo, headless) {
                (Some(r), false) => st
                    .touches
                    .files_in_repo(&r.repo_id)
                    .into_iter()
                    .map(|f| r.root.join(f))
                    .collect(),
                _ => Vec::new(),
            };
            st.prune();
            st.refresh_conflicts();
            (
                canonical,
                headless,
                edit,
                st.ignore.clone(),
                own_warm,
                st.worktrees_by_repo(),
            )
        };
        if let Some(k) = &canonical {
            self.note_window(k, Some(req), pid);
        }

        let mut warm = own_warm;
        let mut new_touches = Vec::new();
        if let (Some(tool), Some(key), false) = (edit, canonical, headless) {
            for file in &tool.files {
                let Some(t) = self.make_touch(&key, &tool, file, repo.as_ref(), &ignore, now_ms)
                else {
                    continue;
                };
                // 같은 레포의 다른 세션 worktree에서도 같은 파일을 미리 계산한다.
                for root in worktrees.get(&t.repo_id).into_iter().flatten() {
                    warm.push(root.join(&t.file));
                }
                warm.push(t.worktree.join(&t.file));
                new_touches.push(t);
            }
        }
        self.warm(warm);

        if !new_touches.is_empty() {
            // 수정한 worktree의 HEAD(잠금 밖에서 git). 나중에 되돌림과 커밋을 가른다.
            let mut heads: HashMap<PathBuf, Option<String>> = HashMap::new();
            for t in &new_touches {
                heads
                    .entry(t.worktree.clone())
                    .or_insert_with(|| head_commit(&t.worktree));
            }
            {
                let mut st = lock(&self.state);
                let live: HashSet<SessionKey> =
                    st.tracker.sessions().into_iter().map(|s| s.key).collect();
                for t in new_touches {
                    if live.contains(&t.key) {
                        st.edited_repos.insert(t.repo_id.clone());
                        let head = heads.get(&t.worktree).cloned().flatten();
                        st.edit_heads.insert(touch_id(&t), head);
                        st.touches.record(t);
                    }
                }
                st.refresh_conflicts();
            }
            self.schedule_recompute(now_ms);
        }
        self.prune_functions();
    }

    /// 수정이 끝난 파일 하나의 Touch. 무시 규칙이나 `.gitignore`에 걸리면 None.
    fn make_touch(
        &self,
        key: &SessionKey,
        tool: &ToolInfo,
        file: &Path,
        session_repo: Option<&RepoInfo>,
        ignore: &IgnoreRules,
        now_ms: u64,
    ) -> Option<Touch> {
        let repo = match session_repo {
            Some(r) if relative_path(&r.root, file).is_some() => r.clone(),
            _ => self.repo_lookup(file.parent()?, now_ms)?,
        };
        let rel = relative_path(&repo.root, file)?;
        if ignore.is_ignored(&rel) || pet_git::is_ignored(&repo.root, &rel) {
            return None;
        }
        let path = repo.root.join(&rel);
        let content = std::fs::read_to_string(&path).ok();
        let lines = match (&content, tool.edit.as_ref()) {
            (Some(c), Some(e)) if !e.whole_file => {
                e.new_text.as_deref().and_then(|n| locate_lines(c, n))
            }
            _ => None,
        };
        let function = match (&content, lines) {
            (Some(c), Some(l)) => function_spans(&path, c)
                .and_then(|spans| innermost_function(&spans, l).map(str::to_string)),
            _ => None,
        };
        Some(Touch {
            key: key.clone(),
            repo_id: repo.repo_id,
            worktree: repo.root,
            branch: repo.branch,
            file: rel,
            lines,
            function,
            at_ms: now_ms,
            merged_into: Vec::new(),
        })
    }

    /// 파일들의 함수 범위를 미리 계산한다(tree-sitter는 잠금 밖에서).
    fn warm(&self, paths: Vec<PathBuf>) {
        let paths: BTreeSet<PathBuf> = paths.into_iter().collect();
        for p in paths {
            if !lock(&self.functions).is_stale(&p) {
                continue;
            }
            if let Some(f) = FileFunctions::compute(&p) {
                lock(&self.functions).insert(p, f);
            }
        }
    }

    /// 수정 직전 요청: 캐시된 Touch와 캐시된 tree-sitter 결과만으로 바로 답한다.
    /// git, tree-sitter, `ps`를 부르지 않는다. 헤드리스 판별도 다음 요청으로 미룬다.
    /// Tracker 반영은 하지 않고, 반영할 이벤트(pid·대화형 여부를 채운 것)를 돌려준다.
    fn pre_edit(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        mut ev: CommonEvent,
        now_ms: u64,
    ) -> (HookReply, CommonEvent) {
        let found = {
            let st = lock(&self.state);
            ev.ppid = st.agent_pid.get(&ev.key).copied().or(req.ppid);
            ev.interactive = st
                .known_interactive(&ev.key)
                .flatten()
                .or_else(|| is_app_data_dir(&ev.cwd).then_some(false));
            match &ev.kind {
                EventKind::ToolStart(tool)
                    if conn.capability() == Capability::Full && tool.kind == ToolKind::Edit =>
                {
                    st.warn_context(&ev).map(|c| (c, tool.clone()))
                }
                _ => None,
            }
        };
        let reply = match found {
            Some(((editor, repo, ignore), tool)) => self.warn_reply(
                conn,
                req,
                &ev,
                editor,
                tool,
                repo,
                ignore,
                EditPoint::Before,
                now_ms,
            ),
            None => HookReply::empty(),
        };
        (reply, ev)
    }

    /// 수정이 끝난 요청(`Capability::PostEditWarning`): 방금 끝난 성공한 수정으로 수정 직전 경로와 같은
    /// 규칙(수정한 세션에게만, 2단계 이상 또는 같은 worktree, 10분 중복 억제)으로 경고를 정한다.
    /// 캐시된 Touch와 tree-sitter 캐시만 보고 git, tree-sitter, `ps`를 부르지 않는다. Tracker 반영은 하지 않는다.
    fn post_edit(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        ev: &CommonEvent,
        now_ms: u64,
    ) -> HookReply {
        let EventKind::ToolEnd {
            tool: Some(tool),
            ok: true,
        } = &ev.kind
        else {
            return HookReply::empty();
        };
        if tool.kind != ToolKind::Edit {
            return HookReply::empty();
        }
        let Some((editor, repo, ignore)) = lock(&self.state).warn_context(ev) else {
            return HookReply::empty();
        };
        self.warn_reply(
            conn,
            req,
            ev,
            editor,
            tool.clone(),
            repo,
            ignore,
            EditPoint::After,
            now_ms,
        )
    }

    /// 경고 판단(캐시만): 수정 대상의 Touch를 만들고 다른 세션의 캐시된 Touch와 비교한다.
    #[allow(clippy::too_many_arguments)]
    fn warn_reply(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        ev: &CommonEvent,
        editor: SessionKey,
        tool: ToolInfo,
        repo: Option<RepoInfo>,
        ignore: IgnoreRules,
        point: EditPoint,
        now_ms: u64,
    ) -> HookReply {
        // 레포 정보가 아직 없으면 git 없이 파일만 읽어 구한다.
        let repo = repo.or_else(|| repo_info_from_files(&ev.cwd));

        let mut targets = Vec::new();
        for file in &tool.files {
            let r = match &repo {
                Some(r) if relative_path(&r.root, file).is_some() => r.clone(),
                _ => match file.parent().and_then(repo_info_from_files) {
                    Some(r) => r,
                    None => continue,
                },
            };
            let Some(rel) = relative_path(&r.root, file) else {
                continue;
            };
            if ignore.is_ignored(&rel) {
                continue;
            }
            let path = r.root.join(&rel);
            let content = std::fs::read_to_string(&path).ok();
            let edit = tool.edit.as_ref().filter(|e| !e.whole_file);
            // 수정 직전에는 지금 파일에서 바꿀 글(old), 수정 뒤에는 바뀐 글(new)의 줄.
            let lines = match (&content, edit) {
                (Some(c), Some(e)) => match point {
                    EditPoint::Before => e.old_text.as_deref(),
                    EditPoint::After => e.new_text.as_deref(),
                }
                .and_then(|t| locate_lines(c, t)),
                _ => None,
            };
            // 캐시가 없거나 파일이 캐시와 다르면 함수 None(1단계)으로 본다.
            let function = {
                let cache = lock(&self.functions);
                let now = match (&content, lines) {
                    (Some(c), Some(l)) => cache.function_at(&path, c, l),
                    _ => None,
                };
                // 수정 뒤에는 캐시가 보통 수정 전 내용이다: 그 내용에서 바꾼 글(old)의 함수를 쓴다.
                now.or_else(|| match (point, edit.and_then(|e| e.old_text.as_deref())) {
                    (EditPoint::After, Some(old)) => cache.function_of_text(&path, old),
                    _ => None,
                })
            };
            targets.push(Touch {
                key: editor.clone(),
                repo_id: r.repo_id,
                worktree: r.root,
                branch: r.branch,
                file: rel,
                lines,
                function,
                at_ms: now_ms,
                merged_into: Vec::new(),
            });
        }

        let mut st = lock(&self.state);
        let infos = st.tracker.sessions();
        let tags = st.tags(&infos);
        let others: Vec<Touch> = st
            .touches
            .all()
            .iter()
            .filter(|t| t.key != editor)
            .cloned()
            .collect();
        for target in targets {
            let Some(mut w) = st.policy.decide(&editor, &target, &others, &tags, now_ms) else {
                continue;
            };
            let (a, b) = ordered(&editor, &w.other);
            // `decide`는 1–2단계만 낸다. merge-tree로 확정된 쌍·파일이면 3단계 문구로 올린다.
            if st.confirmed.contains(&(a, b, w.file.clone())) {
                w.level = 3;
            }
            let text = warning_text(&w, &self.app_name);
            return HookReply {
                stdout: conn.warning_stdout(&text, req),
            };
        }
        HookReply::empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ps_line_reads_tty() {
        let p = parse_ps_line("  1795 ttys000  -/bin/zsh -l").unwrap();
        assert_eq!(p.ppid, 1795);
        assert_eq!(p.tty.as_deref(), Some("ttys000"));
        assert_eq!(p.args, "-/bin/zsh -l");
        let none = parse_ps_line("    0 ??       /sbin/launchd").unwrap();
        assert_eq!(none.tty, None);
        assert_eq!(none.args, "/sbin/launchd");
        assert_eq!(parse_ps_line("12 ? init").unwrap().tty, None);
    }

    /// 보낼 차례를 기다리는 사이 상태가 바뀌면 옛 snapshot이 아니라 지금 상태를 보낸다.
    #[test]
    fn publish_sends_the_state_at_send_time() {
        let cfg = EngineConfig::new("/nonexistent-data".into(), "t".into(), AppConfig::default());
        let e = Engine::new(cfg, Vec::new()).with_repo_info(|_| None);
        let rx = e.subscribe();
        let event = |id: &str| CommonEvent {
            key: SessionKey {
                agent: AgentId::Claude,
                id: id.into(),
            },
            at_ms: 1,
            cwd: "/tmp".into(),
            ppid: None,
            interactive: Some(true),
            from_subagent: false,
            creates_session: true,
            kind: EventKind::PromptSubmit,
        };
        lock(&e.state).apply(&event("a"));
        std::thread::scope(|s| {
            let turn = lock(&e.last_sent);
            s.spawn(|| e.publish());
            std::thread::sleep(Duration::from_millis(200));
            lock(&e.state).apply(&event("b"));
            drop(turn);
        });
        assert_eq!(rx.try_iter().last(), Some(e.snapshot()));
    }
}
