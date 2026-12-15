//! 엔진: hook 요청을 해석해 세션 상태, 수정 범위, 충돌, 경고를 묶는다(계획 2 Task 13).
//!
//! 잠금 규칙: 큰 상태는 `state` 하나에 두고, git·tree-sitter·`ps` 호출은 이 잠금을 잡지 않은 채 한다.
//! 레포 정보 캐시(`repos`, git 실행)와 tree-sitter 캐시(`functions`)는 각각 따로 잠근다.
//! 두 잠금을 겹쳐 잡지 않는다(`publish`의 `last_sent` → `subscribers` 순서만 예외).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pet_agents::{Capability, Connector};
use pet_core::classify::BuildPatterns;
use pet_core::conflict::{Conflict, IgnoreRules, Touch, detect, levels_by_session};
use pet_core::event::{AgentId, CommonEvent, EventKind, SessionKey, ToolInfo, ToolKind};
use pet_core::session::{SessionInfo, Tracker, TrackerConfig};
use pet_core::view::{RepoLabel, SessionView, Snapshot, name_tags};
use pet_core::warning::{ConflictView, WarnPolicy, warning_text};
use pet_git::{
    Enclosing, GitError, RepoCache, RepoInfo, enclosing_function, locate_lines,
    merge_conflict_files, relative_path,
};
use pet_ipc::{HookReply, HookRequest};

use crate::config::AppConfig;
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

/// 프로세스 하나의 부모 pid와 명령줄(`ps -o ppid=,args=`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcInfo {
    pub ppid: u32,
    pub args: String,
}

type ProcFn = Box<dyn Fn(u32) -> Option<ProcInfo> + Send + Sync>;
type MergeFn = Box<dyn Fn(&Path, &Path) -> Result<Vec<String>, GitError> + Send + Sync>;
type PairFile = (SessionKey, SessionKey, String);
/// (a, b, a의 worktree, b의 worktree)
type PairWorktrees = (SessionKey, SessionKey, PathBuf, PathBuf);

/// hook 명령을 띄우는 셸. hook의 부모가 이것이면 한 단계 위가 에이전트다.
const SHELLS: [&str; 4] = ["sh", "bash", "zsh", "dash"];

/// 기본 프로세스 조회: `ps -o ppid=,args= -p <pid>`(macOS와 Linux에서 같다). 없으면 None.
pub fn default_proc_info(pid: u32) -> Option<ProcInfo> {
    let out = Command::new("ps")
        .args(["-o", "ppid=,args=", "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| !l.trim().is_empty())?.trim();
    let (ppid, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    Some(ProcInfo {
        ppid: ppid.parse().ok()?,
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
}

impl State {
    /// Tracker에 넣고 이벤트가 들어간 세션의 snapshot 키를 돌려준다. 버려졌으면 None.
    ///
    /// Tracker는 별칭(Copilot `call_…`, `/clear`)을 밖에 알려 주지 않으므로, 넣기 전후 세션 요약을
    /// 비교해 바뀐 세션을 찾는다. 한 번 찾은 별칭은 기억한다.
    fn apply(&mut self, ev: &CommonEvent) -> Option<SessionKey> {
        let before: HashMap<SessionKey, SessionInfo> = self
            .tracker
            .sessions()
            .into_iter()
            .map(|s| (s.key.clone(), s))
            .collect();
        self.tracker.apply(ev);
        let after = self.tracker.sessions();
        if after.iter().any(|s| s.key == ev.key) {
            return Some(ev.key.clone());
        }
        if let Some(t) = self.aliases.get(&ev.key)
            && after.iter().any(|s| &s.key == t)
        {
            return Some(t.clone());
        }
        let changed: Vec<&SessionInfo> = after
            .iter()
            .filter(|s| before.get(&s.key).is_some_and(|b| b != *s))
            .collect();
        if let [one] = changed.as_slice() {
            self.aliases.insert(ev.key.clone(), one.key.clone());
            return Some(one.key.clone());
        }
        None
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
        let pids: HashSet<u32> = self.agent_pid.values().copied().collect();
        self.procs.retain(|p, _| pids.contains(p));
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
    app_name: String,
    recompute_ms: u64,
    merge_slow_ms: u64,
    connectors: Vec<Box<dyn Connector>>,
    proc_info: ProcFn,
    merge_check: MergeFn,
    state: Mutex<State>,
    repos: Mutex<RepoCache>,
    functions: Mutex<FunctionCache>,
    /// 재계산은 한 번에 하나만.
    recompute_gate: Mutex<()>,
    sched: Mutex<Sched>,
    sched_cv: Condvar,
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
            app_name: cfg.app_name,
            recompute_ms: cfg.recompute_ms,
            merge_slow_ms: cfg.merge_slow_ms,
            connectors,
            proc_info: Box::new(default_proc_info),
            merge_check: Box::new(merge_conflict_files),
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
            }),
            repos: Mutex::new(RepoCache::new()),
            functions: Mutex::new(FunctionCache::default()),
            recompute_gate: Mutex::new(()),
            sched: Mutex::new(Sched::default()),
            sched_cv: Condvar::new(),
            subscribers: Mutex::new(Vec::new()),
            last_sent: Mutex::new(None),
        }
    }

    /// 프로세스 조회를 바꾼다(테스트용). 기본은 `ps -o ppid=,args= -p <pid>`.
    pub fn with_proc_info(
        self,
        f: impl Fn(u32) -> Option<ProcInfo> + Send + Sync + 'static,
    ) -> Engine {
        Engine {
            proc_info: Box::new(f),
            ..self
        }
    }

    /// 머지 충돌 확인을 바꾼다(테스트용). 기본은 `pet_git::merge_conflict_files`.
    pub fn with_merge_check(
        self,
        f: impl Fn(&Path, &Path) -> Result<Vec<String>, GitError> + Send + Sync + 'static,
    ) -> Engine {
        Engine {
            merge_check: Box::new(f),
            ..self
        }
    }

    /// hook 요청 하나를 처리한다. 모르는 에이전트나 쓰지 않는 이벤트는 빈 응답이다.
    pub fn handle(&self, req: HookRequest, now_ms: u64) -> HookReply {
        let Some(conn) = self
            .connectors
            .iter()
            .find(|c| c.id().as_str() == req.agent)
        else {
            return HookReply::empty();
        };
        let Some(ev) = conn.parse(&req, now_ms) else {
            return HookReply::empty();
        };
        let reply = if conn.is_pre_edit(&req) {
            self.pre_edit(conn.as_ref(), &req, ev, now_ms)
        } else {
            self.observe(conn.as_ref(), &req, ev, now_ms);
            HookReply::empty()
        };
        self.publish();
        reply
    }

    /// 1초마다: 일시 상태 만료, 조용한 시간, 끝난 프로세스의 세션 정리.
    pub fn tick(&self, now_ms: u64) {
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
        self.publish();
    }

    /// 충돌을 다시 계산한다. 서로 다른 브랜치의 겹친 쌍만 `git merge-tree`로 3단계를 확인한다.
    pub fn recompute(&self, now_ms: u64) {
        let _gate = lock(&self.recompute_gate);
        let _ = now_ms;
        let (touches, ignore, slow, edited) = {
            let mut st = lock(&self.state);
            let edited = std::mem::take(&mut st.edited_repos);
            (
                st.touches.all().to_vec(),
                st.ignore.clone(),
                st.slow_repos.clone(),
                edited,
            )
        };

        // (a, b, a의 worktree, b의 worktree) → 레포, 겹친 파일
        let mut pairs: BTreeMap<PairWorktrees, (String, BTreeSet<String>)> = BTreeMap::new();
        for c in detect(&touches, &ignore, &HashSet::new()) {
            let find = |k: &SessionKey| touches.iter().find(|t| &t.key == k && t.file == c.file);
            let (Some(ta), Some(tb)) = (find(&c.a), find(&c.b)) else {
                continue;
            };
            if ta.branch == tb.branch {
                continue;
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
            st.slow_repos.extend(newly_slow);
            st.confirmed
                .retain(|(a, b, _)| !checked.contains(&(a.clone(), b.clone())));
            st.confirmed.extend(found);
            st.refresh_conflicts();
        }
        self.publish();
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.state).snapshot()
    }

    /// snapshot이 바뀔 때마다 받는다. 처음에 지금 snapshot을 한 번 보낸다.
    pub fn subscribe(&self) -> Receiver<Snapshot> {
        let (tx, rx) = channel();
        let _ = tx.send(self.snapshot());
        lock(&self.subscribers).push(tx);
        rx
    }

    /// 앱 설정을 바꾼다. 엔진은 `conflict_warnings`와 `ignore`를 곧바로 쓴다.
    /// `build_patterns`는 Tracker를 만들 때만 정해지므로 엔진을 다시 만들 때 적용된다.
    pub fn set_app_config(&self, app: AppConfig) {
        {
            let mut st = lock(&self.state);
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
        let snap = self.snapshot();
        let mut last = lock(&self.last_sent);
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
        lock(&self.state).agent_pid.insert(key.clone(), pid);
        Some(pid)
    }

    /// 수정 직전이 아닌 요청: 에이전트 pid, 헤드리스 판별, 레포 정보, Tracker, 수정이 끝났으면 Touch.
    fn observe(&self, conn: &dyn Connector, req: &HookRequest, mut ev: CommonEvent, now_ms: u64) {
        let pid = self.agent_pid(conn, req, &ev.key);
        ev.ppid = pid.or(req.ppid);

        let known = lock(&self.state).known_interactive(&ev.key);
        ev.interactive = match known {
            Some(v) => v,
            None => {
                let args = pid.and_then(|p| self.proc(p)).map(|i| i.args);
                let v = conn.interactive(req, args.as_deref());
                lock(&self.state).interactive.insert(ev.key.clone(), v);
                v
            }
        };

        // git은 `state` 잠금 밖에서(레포 캐시 잠금만 잡는다).
        let repo = lock(&self.repos).get(&ev.cwd, now_ms);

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
            {
                let mut st = lock(&self.state);
                let live: HashSet<SessionKey> =
                    st.tracker.sessions().into_iter().map(|s| s.key).collect();
                for t in new_touches {
                    if live.contains(&t.key) {
                        st.edited_repos.insert(t.repo_id.clone());
                        st.touches.record(t);
                    }
                }
                st.refresh_conflicts();
            }
            self.schedule_recompute(now_ms);
        }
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
            _ => lock(&self.repos).get(file.parent()?, now_ms)?,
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
            (Some(c), Some(l)) => match enclosing_function(&path, c, l) {
                Enclosing::Function(name) => Some(name),
                _ => None,
            },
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
        })
    }

    /// 파일들의 줄별 감싸는 함수를 미리 계산한다(tree-sitter는 잠금 밖에서).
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
    fn pre_edit(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        mut ev: CommonEvent,
        now_ms: u64,
    ) -> HookReply {
        let (editor, tool, repo, ignore) = {
            let mut st = lock(&self.state);
            ev.ppid = st.agent_pid.get(&ev.key).copied().or(req.ppid);
            ev.interactive = st.known_interactive(&ev.key).flatten();
            let canonical = st.apply(&ev);
            let headless = st.is_headless(&ev.key, canonical.as_ref());
            let (Some(editor), EventKind::ToolStart(tool)) = (canonical, &ev.kind) else {
                return HookReply::empty();
            };
            if tool.kind == ToolKind::Edit {
                st.pending_edit.insert(editor.clone(), tool.clone());
            }
            if headless
                || !st.app.conflict_warnings
                || conn.capability() != Capability::Full
                || tool.kind != ToolKind::Edit
            {
                return HookReply::empty();
            }
            let repo = st
                .cwd_repo
                .get(&ev.cwd)
                .cloned()
                .or_else(|| st.session_repo.get(&editor).cloned().flatten());
            (editor, tool.clone(), repo, st.ignore.clone())
        };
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
            let lines = match (&content, tool.edit.as_ref()) {
                (Some(c), Some(e)) if !e.whole_file => {
                    e.old_text.as_deref().and_then(|o| locate_lines(c, o))
                }
                _ => None,
            };
            // 캐시가 없거나 파일이 캐시와 다르면 함수 None(1단계)으로 본다.
            let function = match (&content, lines) {
                (Some(c), Some(l)) => lock(&self.functions).function_at(&path, c, l),
                _ => None,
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
