//! 설정 창 모델 (2026-12-16 사용자 결정: "설정…"은 `config.toml`을 편집기로 여는 대신 설정 창을 연다).
//!
//! OS와 무관한 순수 함수 둘로 나눈다. [`settings_view`]는 설정·연결 상태에서 창에 보일 값을 만들고,
//! [`apply`]는 창이 보낸 [`SettingsAction`]을 설정에 적용해 새 설정(저장하고 반영할 값)이나 검사 오류를
//! 돌려준다. 실제 창은 `platform::macos::settings_window`가 그리고, 동작은 앱 이벤트 루프 한 곳에서
//! 처리한다(메뉴 동작과 같은 길).

use pet_agents::Capability;
use pet_core::classify::{BuildPatterns, DEFAULT_BUILD_PATTERNS};
use pet_core::conflict::DEFAULT_IGNORE;
use pet_core::event::AgentId;
use pet_engine::{AppConfig, SizeStep};

use crate::l10n::{Lang, Msg, fill, pet_label, tr};
use crate::ui::menu_model::{AgentRow, LoginState, PET_TYPES};

/// 여러 줄 목록 칸(고급 탭).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListField {
    /// `build_patterns`: 한 줄에 정규식 하나(스펙 6.3 Building).
    BuildPatterns,
    /// `ignore`: 한 줄에 glob 하나(엔진 `IgnoreRules`).
    Ignore,
}

/// 설정 창이 보내는 동작.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsAction {
    PetType(String),
    PetSize(SizeStep),
    TextSize(SizeStep),
    NameTags(bool),
    ConflictWarnings(bool),
    UpdateCheck(bool),
    /// 로그인 시 실행(`SMAppService`, 설정 파일 밖).
    LoginItem(bool),
    /// 연결 안 된 에이전트는 연결, 연결된 에이전트는 연결 해제(조립 쪽이 `installed`로 정한다).
    ToggleAgent(AgentId),
    DisconnectAll,
    /// 목록 칸의 글 전체(편집을 마쳤을 때).
    SetList(ListField, String),
    /// "기본값으로".
    ResetList(ListField),
    /// "설정 파일 열기…"(기본 텍스트 편집기).
    OpenConfigFile,
    /// 창이 열렸거나 탭을 바꿨다: 연결 상태와 로그인 항목을 다시 읽는다.
    Refresh,
}

/// 목록 한 줄의 오류.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineError {
    /// 1부터 센 줄 번호(빈 줄 포함).
    pub line: usize,
    pub text: String,
    pub message: String,
}

/// [`apply`]의 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Applied {
    /// 바뀐 설정. 저장하고 엔진·화면에 반영한다.
    Config(AppConfig),
    /// 설정이 그대로다(저장하지 않는다).
    Unchanged,
    /// 목록에 틀린 줄이 있다. 저장하지 않고 앞 값을 둔다.
    Invalid(ListField, Vec<LineError>),
    /// 설정 파일 밖의 동작(에이전트 연결, 로그인 항목, 파일 열기, 다시 읽기). 조립 쪽이 한다.
    External,
}

/// 설정 파일에 없는 화면 상태.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsUi {
    /// 실행 위치가 응용 프로그램 폴더이고 translocation이 아님(Task 9).
    pub can_connect: bool,
    pub login: LoginState,
}

/// 에이전트 탭의 한 줄.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentLine {
    pub id: AgentId,
    /// 연결부 `display_name`.
    pub name: String,
    /// `연결됨 · 전체`, `연결 안 됨 · 전체`, `설치 안 됨 · 상태만`.
    pub status: String,
    /// `연결` 또는 `연결 해제`.
    pub button: String,
    pub enabled: bool,
}

/// 설정 창에 보일 값.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsView {
    pub pet: String,
    /// (값, 이름)
    pub pet_options: Vec<(String, String)>,
    pub pet_size: SizeStep,
    pub text_size: SizeStep,
    pub name_tags: bool,
    pub conflict_warnings: bool,
    pub update_check: bool,
    pub login_on: bool,
    /// 응용 프로그램 폴더 밖에서는 로그인 항목을 등록하지 않는다(누를 수 없다).
    pub login_enabled: bool,
    /// 승인이 필요할 때의 안내.
    pub login_note: Option<String>,
    /// 응용 프로그램 폴더 밖이면 옮기기 안내(연결 단추는 모두 비활성).
    pub move_hint: Option<String>,
    pub agents: Vec<AgentLine>,
    pub disconnect_all_enabled: bool,
    /// 지금 쓰는 Building 패턴(설정에 없으면 기본값), 한 줄에 하나.
    pub build_text: String,
    pub build_default: bool,
    /// 지금 쓰는 충돌 무시 목록(설정에 없으면 기본값), 한 줄에 하나.
    pub ignore_text: String,
    pub ignore_default: bool,
}

/// 설정 창 값을 만든다. 순수 함수다.
pub fn settings_view(
    cfg: &AppConfig,
    ui: &SettingsUi,
    agents: &[AgentRow],
    lang: Lang,
) -> SettingsView {
    let (build_text, build_default) = list_text(cfg, ListField::BuildPatterns);
    let (ignore_text, ignore_default) = list_text(cfg, ListField::Ignore);
    SettingsView {
        pet: cfg.pet.clone(),
        pet_options: PET_TYPES
            .iter()
            .map(|p| (p.to_string(), pet_label(p, lang)))
            .collect(),
        pet_size: cfg.pet_size,
        text_size: cfg.text_size,
        name_tags: cfg.name_tags,
        conflict_warnings: cfg.conflict_warnings,
        update_check: cfg.update_check,
        login_on: ui.login == LoginState::On,
        login_enabled: ui.can_connect,
        login_note: (ui.login == LoginState::NeedsApproval)
            .then(|| tr(Msg::LoginApprovalNote, lang).to_string()),
        move_hint: (!ui.can_connect).then(|| tr(Msg::MoveToApplications, lang).to_string()),
        agents: agents.iter().map(|a| agent_line(a, ui, lang)).collect(),
        disconnect_all_enabled: ui.can_connect && agents.iter().any(|a| a.installed),
        build_text,
        build_default,
        ignore_text,
        ignore_default,
    }
}

fn agent_line(a: &AgentRow, ui: &SettingsUi, lang: Lang) -> AgentLine {
    let state = if a.installed {
        Msg::AgentConnected
    } else if a.detected {
        Msg::NotConnected
    } else {
        Msg::NotInstalled
    };
    AgentLine {
        id: a.id,
        name: a.name.to_string(),
        status: format!(
            "{} · {}",
            tr(state, lang),
            capability_label(a.capability, lang)
        ),
        button: tr(
            if a.installed {
                Msg::DisconnectButton
            } else {
                Msg::ConnectButton
            },
            lang,
        )
        .to_string(),
        enabled: ui.can_connect && (a.installed || a.detected),
    }
}

/// 기능 수준 문구(스펙 6.8 수준 표).
pub fn capability_label(c: Capability, lang: Lang) -> &'static str {
    tr(
        match c {
            Capability::Full => Msg::CapFull,
            Capability::PostEditWarning => Msg::CapPostEditWarning,
            Capability::NoWarning => Msg::CapNoWarning,
            Capability::StateOnly => Msg::CapStateOnly,
        },
        lang,
    )
}

fn defaults(field: ListField) -> &'static [&'static str] {
    match field {
        ListField::BuildPatterns => &DEFAULT_BUILD_PATTERNS,
        ListField::Ignore => &DEFAULT_IGNORE,
    }
}

fn list_value(cfg: &AppConfig, field: ListField) -> &Option<Vec<String>> {
    match field {
        ListField::BuildPatterns => &cfg.build_patterns,
        ListField::Ignore => &cfg.ignore,
    }
}

fn list_value_mut(cfg: &mut AppConfig, field: ListField) -> &mut Option<Vec<String>> {
    match field {
        ListField::BuildPatterns => &mut cfg.build_patterns,
        ListField::Ignore => &mut cfg.ignore,
    }
}

/// 목록 칸에 보일 글(지금 쓰는 값, 한 줄에 하나)과 기본값을 쓰는지.
pub fn list_text(cfg: &AppConfig, field: ListField) -> (String, bool) {
    match list_value(cfg, field) {
        Some(items) => (items.join("\n"), false),
        None => (defaults(field).join("\n"), true),
    }
}

/// 목록 칸의 글을 설정 값으로 바꾼다. 줄 앞뒤 공백과 빈 줄은 뺀다. 비었거나 기본값과 같으면 None
/// (기본값을 따른다). Building 패턴은 줄마다 엔진과 같은 방식으로 정규식을 검사한다.
pub fn parse_list(field: ListField, text: &str) -> Result<Option<Vec<String>>, Vec<LineError>> {
    let mut items = Vec::new();
    let mut errors = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if field == ListField::BuildPatterns
            && let Err(e) = BuildPatterns::from_strings(&[line.to_string()])
        {
            errors.push(LineError {
                line: i + 1,
                text: line.to_string(),
                message: regex_message(&e.to_string()),
            });
        }
        items.push(line.to_string());
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let same_as_default = items
        .iter()
        .map(String::as_str)
        .eq(defaults(field).iter().copied());
    Ok((!items.is_empty() && !same_as_default).then_some(items))
}

/// regex 오류 글에서 마지막 `error: …` 줄만 남긴다(앞 줄은 감싼 패턴과 `^` 표시다).
fn regex_message(full: &str) -> String {
    full.lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("error: "))
        .unwrap_or_else(|| full.lines().last().unwrap_or(full).trim())
        .to_string()
}

/// 목록 오류를 창에 보일 글로(한 줄에 하나).
pub fn list_error_text(errors: &[LineError], lang: Lang) -> String {
    errors
        .iter()
        .map(|e| {
            fill(
                tr(Msg::ListLineError, lang),
                &[
                    ("line", &e.line.to_string()),
                    ("text", &e.text),
                    ("error", &e.message),
                ],
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 동작을 설정에 적용한다. 순수 함수다.
pub fn apply(cfg: &AppConfig, action: &SettingsAction) -> Applied {
    let mut new = cfg.clone();
    match action {
        SettingsAction::PetType(pet) => {
            if !PET_TYPES.contains(&pet.as_str()) {
                return Applied::Unchanged;
            }
            new.pet = pet.clone();
        }
        SettingsAction::PetSize(k) => new.pet_size = *k,
        SettingsAction::TextSize(k) => new.text_size = *k,
        SettingsAction::NameTags(on) => new.name_tags = *on,
        SettingsAction::ConflictWarnings(on) => new.conflict_warnings = *on,
        SettingsAction::UpdateCheck(on) => new.update_check = *on,
        SettingsAction::SetList(field, text) => match parse_list(*field, text) {
            Ok(value) => *list_value_mut(&mut new, *field) = value,
            Err(errors) => return Applied::Invalid(*field, errors),
        },
        SettingsAction::ResetList(field) => *list_value_mut(&mut new, *field) = None,
        SettingsAction::LoginItem(_)
        | SettingsAction::ToggleAgent(_)
        | SettingsAction::DisconnectAll
        | SettingsAction::OpenConfigFile
        | SettingsAction::Refresh => return Applied::External,
    }
    if new == *cfg {
        Applied::Unchanged
    } else {
        Applied::Config(new)
    }
}
