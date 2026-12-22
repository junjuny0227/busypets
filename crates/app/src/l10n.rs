//! 앱 문구(한국어·영어) (계획 4 Task 8). 앱이 보여 주는 문구는 모두 여기 둔다(스펙 8-10).
//! 언어는 시스템 언어로 고른다. 한국어가 아니면 영어다.

use pet_core::event::AgentId;
use pet_core::session::PetState;
use pet_engine::SizeStep;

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
    /// 완료 세부: 사용자가 아직 확인하지 않았다.
    DoneUnacked,
    StateError,
    StateConflict,
    StateConflictLevel,
    PetType,
    PetSlime,
    PetAxolotl,
    PetRedPanda,
    PetPenguin,
    PetDragon,
    PetSize,
    TextSize,
    SizeSmall,
    SizeMedium,
    SizeLarge,
    CapFull,
    CapPostEditWarning,
    CapNoWarning,
    CapStateOnly,
    NotConnected,
    NotInstalled,
    DisconnectAll,
    MoveToApplications,
    JumpWaiting,
    JumpWaitingHotkey,
    HidePets,
    HidePetsHotkey,
    Dnd30,
    DndLeft,
    NameTags,
    TagBranch,
    ConflictWarnings,
    Sounds,
    LoginItem,
    UpdateAvailable,
    UpdateInstall,
    UpdateInstallFailed,
    CheckUpdate,
    CheckingUpdate,
    UpToDate,
    UpToDateBody,
    UpdateCheckFailed,
    UpdateReady,
    UpdateReadyBody,
    InstallNowButton,
    Settings,
    Quit,
    NoteCodex,
    NoteAntigravity,
    FirstRunTitle,
    FirstRunBody,
    FirstRunNoAgents,
    MenubarOverflowHint,
    ConnectButton,
    LaterButton,
    OkButton,
    MoveTitle,
    MoveBody,
    ConnectedNoteTitle,
    ReinstalledNoteTitle,
    ConnectFailedTitle,
    DisconnectFailedTitle,
    UpdateStepsTitle,
    UpdateStepsBody,
    ContinueButton,
    AlreadyRunning,
    SettingsTitle,
    TabGeneral,
    TabAgents,
    TabAdvanced,
    UpdateCheck,
    LoginApprovalNote,
    AgentConnected,
    DisconnectButton,
    AgentsHint,
    BuildPatterns,
    BuildPatternsHint,
    IgnoreList,
    IgnoreListHint,
    UsingDefaults,
    ResetToDefaults,
    OpenConfigFile,
    ListLineError,
}

impl Msg {
    /// 모든 문구(테스트가 두 언어를 함께 확인한다).
    pub const ALL: [Msg; 94] = [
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
        Msg::DoneUnacked,
        Msg::StateError,
        Msg::StateConflict,
        Msg::StateConflictLevel,
        Msg::PetType,
        Msg::PetSlime,
        Msg::PetAxolotl,
        Msg::PetRedPanda,
        Msg::PetPenguin,
        Msg::PetDragon,
        Msg::PetSize,
        Msg::TextSize,
        Msg::SizeSmall,
        Msg::SizeMedium,
        Msg::SizeLarge,
        Msg::CapFull,
        Msg::CapPostEditWarning,
        Msg::CapNoWarning,
        Msg::CapStateOnly,
        Msg::NotConnected,
        Msg::NotInstalled,
        Msg::DisconnectAll,
        Msg::MoveToApplications,
        Msg::JumpWaiting,
        Msg::JumpWaitingHotkey,
        Msg::HidePets,
        Msg::HidePetsHotkey,
        Msg::Dnd30,
        Msg::DndLeft,
        Msg::NameTags,
        Msg::TagBranch,
        Msg::ConflictWarnings,
        Msg::Sounds,
        Msg::LoginItem,
        Msg::UpdateAvailable,
        Msg::UpdateInstall,
        Msg::UpdateInstallFailed,
        Msg::CheckUpdate,
        Msg::CheckingUpdate,
        Msg::UpToDate,
        Msg::UpToDateBody,
        Msg::UpdateCheckFailed,
        Msg::UpdateReady,
        Msg::UpdateReadyBody,
        Msg::InstallNowButton,
        Msg::Settings,
        Msg::Quit,
        Msg::NoteCodex,
        Msg::NoteAntigravity,
        Msg::FirstRunTitle,
        Msg::FirstRunBody,
        Msg::FirstRunNoAgents,
        Msg::MenubarOverflowHint,
        Msg::ConnectButton,
        Msg::LaterButton,
        Msg::OkButton,
        Msg::MoveTitle,
        Msg::MoveBody,
        Msg::ConnectedNoteTitle,
        Msg::ReinstalledNoteTitle,
        Msg::ConnectFailedTitle,
        Msg::DisconnectFailedTitle,
        Msg::UpdateStepsTitle,
        Msg::UpdateStepsBody,
        Msg::ContinueButton,
        Msg::AlreadyRunning,
        Msg::SettingsTitle,
        Msg::TabGeneral,
        Msg::TabAgents,
        Msg::TabAdvanced,
        Msg::UpdateCheck,
        Msg::LoginApprovalNote,
        Msg::AgentConnected,
        Msg::DisconnectButton,
        Msg::AgentsHint,
        Msg::BuildPatterns,
        Msg::BuildPatternsHint,
        Msg::IgnoreList,
        Msg::IgnoreListHint,
        Msg::UsingDefaults,
        Msg::ResetToDefaults,
        Msg::OpenConfigFile,
        Msg::ListLineError,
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
        Msg::DoneUnacked => ("확인 전", "not seen yet"),
        Msg::StateError => ("에러", "Error"),
        Msg::StateConflict => ("충돌", "Conflict"),
        Msg::StateConflictLevel => ("충돌 ({level}단계)", "Conflict (level {level})"),
        Msg::PetType => ("펫 종류", "Pet type"),
        Msg::PetSlime => ("슬라임", "Slime"),
        Msg::PetAxolotl => ("우파루파", "Axolotl"),
        Msg::PetRedPanda => ("레서판다", "Red Panda"),
        Msg::PetPenguin => ("목도리 펭귄", "Penguin"),
        Msg::PetDragon => ("꼬마 용", "Dragon"),
        Msg::PetSize => ("펫 크기", "Pet size"),
        Msg::TextSize => ("글자 크기", "Text size"),
        Msg::SizeSmall => ("작게", "Small"),
        Msg::SizeMedium => ("보통", "Medium"),
        Msg::SizeLarge => ("크게", "Large"),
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
        Msg::JumpWaiting => ("기다리는 에이전트로 가기", "Go to waiting agent"),
        Msg::JumpWaitingHotkey => (
            "기다리는 에이전트로 가기 (⇧⌥⌘P)",
            "Go to waiting agent (⇧⌥⌘P)",
        ),
        Msg::HidePets => ("펫 숨기기", "Hide pets"),
        Msg::HidePetsHotkey => ("펫 숨기기 (⌥⌘P)", "Hide pets (⌥⌘P)"),
        Msg::Dnd30 => ("방해 금지 (30분)", "Do not disturb (30 min)"),
        Msg::DndLeft => (
            "방해 금지 · {min}분 남음",
            "Do not disturb · {min} min left",
        ),
        Msg::NameTags => ("이름표 표시", "Show name tags"),
        Msg::TagBranch => ("이름표에 브랜치 표시", "Show branch in name tags"),
        Msg::ConflictWarnings => (
            "에이전트에게 충돌 경고 보내기",
            "Send conflict warnings to agents",
        ),
        Msg::Sounds => (
            "승인 대기와 완료를 소리로 알리기",
            "Play a sound when an agent waits or finishes",
        ),
        Msg::LoginItem => ("로그인 시 실행", "Open at login"),
        Msg::UpdateAvailable => ("새 버전 {version} 있음", "New version {version} available"),
        Msg::UpdateInstall => (
            "새 버전 {version} 설치 후 다시 시작",
            "Install version {version} and restart",
        ),
        Msg::UpdateInstallFailed => (
            "새 버전을 설치하지 못했습니다",
            "Couldn't install the new version",
        ),
        Msg::CheckUpdate => ("업데이트 확인", "Check for updates"),
        Msg::CheckingUpdate => ("업데이트 확인 중…", "Checking for updates…"),
        Msg::UpToDate => ("최신 버전입니다", "You're up to date"),
        Msg::UpToDateBody => (
            "지금 쓰는 버전은 {version}입니다.",
            "You have version {version}.",
        ),
        Msg::UpdateCheckFailed => (
            "업데이트를 확인하지 못했습니다",
            "Couldn't check for updates",
        ),
        Msg::UpdateReady => (
            "새 버전 {version} 설치 준비 완료",
            "Version {version} is ready",
        ),
        Msg::UpdateReadyBody => (
            "설치하면 앱이 다시 시작됩니다. 나중에 메뉴에서 설치할 수도 있습니다.",
            "Installing restarts the app. You can also install it later from the menu.",
        ),
        Msg::InstallNowButton => ("설치 후 다시 시작", "Install and restart"),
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
        Msg::FirstRunTitle => (
            "에이전트를 busypets에 연결할까요?",
            "Connect your agents to busypets?",
        ),
        Msg::FirstRunBody => (
            "체크한 에이전트의 설정 파일에 busypets hook을 더합니다. 원본은 같은 폴더에 \
.busypets.bak으로 백업합니다. 나중에 메뉴바 아이콘의 메뉴 › 설정… › 에이전트에서 연결하거나 모두 해제할 \
수 있습니다.",
            "busypets adds its hooks to the config files of the agents you check. The originals \
are backed up next to them as .busypets.bak. You can connect or disconnect them later in Settings… \
› Agents from the menu bar icon's menu.",
        ),
        Msg::FirstRunNoAgents => (
            "감지된 에이전트가 없습니다. 에이전트를 설치한 뒤 메뉴바 아이콘의 메뉴 › 설정… › 에이전트에서 연결할 수 \
있습니다.",
            "No agents were found. After you install one, connect it in Settings… › Agents from the \
menu bar icon's menu.",
        ),
        Msg::MenubarOverflowHint => (
            "메뉴바 아이콘이 보이지 않으면 메뉴바 오른쪽의 ≪를 눌러 숨겨진 항목을 펼치세요.",
            "If you can't see the menu bar icon, click ≪ on the right side of the menu bar to show \
hidden items.",
        ),
        Msg::ConnectButton => ("연결", "Connect"),
        Msg::LaterButton => ("나중에 설정에서", "Later in Settings"),
        Msg::OkButton => ("확인", "OK"),
        Msg::MoveTitle => (
            "응용 프로그램 폴더로 옮겨 주세요",
            "Move busypets to the Applications folder",
        ),
        Msg::MoveBody => (
            "busypets는 응용 프로그램 폴더 밖(디스크 이미지, 다운로드 폴더 등)에서 열려 에이전트를 \
연결하지 않았습니다. Finder에서 앱을 응용 프로그램 폴더로 끌어 옮긴 뒤 다시 열어 주세요. 그동안 펫과 \
메뉴는 그대로 쓸 수 있습니다.",
            "busypets was opened outside the Applications folder (from a disk image, the Downloads \
folder, or similar), so it did not connect any agents. In Finder, drag the app into the \
Applications folder, then open it again. Pets and the menu keep working in the meantime.",
        ),
        Msg::ConnectedNoteTitle => (
            "{agent} 연결됨 — 할 일이 있습니다",
            "{agent} connected — one more step",
        ),
        Msg::ReinstalledNoteTitle => (
            "앱 위치가 바뀌어 {agent} 연결을 고쳤습니다",
            "The app moved, so busypets updated the {agent} connection",
        ),
        Msg::ConnectFailedTitle => (
            "{agent}을(를) 연결하지 못했습니다",
            "Couldn't connect {agent}",
        ),
        Msg::DisconnectFailedTitle => (
            "{agent} 연결을 해제하지 못했습니다",
            "Couldn't disconnect {agent}",
        ),
        Msg::UpdateStepsTitle => ("새 버전으로 바꾸는 방법", "How to install the new version"),
        Msg::UpdateStepsBody => (
            "1. busypets를 종료합니다.\n2. 내려받은 새 버전을 Finder로 응용 프로그램 폴더에 끌어 옮깁니다.\n\
3. 에이전트를 쓰기 전에 앱을 한 번 엽니다. 열리지 않으면 시스템 설정 › 개인정보 보호 및 보안에서 \
\"그래도 열기\"를 누릅니다.",
            "1. Quit busypets.\n2. In Finder, drag the downloaded new version into the Applications \
folder.\n3. Open the app once before you use your agents. If it's blocked, click \"Open Anyway\" \
in System Settings › Privacy & Security.",
        ),
        Msg::ContinueButton => ("다운로드 페이지 열기", "Open download page"),
        Msg::AlreadyRunning => ("{app}가 이미 실행 중입니다", "{app} is already running"),
        Msg::SettingsTitle => ("설정", "Settings"),
        Msg::TabGeneral => ("일반", "General"),
        Msg::TabAgents => ("에이전트", "Agents"),
        Msg::TabAdvanced => ("고급", "Advanced"),
        Msg::UpdateCheck => ("업데이트 자동 확인", "Check for updates automatically"),
        Msg::LoginApprovalNote => (
            "시스템 설정 › 일반 › 로그인 항목에서 허용해 주세요",
            "Allow it in System Settings › General › Login Items",
        ),
        Msg::AgentConnected => ("연결됨", "Connected"),
        Msg::DisconnectButton => ("연결 해제", "Disconnect"),
        Msg::AgentsHint => (
            "연결하면 에이전트 설정 파일에 busypets hook을 더하고 원본을 .busypets.bak으로 백업합니다.",
            "Connecting adds busypets hooks to the agent's config file and backs up the original as \
.busypets.bak.",
        ),
        Msg::BuildPatterns => ("Building 패턴", "Building patterns"),
        Msg::BuildPatternsHint => (
            "한 줄에 정규식 하나. 비우면 기본값.",
            "One regex per line. Leave empty for the defaults.",
        ),
        Msg::IgnoreList => ("충돌 무시 목록", "Conflict ignore list"),
        Msg::IgnoreListHint => (
            "한 줄에 glob 하나(예: *.lock, dist/**). 비우면 기본값.",
            "One glob per line (e.g. *.lock, dist/**). Leave empty for the defaults.",
        ),
        Msg::UsingDefaults => ("기본값", "Defaults"),
        Msg::ResetToDefaults => ("기본값으로", "Restore defaults"),
        Msg::OpenConfigFile => ("설정 파일 열기…", "Open config file…"),
        Msg::ListLineError => (
            "{line}번째 줄 `{text}`: {error}",
            "Line {line} `{text}`: {error}",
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

/// 크기 단계 이름(설정 창의 펫 크기·글자 크기).
pub fn size_label(step: SizeStep, lang: Lang) -> &'static str {
    tr(
        match step {
            SizeStep::Small => Msg::SizeSmall,
            SizeStep::Medium => Msg::SizeMedium,
            SizeStep::Large => Msg::SizeLarge,
        },
        lang,
    )
}

/// 상태 이름 문구(메뉴 세션 행).
pub fn state_msg(state: PetState) -> Msg {
    match state {
        PetState::Idle => Msg::StateIdle,
        PetState::Thinking => Msg::StateThinking,
        PetState::Typing => Msg::StateTyping,
        PetState::Building => Msg::StateBuilding,
        PetState::Juggling => Msg::StateJuggling,
        PetState::Conducting { .. } => Msg::StateConducting,
        PetState::Waiting => Msg::StateWaiting,
        PetState::Done => Msg::StateDone,
        PetState::Error => Msg::StateError,
        PetState::Conflict { .. } => Msg::StateConflict,
    }
}
