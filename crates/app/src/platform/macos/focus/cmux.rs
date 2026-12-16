//! cmux (계획 4 Task 7a).
//!
//! cmux 소켓 CLI는 cmux 밖 프로세스에서 거부된다(Step 0: "cmux 내부에서 시작된 프로세스만 연결할 수 있습니다").
//! 그래서 AppleScript `focus (first terminal whose id is <CMUX_SURFACE_ID>)`로 그 패널(과 워크스페이스)을 고르고
//! `activate`로 앱을 앞으로 가져온다(`focus`만으로는 앞 앱이 되지 않았다).

use super::osascript;
use crate::focus::ids::{TermIds, term_ids};
use crate::focus::{FocusError, FocusTarget, Focuser, Method};

const SCRIPT: &[&str] = &[
    "on run argv",
    "set sid to item 2 of argv",
    "tell application \"cmux\"",
    "focus (first terminal whose id is sid)",
    "activate",
    "end tell",
    "end run",
];

pub struct CmuxFocuser;

impl Focuser for CmuxFocuser {
    fn method(&self) -> Method {
        Method::Cmux
    }

    fn focus(&self, t: &FocusTarget) -> Result<(), FocusError> {
        let Some((workspace, surface)) = term_ids(&t.hint).into_iter().find_map(|i| match i {
            TermIds::Cmux { workspace, surface } => Some((workspace, surface)),
            _ => None,
        }) else {
            return Err(FocusError::NotFound);
        };
        osascript(SCRIPT, &[&workspace, &surface])
    }
}
