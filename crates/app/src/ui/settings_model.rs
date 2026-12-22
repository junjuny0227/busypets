//! 설정 창 모델 (2026-12-16 사용자 결정: "설정…"은 `config.toml`을 편집기로 여는 대신 설정 창을 연다).
//!
//! OS와 무관한 순수 함수 둘로 나눈다. [`settings_view`]는 설정·연결 상태에서 창에 보일 값을 만들고,
//! [`apply`]는 창이 보낸 [`SettingsAction`]을 설정에 적용해 새 설정(저장하고 반영할 값)이나 검사 오류를
//! 돌려준다. 실제 창은 `platform::macos::settings_window`가 그리고, 동작은 앱 이벤트 루프 한 곳에서
//! 처리한다(메뉴 동작과 같은 길).
//!
//! 창이 보여 줄 것과 창 조작을 동작으로 바꾸는 규칙(팝업 순번, 목록 칸을 다시 채울 때, 목록 오류)도 여기
//! 둔다. 그래야 Windows·Linux 창은 그리기만 새로 만든다.

use pet_agents::Capability;
use pet_core::classify::{BuildPatterns, DEFAULT_BUILD_PATTERNS};
use pet_core::conflict::DEFAULT_IGNORE;
use pet_core::event::AgentId;
use pet_engine::{AppConfig, SizeStep};

use crate::l10n::{Lang, Msg, fill, size_label, tr};
use crate::ui::menu_model::{AgentRow, LoginState};

/// 내장 펫 종류 하나. 팩 폴더는 `assets/pets/<id>/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PetKind {
    pub id: &'static str,
    pub label: Msg,
}

/// 내장 펫(설정 창 목록 앞쪽 순서). 내장 펫 목록은 이것 하나다: 팩을 더하면 여기 한 줄과 이름 문구(`Msg`)를
/// 더한다(`assets/pets/`의 폴더와 같은지 테스트가 본다). 슬라임, 우파루파, 레서판다, 목도리 펭귄, 꼬마 용이다(2026-12-22 사용자 결정).
/// MIT로 낼 수 없는 팩은 넣지 않고 사용자 펫 폴더([`user_pets`])로 쓴다(2026-12-17 사용자 결정).
pub const PETS: [PetKind; 5] = [
    PetKind {
        id: "slime",
        label: Msg::PetSlime,
    },
    PetKind {
        id: "axolotl",
        label: Msg::PetAxolotl,
    },
    PetKind {
        id: "redpanda",
        label: Msg::PetRedPanda,
    },
    PetKind {
        id: "penguin",
        label: Msg::PetPenguin,
    },
    PetKind {
        id: "dragon",
        label: Msg::PetDragon,
    },
];

/// 내장 펫 종류 이름. 목록에 없는 펫은 설정 값 그대로.
pub fn pet_label(pet: &str, lang: Lang) -> String {
    PETS.iter()
        .find(|p| p.id == pet)
        .map_or_else(|| pet.to_string(), |p| tr(p.label, lang).to_string())
}

/// 펫 id가 경로 성분 하나인가(팩 폴더 이름으로 써도 되는가). `/`·역슬래시가 들었거나 `.`, `..`, 빈 값이면 아니다.
pub fn is_pet_id(id: &str) -> bool {
    !id.is_empty() && !id.contains(['/', '\\']) && id != "." && id != ".."
}

/// 내장 펫([`PETS`])의 id인가.
pub fn is_builtin_pet(id: &str) -> bool {
    PETS.iter().any(|p| p.id == id)
}

/// 사용자 펫 팩 하나(`<데이터 폴더>/pets/<id>/pet.toml`, 내장 팩과 같은 형식).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserPet {
    /// 폴더 이름(설정의 `pet` 값).
    pub id: String,
    /// `pet.toml`의 `name`. 비었으면 폴더 이름.
    pub name: String,
}

/// 사용자 펫 폴더(`dir` = `<데이터 폴더>/pets`)에서 쓸 수 있는 팩을 id 순으로 읽는다. 폴더 이름이 경로 성분
/// 하나가 아니거나([`is_pet_id`]), 내장 펫과 id가 같거나(내장 펫이 이긴다), 팩을 읽지 못하는 폴더는 뺀다.
/// 폴더가 없으면 빈 목록. 설정 창을 열 때와 설정이 바뀔 때만 부른다(감시하지 않는다).
pub fn user_pets(dir: &std::path::Path) -> Vec<UserPet> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut pets: Vec<UserPet> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let id = e.file_name().into_string().ok()?;
            if !is_pet_id(&id) || is_builtin_pet(&id) {
                return None;
            }
            let pack = pet_render::load_pack(&e.path()).ok()?;
            let name = pack.name.trim();
            let name = if name.is_empty() {
                id.clone()
            } else {
                name.to_string()
            };
            Some(UserPet { id, name })
        })
        .collect();
    pets.sort_by(|a, b| a.id.cmp(&b.id));
    pets
}

/// 일반 탭의 팝업.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    Pet,
    PetSize,
    TextSize,
}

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
    /// 이름표에 브랜치 표시(`tag_branch`).
    TagBranch(bool),
    ConflictWarnings(bool),
    /// 승인 대기와 완료를 소리로 알리기(`sounds`).
    Sounds(bool),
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

/// 저장하지 못한 목록 칸의 오류(칸마다 마지막 것). 조립 쪽이 들고 있다가 [`SettingsUi`]로 넘긴다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListErrors {
    build: Option<Vec<LineError>>,
    ignore: Option<Vec<LineError>>,
}

impl ListErrors {
    fn slot(&mut self, field: ListField) -> &mut Option<Vec<LineError>> {
        match field {
            ListField::BuildPatterns => &mut self.build,
            ListField::Ignore => &mut self.ignore,
        }
    }

    pub fn get(&self, field: ListField) -> Option<&[LineError]> {
        match field {
            ListField::BuildPatterns => self.build.as_deref(),
            ListField::Ignore => self.ignore.as_deref(),
        }
    }

    pub fn set(&mut self, field: ListField, errors: Vec<LineError>) {
        *self.slot(field) = Some(errors);
    }

    /// 동작의 결과를 반영한다: 틀린 목록이면 그 칸의 오류를 두고, 그 칸을 저장했거나 그대로이거나
    /// "기본값으로"를 눌렀으면 지운다. 다른 동작은 두지 않는다(사용자가 고치던 틀린 글은 창에 남는다).
    pub fn record(&mut self, action: &SettingsAction, applied: &Applied) {
        match (action, applied) {
            (_, Applied::Invalid(field, errors)) => self.set(*field, errors.clone()),
            (SettingsAction::SetList(field, _) | SettingsAction::ResetList(field), _) => {
                *self.slot(*field) = None;
            }
            _ => {}
        }
    }

    /// 설정이 밖에서 바뀌었다(손으로 고친 파일). 값이 바뀐 칸은 창이 글을 다시 채우므로 오류를 지운다.
    pub fn config_changed(&mut self, old: &AppConfig, new: &AppConfig) {
        for field in [ListField::BuildPatterns, ListField::Ignore] {
            if list_value(old, field) != list_value(new, field) {
                *self.slot(field) = None;
            }
        }
    }
}

/// 설정 파일에 없는 화면 상태.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsUi {
    /// 실행 위치가 응용 프로그램 폴더이고 translocation이 아님(Task 9).
    pub can_connect: bool,
    pub login: LoginState,
    pub list_errors: ListErrors,
    /// 사용자 펫 폴더의 팩([`user_pets`]). 펫 목록에서 내장 펫 뒤에 온다.
    pub user_pets: Vec<UserPet>,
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
    /// 펫 크기·글자 크기 팝업의 (값, 이름).
    pub size_options: Vec<(SizeStep, String)>,
    pub pet_size: SizeStep,
    pub text_size: SizeStep,
    pub name_tags: bool,
    /// 이름표에 브랜치 표시. 이름표가 꺼져 있으면 누를 수 없다([`SettingsView::tag_branch_enabled`]).
    pub tag_branch: bool,
    pub tag_branch_enabled: bool,
    pub conflict_warnings: bool,
    pub sounds: bool,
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
    /// 저장하지 못한 목록 칸 글의 오류(한 줄에 하나). 없으면 숨긴다.
    pub build_error: Option<String>,
    pub ignore_error: Option<String>,
}

impl SettingsView {
    /// 팝업의 항목 이름(순서대로).
    pub fn popup_items(&self, popup: Popup) -> Vec<String> {
        match popup {
            Popup::Pet => self.pet_options.iter().map(|(_, l)| l.clone()).collect(),
            Popup::PetSize | Popup::TextSize => {
                self.size_options.iter().map(|(_, l)| l.clone()).collect()
            }
        }
    }

    /// 팝업에서 골라 둘 항목 순번. 설정 값이 목록에 없으면 None(아무것도 고르지 않는다).
    pub fn popup_index(&self, popup: Popup) -> Option<usize> {
        let size = |want: SizeStep| self.size_options.iter().position(|(k, _)| *k == want);
        match popup {
            Popup::Pet => self.pet_options.iter().position(|(v, _)| *v == self.pet),
            Popup::PetSize => size(self.pet_size),
            Popup::TextSize => size(self.text_size),
        }
    }

    /// 팝업에서 `index`번째를 골랐을 때의 동작.
    pub fn popup_action(&self, popup: Popup, index: usize) -> Option<SettingsAction> {
        match popup {
            Popup::Pet => self
                .pet_options
                .get(index)
                .map(|(v, _)| SettingsAction::PetType(v.clone())),
            Popup::PetSize => self
                .size_options
                .get(index)
                .map(|(k, _)| SettingsAction::PetSize(*k)),
            Popup::TextSize => self
                .size_options
                .get(index)
                .map(|(k, _)| SettingsAction::TextSize(*k)),
        }
    }

    /// 목록 칸의 (지금 쓰는 값의 글, 기본값인지, 오류).
    pub fn list(&self, field: ListField) -> (&str, bool, Option<&str>) {
        match field {
            ListField::BuildPatterns => (
                &self.build_text,
                self.build_default,
                self.build_error.as_deref(),
            ),
            ListField::Ignore => (
                &self.ignore_text,
                self.ignore_default,
                self.ignore_error.as_deref(),
            ),
        }
    }
}

/// 목록 칸의 글을 설정 값(`text`)으로 다시 채울지. 사용자가 고치고 있지 않고, 창이 마지막으로 채운 글
/// (`shown`, 아직 채운 적 없으면 None)과 설정 값이 다를 때만 채운다(저장, "기본값으로", 손으로 고친 파일).
/// 설정 값이 그대로면 사용자가 고치던 글(틀린 줄 포함)을 그대로 둔다. "기본값으로"는 창이 `shown`을 잊어
/// 다시 채우게 한다.
pub fn list_needs_refill(shown: Option<&str>, text: &str, editing: bool) -> bool {
    !editing && shown != Some(text)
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
        pet_options: PETS
            .iter()
            .map(|p| (p.id.to_string(), tr(p.label, lang).to_string()))
            .chain(ui.user_pets.iter().map(|p| (p.id.clone(), p.name.clone())))
            .collect(),
        size_options: SizeStep::ALL
            .iter()
            .map(|&k| (k, size_label(k, lang).to_string()))
            .collect(),
        pet_size: cfg.pet_size,
        text_size: cfg.text_size,
        name_tags: cfg.name_tags,
        tag_branch: cfg.tag_branch,
        tag_branch_enabled: cfg.name_tags,
        conflict_warnings: cfg.conflict_warnings,
        sounds: cfg.sounds,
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
        build_error: ui
            .list_errors
            .get(ListField::BuildPatterns)
            .map(|e| list_error_text(e, lang)),
        ignore_error: ui
            .list_errors
            .get(ListField::Ignore)
            .map(|e| list_error_text(e, lang)),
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
            // 창은 내장 펫과 사용자 펫 폴더의 팩만 보인다. 그 사이 사라진 팩은 그릴 때 슬라임으로 바뀐다
            // (`app::overlay_pet`). 경로 성분 하나가 아닌 값은 받지 않는다.
            if !is_pet_id(pet) {
                return Applied::Unchanged;
            }
            new.pet = pet.clone();
        }
        SettingsAction::PetSize(k) => new.pet_size = *k,
        SettingsAction::TextSize(k) => new.text_size = *k,
        SettingsAction::NameTags(on) => new.name_tags = *on,
        SettingsAction::TagBranch(on) => new.tag_branch = *on,
        SettingsAction::ConflictWarnings(on) => new.conflict_warnings = *on,
        SettingsAction::Sounds(on) => new.sounds = *on,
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
