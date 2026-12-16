//! VS Code·Cursor (계획 4 Task 7a).
//!
//! 편집기 CLI로 `worktree_root`(없으면 `cwd`)를 열어 그 폴더의 창을 앞으로 가져온다. 창 단위다(터미널 패널은
//! 고르지 못한다). `-r`(`--reuse-window`)은 그 폴더가 열려 있지 않으면 앞 창의 폴더를 바꾸므로 쓰지 않는다.
//! CLI는 편집기 앱 번들 안(`Contents/Resources/app/bin/<code|cursor>`)에서 절대 경로로 찾는다.
//! 이미 열린 폴더를 열 때 새 창 없이 그 창이 앞으로 오는지는 Step 4에서 본다(Step 0에서 재지 못함).

use std::path::PathBuf;

use super::activate::{MainActivator, app_bundle_path, running_bundle_path};
use super::run;
use crate::focus::ids::{EditorKind, TermIds, Terminal, term_ids};
use crate::focus::{FocusError, FocusTarget, Focuser, Method, activation_target};

pub struct EditorFocuser {
    pub main: MainActivator,
}

fn cli(kind: EditorKind, t: &FocusTarget) -> Option<PathBuf> {
    let (terminal, name) = match kind {
        EditorKind::VsCode => (Terminal::VsCode, "code"),
        EditorKind::Cursor => (Terminal::Cursor, "cursor"),
    };
    let running = t
        .hint
        .gui_app
        .as_ref()
        .filter(|g| g.bundle_id == terminal.bundle_id())
        .and_then(|g| running_bundle_path(g.pid));
    running
        .into_iter()
        .chain(app_bundle_path(terminal.bundle_id()))
        .map(|b| b.join("Contents/Resources/app/bin").join(name))
        .find(|p| p.is_file())
}

impl Focuser for EditorFocuser {
    fn method(&self) -> Method {
        Method::Editor
    }

    fn focus(&self, t: &FocusTarget) -> Result<(), FocusError> {
        let Some(kind) = term_ids(&t.hint).into_iter().find_map(|i| match i {
            TermIds::Editor { kind } => Some(kind),
            _ => None,
        }) else {
            return Err(FocusError::NotFound);
        };
        let dir = t.worktree_root.as_ref().unwrap_or(&t.cwd);
        if !dir.is_absolute() || !dir.is_dir() {
            return Err(FocusError::NotFound);
        }
        let dir = dir
            .to_str()
            .ok_or_else(|| FocusError::Failed("non-UTF-8 path".into()))?;
        let cli = cli(kind, t).ok_or_else(|| FocusError::Failed("editor CLI not found".into()))?;
        // 절대 경로(`/`로 시작)라 옵션으로 읽히지 않는다.
        run(&cli, &[dir])?;
        if let Some(app) = activation_target(t) {
            let _ = self.main.activate(&app);
        }
        Ok(())
    }
}
