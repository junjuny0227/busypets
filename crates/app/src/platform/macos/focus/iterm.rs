//! iTerm2 (계획 4 Task 7a).
//!
//! AppleScript로 모든 창·탭·세션에서 `unique id`가 `ITERM_SESSION_ID`의 UUID와 같은(UUID가 없으면 `tty`가 같은)
//! 세션을 찾아 `activate`한 뒤 그 창·탭·세션을 `select`한다(Step 0, Step 4 확인). 앱 이름은 "iTerm"이다("iTerm2"는 구문 오류).

use super::{NOT_FOUND, osascript};
use crate::focus::ids::{TermIds, dev_tty, term_ids};
use crate::focus::{FocusError, FocusTarget, Focuser, Method};

const SCRIPT_HEAD: &[&str] = &[
    "on run argv",
    "set u to item 1 of argv",
    "set tt to item 2 of argv",
    "tell application \"iTerm\"",
    "repeat with w in windows",
    "repeat with t in tabs of w",
    "repeat with s in sessions of t",
    "if (u is not \"\" and unique id of s is u) or (u is \"\" and tty of s is tt) then",
    // 먼저 activate해야 select w가 그 창을 앞에 둔다. 비활성 상태에서 고른 뒤
    // activate하면 마지막 key 창이 앞으로 왔다(계획 4 Task 7a Step 4 화면 확인).
    "activate",
    "select w",
    "select t",
    "select s",
    "return",
    "end if",
    "end repeat",
    "end repeat",
    "end repeat",
    "end tell",
];

pub struct ItermFocuser;

impl Focuser for ItermFocuser {
    fn method(&self) -> Method {
        Method::Iterm
    }

    fn focus(&self, t: &FocusTarget) -> Result<(), FocusError> {
        let Some(uuid) = term_ids(&t.hint).into_iter().find_map(|i| match i {
            TermIds::Iterm { uuid } => Some(uuid),
            _ => None,
        }) else {
            return Err(FocusError::NotFound);
        };
        let tty = t.hint.tty.as_deref().and_then(dev_tty);
        if uuid.is_none() && tty.is_none() {
            return Err(FocusError::NotFound);
        }
        let not_found = format!("error \"{NOT_FOUND}\"");
        let mut script: Vec<&str> = SCRIPT_HEAD.to_vec();
        script.push(&not_found);
        script.push("end run");
        osascript(
            &script,
            &[uuid.as_deref().unwrap_or(""), tty.as_deref().unwrap_or("")],
        )
    }
}
