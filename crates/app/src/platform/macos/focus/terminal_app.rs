//! Terminal.app (계획 4 Task 7a).
//!
//! AppleScript로 `tty`가 에이전트 tty(`/dev/ttys003`)인 탭을 찾아 `activate` → `selected` → 창 `index` 1 차례로
//! 한다. `activate` 없이 `index`만 바꾸면 그 창이 앞 창이 되지 않았다(Step 0, 두 번 확인).

use super::{NOT_FOUND, osascript};
use crate::focus::ids::dev_tty;
use crate::focus::{FocusError, FocusTarget, Focuser, Method};

const SCRIPT_HEAD: &[&str] = &[
    "on run argv",
    "set tt to item 1 of argv",
    "tell application \"Terminal\"",
    "repeat with w in windows",
    "repeat with t in tabs of w",
    "if tty of t is tt then",
    "set wid to id of w",
    "activate",
    "set selected of t to true",
    "set index of window id wid to 1",
    "return",
    "end if",
    "end repeat",
    "end repeat",
    "end tell",
];

pub struct TerminalAppFocuser;

impl Focuser for TerminalAppFocuser {
    fn method(&self) -> Method {
        Method::TerminalApp
    }

    fn focus(&self, t: &FocusTarget) -> Result<(), FocusError> {
        let tty = t
            .hint
            .tty
            .as_deref()
            .and_then(dev_tty)
            .ok_or(FocusError::NotFound)?;
        let not_found = format!("error \"{NOT_FOUND}\"");
        let mut script: Vec<&str> = SCRIPT_HEAD.to_vec();
        script.push(&not_found);
        script.push("end run");
        osascript(&script, &[&tty])
    }
}
