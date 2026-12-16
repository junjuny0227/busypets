//! 터미널 식별값 해석과 검사 (계획 4 Task 7a).
//!
//! hook 환경 변수에서 온 값은 모두 여기서 형식을 검사한다. 통과하지 못한 값은 없는 것으로 본다.
//! 터미널은 프로세스 사슬의 GUI 앱, 없으면 `__CFBundleIdentifier`, 그것도 없으면 `TERM_PROGRAM`으로 정하고
//! 그 터미널의 키만 믿는다. 다른 터미널에서 띄운 셸에는 그 터미널의 키가 그대로 샌다(Step 0: Orca에서 띄운
//! Terminal.app 셸의 `ORCA_*`).

use pet_core::session::WindowHint;

/// 셸을 띄운 터미널 앱의 번들 ID(Step 0: 매번 그 터미널의 값이었다).
pub const ENV_BUNDLE: &str = "__CFBundleIdentifier";
pub const ENV_TERM_PROGRAM: &str = "TERM_PROGRAM";
pub const ENV_ITERM_SESSION: &str = "ITERM_SESSION_ID";
/// Terminal.app 탭 값. AppleScript로 읽을 속성이 없어 찾는 데는 쓰지 않는다(tty로 찾는다).
pub const ENV_TERM_SESSION: &str = "TERM_SESSION_ID";
pub const ENV_CMUX_WORKSPACE: &str = "CMUX_WORKSPACE_ID";
pub const ENV_CMUX_SURFACE: &str = "CMUX_SURFACE_ID";
pub const ENV_ORCA_TERMINAL: &str = "ORCA_TERMINAL_HANDLE";

/// 식별값 최대 길이. 실측 값은 `w0t0p0:<UUID>`(43자), `term_<uuid>`(41자)다.
const MAX_ID_LEN: usize = 128;

/// 아는 터미널·편집기.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    Cmux,
    Iterm,
    TerminalApp,
    Orca,
    VsCode,
    Cursor,
}

impl Terminal {
    pub const ALL: [Terminal; 6] = [
        Terminal::Cmux,
        Terminal::Iterm,
        Terminal::TerminalApp,
        Terminal::Orca,
        Terminal::VsCode,
        Terminal::Cursor,
    ];

    pub fn bundle_id(self) -> &'static str {
        match self {
            Terminal::Cmux => "com.cmuxterm.app",
            Terminal::Iterm => "com.googlecode.iterm2",
            Terminal::TerminalApp => "com.apple.Terminal",
            Terminal::Orca => "com.stablyai.orca",
            Terminal::VsCode => "com.microsoft.VSCode",
            Terminal::Cursor => "com.todesktop.230313mzl4w4u92",
        }
    }

    pub fn from_bundle_id(id: &str) -> Option<Terminal> {
        Terminal::ALL.into_iter().find(|t| t.bundle_id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorKind {
    VsCode,
    Cursor,
}

/// 창을 찾는 데 쓸 식별값. 검사를 통과한 값만 담는다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TermIds {
    /// `CMUX_WORKSPACE_ID`(AppleScript `id of tab`)와 `CMUX_SURFACE_ID`(`id of terminal`).
    Cmux {
        workspace: String,
        surface: String,
    },
    /// `ITERM_SESSION_ID`의 `:` 뒤 UUID(`unique id of session`). 없으면 tty로 찾는다.
    Iterm {
        uuid: Option<String>,
    },
    /// tty로 찾는다(`TERM_SESSION_ID`를 읽는 AppleScript 속성은 없다).
    TerminalApp,
    /// `ORCA_TERMINAL_HANDLE`(`orca terminal switch --terminal`이 받는 값).
    Orca {
        id: String,
    },
    Editor {
        kind: EditorKind,
    },
}

/// 영숫자, `-`, `_`, `:`만 있는 1–128자. AppleScript·명령 인자에 넣는 hook 값은 이것을 통과해야 한다.
pub fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_ID_LEN
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
}

/// 번들 ID 형식(영숫자, `.`, `-`).
pub fn valid_bundle_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_ID_LEN
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
}

/// `ps`의 tty 이름(`ttys003`) 형식.
pub fn valid_tty(s: &str) -> bool {
    s.len() > 3
        && s.len() <= 16
        && s.starts_with("tty")
        && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// `ITERM_SESSION_ID`(`w0t1p0:<UUID>`)의 `:` 뒤 UUID. `:`가 없거나, 뒤가 비었거나, 형식이 다르면 None.
pub fn iterm_uuid(v: &str) -> Option<&str> {
    let (_, uuid) = v.split_once(':')?;
    (valid_id(uuid) && !uuid.contains(':')).then_some(uuid)
}

/// `ttys003` → `/dev/ttys003`(AppleScript `tty` 형식). 형식이 다르면 None.
pub fn dev_tty(tty: &str) -> Option<String> {
    valid_tty(tty).then(|| format!("/dev/{tty}"))
}

/// 환경 변수로 본 터미널의 번들 ID: `__CFBundleIdentifier`, 없으면 `TERM_PROGRAM`으로 정한다.
/// `TERM_PROGRAM=vscode`는 VS Code와 Cursor가 같아 여기서는 정하지 않는다.
pub fn env_bundle_id(hint: &WindowHint) -> Option<String> {
    if let Some(b) = hint.env.get(ENV_BUNDLE).filter(|b| valid_bundle_id(b)) {
        return Some(b.clone());
    }
    let t = match hint.env.get(ENV_TERM_PROGRAM).map(String::as_str)? {
        "iTerm.app" => Terminal::Iterm,
        "Apple_Terminal" => Terminal::TerminalApp,
        "Orca" => Terminal::Orca,
        // cmux의 TERM_PROGRAM은 ghostty다(Step 0). cmux 키가 있을 때만 cmux로 본다.
        "ghostty" if hint.env.contains_key(ENV_CMUX_SURFACE) => Terminal::Cmux,
        _ => return None,
    };
    Some(t.bundle_id().to_string())
}

/// (터미널, 환경 변수 식별값을 믿을지). 프로세스 사슬의 GUI 앱이 있으면 그것이 터미널이고, 환경 변수가
/// 다른 터미널을 가리키면 환경 변수 식별값은 믿지 않는다.
pub fn resolve(hint: &WindowHint) -> (Option<Terminal>, bool) {
    let env = env_bundle_id(hint);
    let gui = hint.gui_app.as_ref().map(|g| g.bundle_id.as_str());
    match (gui, env.as_deref()) {
        (Some(g), Some(e)) => (Terminal::from_bundle_id(g), g == e),
        (Some(g), None) => (Terminal::from_bundle_id(g), false),
        (None, Some(e)) => (Terminal::from_bundle_id(e), true),
        (None, None) => (None, false),
    }
}

/// 창을 찾는 데 쓸 식별값(맞는 것 모두). 터미널을 모르면 비어 있다.
pub fn term_ids(hint: &WindowHint) -> Vec<TermIds> {
    let (term, env_ok) = resolve(hint);
    let get = |k: &str| hint.env.get(k).filter(|v| env_ok && valid_id(v)).cloned();
    let ids = match term {
        Some(Terminal::Cmux) => match (get(ENV_CMUX_WORKSPACE), get(ENV_CMUX_SURFACE)) {
            (Some(workspace), Some(surface)) => Some(TermIds::Cmux { workspace, surface }),
            _ => None,
        },
        Some(Terminal::Iterm) => Some(TermIds::Iterm {
            uuid: get(ENV_ITERM_SESSION)
                .as_deref()
                .and_then(iterm_uuid)
                .map(str::to_string),
        }),
        Some(Terminal::TerminalApp) => Some(TermIds::TerminalApp),
        Some(Terminal::Orca) => get(ENV_ORCA_TERMINAL).map(|id| TermIds::Orca { id }),
        Some(Terminal::VsCode) => Some(TermIds::Editor {
            kind: EditorKind::VsCode,
        }),
        Some(Terminal::Cursor) => Some(TermIds::Editor {
            kind: EditorKind::Cursor,
        }),
        None => None,
    };
    ids.into_iter().collect()
}
