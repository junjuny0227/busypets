//! 펫 클릭으로 에이전트 창 가져오기: OS와 무관한 판단 (계획 4 Task 7a).
//!
//! 방법(`Focuser`)은 정해진 차례(cmux → iTerm2 → Terminal.app → Orca → VS Code·Cursor → 앱 활성화)로,
//! 맞는 것(`applies`)만 부르고 실패하면 다음으로 간다. 모두 안 되면 `NothingKnown`이고 앞 앱은 클릭 전
//! 그대로다(로그만 남긴다). 실제 방법(AppleScript, CLI, `NSRunningApplication`)은 `platform::macos::focus`에 있다.

pub mod codex;
pub mod ids;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

use pet_core::event::{AgentId, SessionKey};
use pet_core::session::WindowHint;
use pet_core::view::SessionView;

use crate::brand::APP_NAME;

use self::ids::{TermIds, dev_tty, env_bundle_id, resolve, term_ids, valid_bundle_id};

/// 창을 가져올 세션. snapshot의 `SessionInfo`로 만든다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusTarget {
    pub agent: AgentId,
    pub cwd: PathBuf,
    /// 편집기 창을 고를 때 쓰는 작업 트리 루트. 없으면 `cwd`.
    pub worktree_root: Option<PathBuf>,
    pub hint: WindowHint,
}

impl FocusTarget {
    pub fn from_view(view: &SessionView) -> FocusTarget {
        FocusTarget {
            agent: view.info.key.agent,
            cwd: view.info.cwd.clone(),
            worktree_root: None,
            hint: view.info.window.clone().unwrap_or_default(),
        }
    }
}

/// 방법. 순서가 곧 부르는 차례다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Method {
    Cmux,
    Iterm,
    TerminalApp,
    Orca,
    Editor,
    Activate,
}

/// 앱 활성화 대상. pid(프로세스 사슬의 GUI 앱)가 있으면 그것을, 없으면 번들 ID로 실행 중인 앱을 찾는다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppRef {
    pub pid: Option<u32>,
    pub bundle_id: Option<String>,
}

impl Method {
    pub const ALL: [Method; 6] = [
        Method::Cmux,
        Method::Iterm,
        Method::TerminalApp,
        Method::Orca,
        Method::Editor,
        Method::Activate,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Method::Cmux => "cmux",
            Method::Iterm => "iterm2",
            Method::TerminalApp => "terminal",
            Method::Orca => "orca",
            Method::Editor => "editor",
            Method::Activate => "activate",
        }
    }

    /// 이 방법에 필요한 식별값이 다 있는지(형식 검사를 통과한 값만 센다).
    pub fn applies(self, t: &FocusTarget) -> bool {
        let ids = term_ids(&t.hint);
        let has_tty = t.hint.tty.as_deref().and_then(dev_tty).is_some();
        match self {
            Method::Cmux => ids.iter().any(|i| matches!(i, TermIds::Cmux { .. })),
            Method::Iterm => ids
                .iter()
                .any(|i| matches!(i, TermIds::Iterm { uuid } if uuid.is_some() || has_tty)),
            Method::TerminalApp => has_tty && ids.contains(&TermIds::TerminalApp),
            Method::Orca => ids.iter().any(|i| matches!(i, TermIds::Orca { .. })),
            Method::Editor => ids.iter().any(|i| matches!(i, TermIds::Editor { .. })),
            Method::Activate => activation_target(t).is_some(),
        }
    }
}

/// 앱 활성화 대상: 프로세스 사슬의 GUI 앱, 없으면 환경 변수로 본 터미널의 번들 ID(Orca는 사슬이 GUI 앱에 닿지
/// 않는다, Step 0). 환경 변수가 GUI 앱과 다른 터미널을 가리키면 GUI 앱만 쓴다.
pub fn activation_target(t: &FocusTarget) -> Option<AppRef> {
    if let Some(g) = &t.hint.gui_app {
        return Some(AppRef {
            pid: Some(g.pid),
            bundle_id: valid_bundle_id(&g.bundle_id).then(|| g.bundle_id.clone()),
        });
    }
    let (_, env_ok) = resolve(&t.hint);
    let bundle = env_bundle_id(&t.hint).filter(|_| env_ok)?;
    Some(AppRef {
        pid: None,
        bundle_id: Some(bundle),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FocusError {
    /// 식별값에 맞는 창·탭이 없다.
    NotFound,
    /// 실행하지 못했거나 실패했다(자동화 거부 -1743, 시간 초과 포함).
    Failed(String),
}

impl std::fmt::Display for FocusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FocusError::NotFound => f.write_str("not found"),
            FocusError::Failed(e) => f.write_str(e),
        }
    }
}

/// 창 가져오기 방법 하나.
pub trait Focuser {
    fn method(&self) -> Method;

    fn name(&self) -> &'static str {
        self.method().name()
    }

    fn applies(&self, t: &FocusTarget) -> bool {
        self.method().applies(t)
    }

    fn focus(&self, t: &FocusTarget) -> Result<(), FocusError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusOutcome {
    /// 이 방법으로 가져왔다.
    Focused(&'static str),
    /// 쓸 수 있는 방법이 없거나 모두 실패했다. 앞 앱은 클릭 전 그대로다.
    NothingKnown,
}

/// 정해진 차례로 맞는 방법만 부르고, 실패하면 다음으로 간다. 넣은 순서와 관계없다.
pub fn focus_chain(focusers: &[&dyn Focuser], t: &FocusTarget) -> FocusOutcome {
    let mut order: Vec<&dyn Focuser> = focusers.to_vec();
    order.sort_by_key(|f| f.method());
    for f in order {
        if !f.applies(t) {
            continue;
        }
        match f.focus(t) {
            Ok(()) => return FocusOutcome::Focused(f.name()),
            Err(e) => eprintln!("{APP_NAME}: focus {} failed: {e}", f.name()),
        }
    }
    FocusOutcome::NothingKnown
}

// ---- 작업 스레드 ----

struct Slot {
    pending: Option<(SessionKey, FocusTarget)>,
    closed: bool,
}

/// 창 가져오기 작업 스레드. 메인 스레드는 기다리지 않는다(`osascript`와 CLI는 느릴 수 있고, 첫 자동화 허용 창은
/// 사용자가 답할 때까지 막힌다). 도는 동안 온 요청은 마지막 것 하나만 남긴다.
pub struct FocusWorker {
    slot: Arc<(Mutex<Slot>, Condvar)>,
    done: Receiver<(SessionKey, FocusOutcome)>,
}

impl FocusWorker {
    pub fn spawn<F>(run: F) -> FocusWorker
    where
        F: Fn(&FocusTarget) -> FocusOutcome + Send + 'static,
    {
        let slot = Arc::new((
            Mutex::new(Slot {
                pending: None,
                closed: false,
            }),
            Condvar::new(),
        ));
        let (tx, done) = mpsc::channel();
        let shared = slot.clone();
        std::thread::Builder::new()
            .name(format!("{APP_NAME}-focus"))
            .spawn(move || worker_loop(&shared, &tx, run))
            .expect("spawn focus thread");
        FocusWorker { slot, done }
    }

    /// 요청을 둔다. 아직 시작하지 않은 앞 요청은 버린다.
    pub fn request(&self, key: SessionKey, target: FocusTarget) {
        let (m, cv) = &*self.slot;
        let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
        s.pending = Some((key, target));
        cv.notify_one();
    }

    /// 끝난 요청 하나(없으면 None). 메인 스레드가 폴링한다.
    pub fn try_done(&self) -> Option<(SessionKey, FocusOutcome)> {
        self.done.try_recv().ok()
    }
}

impl Drop for FocusWorker {
    fn drop(&mut self) {
        let (m, cv) = &*self.slot;
        let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
        s.closed = true;
        cv.notify_one();
    }
}

fn worker_loop<F>(slot: &(Mutex<Slot>, Condvar), tx: &Sender<(SessionKey, FocusOutcome)>, run: F)
where
    F: Fn(&FocusTarget) -> FocusOutcome,
{
    let (m, cv) = slot;
    loop {
        let (key, target) = {
            let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if s.closed {
                    return;
                }
                if let Some(req) = s.pending.take() {
                    break req;
                }
                s = cv.wait(s).unwrap_or_else(|e| e.into_inner());
            }
        };
        let out = run(&target);
        if tx.send((key, out)).is_err() {
            return;
        }
    }
}
