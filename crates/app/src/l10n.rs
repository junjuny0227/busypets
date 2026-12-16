//! 앱 문구(한국어·영어) (계획 4 Task 8). 앱이 보여 주는 문구는 모두 여기 둔다(스펙 8-10).
//! 언어는 시스템 언어로 고른다. 한국어가 아니면 영어다.

use pet_core::event::AgentId;

/// 앱 문구 언어.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    Ko,
    En,
}

impl Lang {
    /// 언어 태그(`ko`, `ko-KR`, `en-US` …)에서 고른다. `ko`로 시작하면 한국어, 그 밖은 영어.
    pub fn from_tag(tag: &str) -> Lang {
        let primary = tag.split(['-', '_']).next().unwrap_or("");
        if primary.eq_ignore_ascii_case("ko") {
            Lang::Ko
        } else {
            Lang::En
        }
    }

    /// 시스템 언어. macOS는 사용자가 고른 언어 순서에서 앱이 가진 언어(`en`, `ko`) 중 가장 앞의 것을,
    /// 다른 OS는 `LANG`을 본다.
    pub fn system() -> Lang {
        #[cfg(target_os = "macos")]
        {
            use objc2_foundation::{NSArray, NSBundle, ns_string};
            let available = NSArray::from_slice(&[ns_string!("en"), ns_string!("ko")]);
            // `forPreferences: nil`이면 사용자 언어 순서를 본다. 인자 없는 판은 번들 없는 실행 파일에서
            // 개발 언어(en)를 돌려줬다(ko-KR 사용자, 2026-12-16 확인).
            let preferred =
                NSBundle::preferredLocalizationsFromArray_forPreferences(&available, None);
            preferred
                .firstObject()
                .map(|tag| Lang::from_tag(&tag.to_string()))
                .unwrap_or(Lang::En)
        }
        #[cfg(not(target_os = "macos"))]
        {
            Lang::from_tag(&std::env::var("LANG").unwrap_or_default())
        }
    }
}

/// 문구 목록. `{name}`은 [`fill`]로 채우는 자리다(두 언어의 자리 이름이 같아야 한다).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Msg {
    ConfigError,
    WarnedAgo,
    WarnedJustNow,
    StateIdle,
    StateThinking,
    StateTyping,
    StateBuilding,
    StateJuggling,
    StateConducting,
    StateWaiting,
    StateDone,
    StateError,
    StateConflict,
    PetType,
    PetSlime,
    ConnectAgents,
    CapFull,
    CapPostEditWarning,
    CapNoWarning,
    CapStateOnly,
    NotConnected,
    NotInstalled,
    DisconnectAll,
    MoveToApplications,
    HidePets,
    HidePetsHotkey,
    Dnd30,
    DndLeft,
    NameTags,
    ConflictWarnings,
    LoginItem,
    LoginItemNeedsApproval,
    UpdateAvailable,
    Settings,
    Quit,
    NoteCodex,
    NoteAntigravity,
}

impl Msg {
    /// 모든 문구(테스트가 두 언어를 함께 확인한다).
    pub const ALL: [Msg; 37] = [
        Msg::ConfigError,
        Msg::WarnedAgo,
        Msg::WarnedJustNow,
        Msg::StateIdle,
        Msg::StateThinking,
        Msg::StateTyping,
        Msg::StateBuilding,
        Msg::StateJuggling,
        Msg::StateConducting,
        Msg::StateWaiting,
        Msg::StateDone,
        Msg::StateError,
        Msg::StateConflict,
        Msg::PetType,
        Msg::PetSlime,
        Msg::ConnectAgents,
        Msg::CapFull,
        Msg::CapPostEditWarning,
        Msg::CapNoWarning,
        Msg::CapStateOnly,
        Msg::NotConnected,
        Msg::NotInstalled,
        Msg::DisconnectAll,
        Msg::MoveToApplications,
        Msg::HidePets,
        Msg::HidePetsHotkey,
        Msg::Dnd30,
        Msg::DndLeft,
        Msg::NameTags,
        Msg::ConflictWarnings,
        Msg::LoginItem,
        Msg::LoginItemNeedsApproval,
        Msg::UpdateAvailable,
        Msg::Settings,
        Msg::Quit,
        Msg::NoteCodex,
        Msg::NoteAntigravity,
    ];
}

/// 문구 하나. 상태 이름 중 앞 여섯(Idle … Conducting)은 스펙 5.3대로 한국어에서도 영어로 쓴다.
pub fn tr(msg: Msg, lang: Lang) -> &'static str {
    let (ko, en) = match msg {
        Msg::ConfigError => (
            "설정 파일 오류 — 기본값 사용 중",
            "Config file error — using defaults",
        ),
        Msg::WarnedAgo => ("경고 보냄 · {min}분 전", "warning sent · {min} min ago"),
        Msg::WarnedJustNow => ("경고 보냄 · 방금", "warning sent · just now"),
        Msg::StateIdle => ("Idle", "Idle"),
        Msg::StateThinking => ("Thinking", "Thinking"),
        Msg::StateTyping => ("Typing", "Typing"),
        Msg::StateBuilding => ("Building", "Building"),
        Msg::StateJuggling => ("Juggling", "Juggling"),
        Msg::StateConducting => ("Conducting", "Conducting"),
        Msg::StateWaiting => ("승인 대기", "Waiting for approval"),
        Msg::StateDone => ("완료", "Done"),
        Msg::StateError => ("에러", "Error"),
        Msg::StateConflict => ("충돌", "Conflict"),
        Msg::PetType => ("펫 종류", "Pet type"),
        Msg::PetSlime => ("슬라임", "Slime"),
        Msg::ConnectAgents => ("에이전트 연결", "Connect agents"),
        Msg::CapFull => ("전체", "Full"),
        Msg::CapPostEditWarning => ("전체(경고는 수정 직후)", "Full (warnings after edits)"),
        Msg::CapNoWarning => ("경고 없음", "No warnings"),
        Msg::CapStateOnly => ("상태만", "Status only"),
        Msg::NotConnected => ("연결 안 됨", "Not connected"),
        Msg::NotInstalled => ("설치 안 됨", "Not installed"),
        Msg::DisconnectAll => ("모든 연결 해제", "Disconnect all"),
        Msg::MoveToApplications => (
            "응용 프로그램 폴더로 옮긴 뒤 다시 열어 주세요",
            "Move the app to the Applications folder, then open it again",
        ),
        Msg::HidePets => ("펫 숨기기", "Hide pets"),
        Msg::HidePetsHotkey => ("펫 숨기기 (⌥⌘P)", "Hide pets (⌥⌘P)"),
        Msg::Dnd30 => ("방해 금지 (30분)", "Do not disturb (30 min)"),
        Msg::DndLeft => (
            "방해 금지 · {min}분 남음",
            "Do not disturb · {min} min left",
        ),
        Msg::NameTags => ("이름표 표시", "Show name tags"),
        Msg::ConflictWarnings => (
            "에이전트에게 충돌 경고 보내기",
            "Send conflict warnings to agents",
        ),
        Msg::LoginItem => ("로그인 시 실행", "Open at login"),
        Msg::LoginItemNeedsApproval => (
            "로그인 시 실행 — 시스템 설정에서 허용 필요",
            "Open at login — allow it in System Settings",
        ),
        Msg::UpdateAvailable => ("새 버전 {version} 있음", "New version {version} available"),
        Msg::Settings => ("설정…", "Settings…"),
        Msg::Quit => ("종료", "Quit"),
        Msg::NoteCodex => (
            "Codex는 hook마다 신뢰를 받습니다. 다음에 Codex를 열면 \"Hooks need review\" 창이 \
뜹니다. \"1. Review hooks\"를 고르고, Source가 ~/.codex/hooks.json이고 명령에 busypets가 있는 \
hook 10개에서만 t를 누르세요(/hooks에서도 할 수 있습니다). \"Trust all\"은 다른 hook까지 \
신뢰하므로 피하세요. 신뢰하기 전에는 `codex exec`가 경고 없이 이 hook을 건너뜁니다. Codex는 명령마다 \
신뢰를 기록하므로 앱을 옮기거나 Codex를 다시 연결하면 다시 신뢰해야 합니다. 연결을 해제해도 \
~/.codex/config.toml의 신뢰 기록은 남지만 아무 효과가 없습니다.",
            "Codex asks you to trust each hook. The next time you open Codex, a \"Hooks need \
review\" prompt appears. Choose \"1. Review hooks\" and press t only on the 10 hooks whose Source \
is ~/.codex/hooks.json and whose command contains busypets (you can also do this in /hooks). \
Avoid \"Trust all\": it also trusts your other hooks. Until you trust them, `codex exec` skips these \
hooks without a warning. Codex records trust per command, so if you move the app or reconnect \
Codex you must trust them again. Disconnecting leaves Codex's trust records in \
~/.codex/config.toml; they have no effect.",
        ),
        Msg::NoteAntigravity => (
            "Antigravity는 agy 세션을 시작할 때 ~/.gemini/config/hooks.json을 읽습니다. 실행 중인 \
agy 세션은 다시 시작해야 busypets hook이 적용됩니다. Antigravity 앱과 IDE도 같은 파일을 읽습니다. \
워크스페이스의 .agents/hooks.json hook은 신뢰한 폴더에서만 돕니다.",
            "Antigravity reads ~/.gemini/config/hooks.json when an agy session starts, so \
restart running agy sessions to load the busypets hooks. The Antigravity app and IDE read the \
same file. Hooks in a workspace's .agents/hooks.json run only in folders you trust.",
        ),
    };
    match lang {
        Lang::Ko => ko,
        Lang::En => en,
    }
}

/// 문구의 `{name}` 자리를 채운다.
pub fn fill(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// 연결 뒤 사용자에게 보여 줄 안내(계획 2 연결부 `post_install_note`의 한국어·영어판).
pub fn agent_note(agent: AgentId, lang: Lang) -> Option<&'static str> {
    match agent {
        AgentId::Codex => Some(tr(Msg::NoteCodex, lang)),
        AgentId::Antigravity => Some(tr(Msg::NoteAntigravity, lang)),
        AgentId::Claude | AgentId::Copilot => None,
    }
}

/// 펫 종류 이름. 모르는 펫은 설정 값 그대로.
pub fn pet_label(pet: &str, lang: Lang) -> String {
    match pet {
        "slime" => tr(Msg::PetSlime, lang).to_string(),
        other => other.to_string(),
    }
}
