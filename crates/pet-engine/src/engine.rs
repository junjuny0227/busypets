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

mod observe;
mod procs;
mod queue;
mod recompute;
mod saved;
mod state;
mod warn;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Condvar, Mutex, MutexGuard};

use pet_agents::{Capability, Connector};
use pet_core::classify::BuildPatterns;
use pet_core::event::SessionKey;
use pet_core::session::{GuiApp, Tracker, TrackerConfig};
use pet_core::view::Snapshot;
use pet_core::warning::WarnPolicy;
use pet_git::{GitError, RepoInfo, merge_conflict_files, merge_supported, repo_info};
use pet_ipc::{HookReply, HookRequest};

use crate::ack::ActiveApp;
use crate::config::AppConfig;
use crate::opened::{OpenWatcher, Opened};
use crate::touches::{FunctionCache, TouchStore};
pub use procs::{ProcInfo, default_proc_info};
use queue::{Events, Job};
use recompute::Sched;
use state::{State, ignore_rules};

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

type ProcFn = Box<dyn Fn(u32) -> Option<ProcInfo> + Send + Sync>;

type GuiFn = Box<dyn Fn(u32) -> Option<GuiApp> + Send + Sync>;

type MergeFn = Box<dyn Fn(&Path, &Path) -> Result<Vec<String>, GitError> + Send + Sync>;

type RepoFn = Box<dyn Fn(&Path) -> Option<RepoInfo> + Send + Sync>;

/// pid의 시작 시각(없으면 None). `with_alive`.
type AliveFn = Box<dyn Fn(u32) -> Option<u64> + Send + Sync>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // 다른 스레드가 panic해도 상태는 계속 쓴다(hook 응답이 멈추지 않게).
    m.lock().unwrap_or_else(|e| e.into_inner())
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
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use pet_core::event::{AgentId, CommonEvent, EventKind};

    use super::*;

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
