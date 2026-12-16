//! Orca (계획 4 Task 7a).
//!
//! `orca terminal switch --terminal <ORCA_TERMINAL_HANDLE>`("Ask Orca to show a terminal tab")로 그 탭을 고르고,
//! 번들 ID로 Orca를 활성화한다. Orca 셸의 부모 사슬은 `orca-terminal-host` 데몬(ppid 1)에서 끝나 GUI 앱에 닿지
//! 않는다(Step 0). CLI는 앱 번들 안(`Contents/Resources/bin/orca`)에서 절대 경로로 찾는다.

use std::path::PathBuf;

use super::activate::{MainActivator, app_bundle_path};
use super::run;
use crate::focus::ids::{TermIds, Terminal, term_ids};
use crate::focus::{AppRef, FocusError, FocusTarget, Focuser, Method};

const CLI_IN_BUNDLE: &str = "Contents/Resources/bin/orca";

pub struct OrcaFocuser {
    pub main: MainActivator,
}

fn cli() -> Option<PathBuf> {
    let mut bundles: Vec<PathBuf> = app_bundle_path(Terminal::Orca.bundle_id())
        .into_iter()
        .collect();
    bundles.push(PathBuf::from("/Applications/Orca.app"));
    if let Some(home) = std::env::var_os("HOME") {
        bundles.push(PathBuf::from(home).join("Applications/Orca.app"));
    }
    bundles
        .into_iter()
        .map(|b| b.join(CLI_IN_BUNDLE))
        .find(|p| p.is_file())
}

impl Focuser for OrcaFocuser {
    fn method(&self) -> Method {
        Method::Orca
    }

    fn focus(&self, t: &FocusTarget) -> Result<(), FocusError> {
        let Some(id) = term_ids(&t.hint).into_iter().find_map(|i| match i {
            TermIds::Orca { id } => Some(id),
            _ => None,
        }) else {
            return Err(FocusError::NotFound);
        };
        let cli = cli().ok_or_else(|| FocusError::Failed("orca CLI not found".into()))?;
        run(&cli, &["terminal", "switch", "--terminal", &id])?;
        self.main.activate(&AppRef {
            pid: None,
            bundle_id: Some(Terminal::Orca.bundle_id().into()),
        })
    }
}
