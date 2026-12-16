//! 펫 클릭으로 에이전트 창 가져오기: macOS 방법들 (계획 4 Task 7a).
//!
//! 터미널·편집기의 설정은 바꾸지 않는다. 쓰는 것은 그 앱의 AppleScript(`osascript` 하위 프로세스)와 CLI(셸 없이
//! argv, 절대 경로), `NSRunningApplication`뿐이다. hook 환경 변수에서 온 값은 `focus::ids`의 형식 검사를 통과한
//! 것만 쓰고, AppleScript에는 소스가 아니라 `on run argv`의 인자로만 넘긴다.

pub mod activate;
pub mod cmux;
pub mod editor;
pub mod iterm;
pub mod orca;
pub mod procs;
pub mod terminal_app;

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pet_core::event::AgentId;

use self::activate::{ActivateFocuser, MainActivator};
use crate::focus::codex::codex_target;
use crate::focus::{FocusError, FocusOutcome, FocusTarget, Focuser, Method, focus_chain};

/// 하위 프로세스 시간 제한. 첫 자동화 허용 창은 사용자가 답할 때까지 막힌다.
pub const CHILD_TIMEOUT: Duration = Duration::from_secs(30);

const OSASCRIPT: &str = "/usr/bin/osascript";

/// 클릭 하나를 처리한다(작업 스레드). Codex는 TUI 기준으로 고친 뒤 정해진 차례로 방법을 부른다.
pub fn run_chain(t: &FocusTarget, main: &MainActivator) -> FocusOutcome {
    let mut t = if t.agent == AgentId::Codex {
        codex_target(t, &procs::SystemProcs)
    } else {
        t.clone()
    };
    if t.worktree_root.is_none() && Method::Editor.applies(&t) {
        t.worktree_root = pet_git::repo_info(&t.cwd).map(|r| r.root);
    }
    let orca = orca::OrcaFocuser { main: main.clone() };
    let editor = editor::EditorFocuser { main: main.clone() };
    let activate = ActivateFocuser { main: main.clone() };
    let focusers: [&dyn Focuser; 6] = [
        &cmux::CmuxFocuser,
        &iterm::ItermFocuser,
        &terminal_app::TerminalAppFocuser,
        &orca,
        &editor,
        &activate,
    ];
    focus_chain(&focusers, &t)
}

/// AppleScript를 돌린다. `lines`는 고정된 소스이고, 값은 `args`로만 넘긴다(`on run argv`).
fn osascript(lines: &[&str], args: &[&str]) -> Result<(), FocusError> {
    let mut argv: Vec<&str> = Vec::new();
    for l in lines {
        argv.push("-e");
        argv.push(l);
    }
    argv.extend_from_slice(args);
    run(Path::new(OSASCRIPT), &argv)
}

/// 셸 없이 실행하고 끝날 때까지(최대 [`CHILD_TIMEOUT`]) 기다린다. 종료 코드가 0이 아니면 Err.
fn run(program: &Path, args: &[&str]) -> Result<(), FocusError> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| FocusError::Failed(format!("{}: {e}", program.display())))?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() >= CHILD_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(FocusError::Failed(format!(
                    "{}: timed out after {}s",
                    program.display(),
                    CHILD_TIMEOUT.as_secs()
                )));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(FocusError::Failed(e.to_string())),
        }
    };
    if status.success() {
        return Ok(());
    }
    let mut err = String::new();
    if let Some(mut s) = child.stderr.take() {
        let _ = s.read_to_string(&mut err);
    }
    let err = err.trim();
    if err.contains(NOT_FOUND) {
        Err(FocusError::NotFound)
    } else if err.contains("-1743") {
        Err(FocusError::Failed(format!(
            "automation not allowed (-1743): {err}"
        )))
    } else {
        Err(FocusError::Failed(format!(
            "{}: {status}: {err}",
            program.display()
        )))
    }
}

/// 스크립트가 창을 찾지 못했을 때 내는 오류 문구.
const NOT_FOUND: &str = "busypets: not found";
