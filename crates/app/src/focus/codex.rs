//! 대화형 Codex의 TUI 프로세스 고르기 (계획 4 Task 7a).
//!
//! 대화형 Codex의 hook은 공유 `codex app-server` 데몬에서 돈다. 그래서 hook 환경 변수, 에이전트 pid, tty,
//! `gui_app`은 데몬을 처음 띄운 터미널의 것이라 그대로 믿으면 다른 탭을 앞으로 가져온다(스펙 6.3, 계획 2
//! "변경 기록" 2026-12-16). 세션 cwd에서 도는 TUI를 찾아 그 기준으로 고친다.

use std::path::PathBuf;

use pet_core::event::AgentId;
use pet_core::session::GuiApp;

use super::FocusTarget;
use super::ids::env_bundle_id;

/// 데몬이 아닌 `codex` 프로세스(TUI) 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TuiProc {
    pub pid: u32,
    pub cwd: PathBuf,
    /// `ttys003`.
    pub tty: Option<String>,
    /// 부모를 따라 올라가 처음 만난 GUI 앱.
    pub gui_app: Option<GuiApp>,
}

/// 이름이 `codex`이고 `app-server`가 아닌 프로세스 목록.
pub trait ProcScan {
    fn codex_tuis(&self) -> Vec<TuiProc>;
}

/// Codex 세션의 창 식별값을 TUI 기준으로 고친다. Codex가 아니면 그대로다.
/// - cwd가 세션 cwd와 같은 TUI가 하나면 그 pid·tty·`gui_app`으로 바꾸고, 환경 변수 식별값은 그 `gui_app`이 같은
///   터미널(번들 ID)일 때만 남긴다.
/// - 여럿이거나 없으면 환경 변수 식별값과 tty를 지우고 `gui_app`만 남긴다(앱 활성화만 된다).
pub fn codex_target(t: &FocusTarget, procs: &dyn ProcScan) -> FocusTarget {
    if t.agent != AgentId::Codex {
        return t.clone();
    }
    let mut out = t.clone();
    let tuis: Vec<TuiProc> = procs
        .codex_tuis()
        .into_iter()
        .filter(|p| p.cwd == t.cwd)
        .collect();
    match tuis.as_slice() {
        [tui] => {
            let same_terminal = match (&tui.gui_app, env_bundle_id(&t.hint)) {
                (Some(g), Some(env)) => g.bundle_id == env,
                _ => false,
            };
            if !same_terminal {
                out.hint.env.clear();
            }
            out.hint.agent_pid = Some(tui.pid);
            out.hint.tty = tui.tty.clone();
            out.hint.gui_app = tui.gui_app.clone();
        }
        _ => {
            out.hint.env.clear();
            out.hint.tty = None;
            out.hint.agent_pid = None;
        }
    }
    out
}
