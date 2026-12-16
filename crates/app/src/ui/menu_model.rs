//! 메뉴 구성 (계획 4 Task 8). OS와 무관한 순수 함수로 메뉴 모델을 만들고, 앞 모델과 비교해
//! 바뀐 행만 고칠지 메뉴를 다시 만들지 정한다. 실제 메뉴는 `ui::menubar`가 그린다.

use pet_agents::Capability;
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::PetState;
use pet_core::view::{SessionView, Snapshot, TAG_SEPARATOR};
use pet_core::warning::ConflictView;
use pet_engine::{AppConfig, SizeStep};

use crate::l10n::{Lang, Msg, fill, pet_label, size_label, state_msg, tr};

/// v1의 펫 종류.
pub const PET_TYPES: [&str; 1] = ["slime"];

/// 화면 상태 중 설정 파일에 없는 것.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiState {
    /// 실행 위치가 응용 프로그램 폴더이고 translocation이 아님(Task 9).
    pub can_connect: bool,
    pub hidden: bool,
    pub login: LoginState,
    pub config_error: bool,
    /// 단축키(⌥⌘P) 등록에 성공했는가. 실패하면 메뉴에서 단축키 표시를 뺀다.
    pub hotkey_ok: bool,
}

/// 로그인 항목 상태(Task 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginState {
    On,
    Off,
    NeedsApproval,
}

/// 새 버전 정보(Task 10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
}

/// 에이전트 연결 메뉴의 한 줄. `installed`는 5초마다 연결부 `is_installed`로 다시 채운다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRow {
    pub id: AgentId,
    /// 연결부 `display_name`.
    pub name: &'static str,
    pub detected: bool,
    pub installed: bool,
    pub capability: Capability,
    /// 연결부 `post_install_note().is_some()`.
    pub has_note: bool,
}

/// 메뉴 행이 보내는 동작.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MenuId {
    PetType(String),
    /// 펫 크기(작게·보통·크게).
    PetSize(SizeStep),
    /// 이름표와 말풍선의 글자 크기.
    TextSize(SizeStep),
    /// 연결 안 된 에이전트는 연결, 연결된 에이전트는 연결 해제(조립 쪽이 `installed`로 정한다).
    ConnectAgent(AgentId),
    DisconnectAll,
    HidePets,
    Dnd30,
    NameTags,
    ConflictWarnings,
    LoginItem,
    OpenSettings,
    OpenUpdate,
    Quit,
}

impl MenuId {
    /// 메뉴 라이브러리에 넘기는 문자열 id.
    pub fn key(&self) -> String {
        match self {
            MenuId::PetType(p) => format!("pet:{p}"),
            MenuId::PetSize(k) => format!("pet-size:{}", k.as_str()),
            MenuId::TextSize(k) => format!("text-size:{}", k.as_str()),
            MenuId::ConnectAgent(a) => format!("connect:{a}"),
            MenuId::DisconnectAll => "disconnect-all".into(),
            MenuId::HidePets => "hide-pets".into(),
            MenuId::Dnd30 => "dnd30".into(),
            MenuId::NameTags => "name-tags".into(),
            MenuId::ConflictWarnings => "conflict-warnings".into(),
            MenuId::LoginItem => "login-item".into(),
            MenuId::OpenSettings => "open-settings".into(),
            MenuId::OpenUpdate => "open-update".into(),
            MenuId::Quit => "quit".into(),
        }
    }

    /// [`MenuId::key`]의 반대. 모르는 id(정보 행 등)는 None.
    pub fn from_key(key: &str) -> Option<MenuId> {
        if let Some(p) = key.strip_prefix("pet:") {
            return Some(MenuId::PetType(p.to_string()));
        }
        if let Some(k) = key.strip_prefix("pet-size:") {
            return SizeStep::parse(k).map(MenuId::PetSize);
        }
        if let Some(k) = key.strip_prefix("text-size:") {
            return SizeStep::parse(k).map(MenuId::TextSize);
        }
        if let Some(a) = key.strip_prefix("connect:") {
            return a.parse().ok().map(MenuId::ConnectAgent);
        }
        Some(match key {
            "disconnect-all" => MenuId::DisconnectAll,
            "hide-pets" => MenuId::HidePets,
            "dnd30" => MenuId::Dnd30,
            "name-tags" => MenuId::NameTags,
            "conflict-warnings" => MenuId::ConflictWarnings,
            "login-item" => MenuId::LoginItem,
            "open-settings" => MenuId::OpenSettings,
            "open-update" => MenuId::OpenUpdate,
            "quit" => MenuId::Quit,
            _ => return None,
        })
    }
}

/// 메뉴 행 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    /// 정보 행(설정 파일 오류, 옮기기 안내).
    Header(String),
    Conflict {
        title: String,
        detail: String,
    },
    Session {
        /// 메뉴가 열린 채 행 수가 바뀔 때 같은 세션 행을 찾는 열쇠([`plan`]).
        key: SessionKey,
        color: u8,
        text: String,
        detail: String,
    },
    Toggle {
        id: MenuId,
        label: String,
        checked: bool,
        /// false면 누를 수 없다(응용 프로그램 폴더 밖의 "로그인 시 실행").
        enabled: bool,
    },
    Action {
        id: MenuId,
        label: String,
        enabled: bool,
    },
    Submenu {
        label: String,
        items: Vec<MenuItem>,
    },
    Separator,
}

/// 메뉴 전체.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuModel {
    pub items: Vec<MenuItem>,
}

/// 앞 모델과 새 모델의 차이.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuDiff {
    /// 행 수나 행 종류가 바뀌어 메뉴를 다시 만든다.
    Rebuild,
    /// 구조는 같고 이 행들만 고친다. 경로는 최상위 순번, 하위 메뉴 안이면 `[하위 메뉴 순번, 행 순번]`.
    Patch(Vec<Vec<usize>>),
}

/// 새 모델을 메뉴에 넣는 방법([`plan`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuPlan {
    /// 메뉴가 닫혀 있고 구조가 바뀌었다. 다시 만든다.
    Rebuild,
    /// 구조가 같다. 이 경로의 행만 고친다([`MenuDiff::Patch`]와 같다).
    Patch(Vec<Vec<usize>>),
    /// 메뉴가 열린 채 구조가 바뀌었다. 다시 만들면 열린 메뉴가 닫히므로 닫힐 때까지 미룬다.
    /// 그동안은 양쪽에 다 있는 행(같은 동작 id나 같은 세션)만 제자리에서 고친다:
    /// `(지금 보이는 행 경로, 새 모델 행 경로)`.
    Defer(Vec<(Vec<usize>, Vec<usize>)>),
}

/// 지금 보이는 모델(`shown`)에 새 모델을 어떻게 넣을지 정한다. `open`은 메뉴가 열려 있는가.
pub fn plan(shown: &MenuModel, new: &MenuModel, open: bool) -> MenuPlan {
    match diff(shown, new) {
        MenuDiff::Patch(paths) => MenuPlan::Patch(paths),
        MenuDiff::Rebuild if !open => MenuPlan::Rebuild,
        MenuDiff::Rebuild => {
            let mut new_rows = Vec::new();
            keyed_rows(&new.items, &mut Vec::new(), &mut new_rows);
            let mut old_rows = Vec::new();
            keyed_rows(&shown.items, &mut Vec::new(), &mut old_rows);
            let pairs = old_rows
                .into_iter()
                .filter_map(|(path, item)| {
                    let (new_path, new_item) = new_rows
                        .iter()
                        .find(|(_, n)| row_key(n) == row_key(item) && same_shape(n, item))?;
                    (*new_item != item).then(|| (path, new_path.clone()))
                })
                .collect();
            MenuPlan::Defer(pairs)
        }
    }
}

/// 제자리에서 같은 행을 찾는 열쇠.
#[derive(PartialEq, Eq)]
enum RowKey<'a> {
    Id(&'a MenuId),
    Session(&'a SessionKey),
}

fn row_key(item: &MenuItem) -> Option<RowKey<'_>> {
    match item {
        MenuItem::Toggle { id, .. } | MenuItem::Action { id, .. } => Some(RowKey::Id(id)),
        MenuItem::Session { key, .. } => Some(RowKey::Session(key)),
        _ => None,
    }
}

/// 열쇠가 있는 행과 그 경로(하위 메뉴 안이면 `[하위 메뉴 순번, 행 순번]`).
fn keyed_rows<'a>(
    items: &'a [MenuItem],
    prefix: &mut Vec<usize>,
    out: &mut Vec<(Vec<usize>, &'a MenuItem)>,
) {
    for (i, item) in items.iter().enumerate() {
        prefix.push(i);
        match item {
            MenuItem::Submenu { items, .. } => keyed_rows(items, prefix, out),
            _ if row_key(item).is_some() => out.push((prefix.clone(), item)),
            _ => {}
        }
        prefix.pop();
    }
}

/// 메뉴바 제목: 보이는 세션 수, 충돌이 있으면 `⚔ N`(예: `"7  ⚔ 1"`).
pub fn menubar_title(snap: &Snapshot) -> String {
    let sessions = snap.sessions.iter().filter(|s| s.info.visible).count();
    match snap.conflicts.len() {
        0 => sessions.to_string(),
        n => format!("{sessions}  ⚔ {n}"),
    }
}

/// 메뉴 모델(스펙 5.5 순서). 순수 함수다.
pub fn build_menu(
    snap: &Snapshot,
    cfg: &AppConfig,
    ui: &UiState,
    agents: &[AgentRow],
    update: Option<&UpdateInfo>,
    now_ms: u64,
    lang: Lang,
) -> MenuModel {
    let t = |m| tr(m, lang);
    let mut items = Vec::new();

    if ui.config_error {
        items.push(MenuItem::Header(t(Msg::ConfigError).to_string()));
        items.push(MenuItem::Separator);
    }

    // 1. 충돌 카드
    if !snap.conflicts.is_empty() {
        items.extend(
            snap.conflicts
                .iter()
                .map(|c| conflict_card(snap, c, now_ms, lang)),
        );
        items.push(MenuItem::Separator);
    }

    // 2. 에이전트 목록(보이는 세션만)
    let visible: Vec<&SessionView> = snap.sessions.iter().filter(|s| s.info.visible).collect();
    if !visible.is_empty() {
        items.extend(visible.iter().map(|s| MenuItem::Session {
            key: s.info.key.clone(),
            color: s.info.color,
            text: format!("{} · {}", s.info.key.agent, session_tag(s)),
            detail: session_detail(s, now_ms, lang),
        }));
        items.push(MenuItem::Separator);
    }

    // 3. 펫 종류
    items.push(MenuItem::Submenu {
        label: t(Msg::PetType).to_string(),
        items: PET_TYPES
            .iter()
            .map(|p| MenuItem::Toggle {
                id: MenuId::PetType(p.to_string()),
                label: pet_label(p, lang),
                checked: cfg.pet == *p,
                enabled: true,
            })
            .collect(),
    });

    // 펫 크기, 글자 크기(이름표와 말풍선)
    let sizes = |label: Msg, current: SizeStep, id: fn(SizeStep) -> MenuId| MenuItem::Submenu {
        label: t(label).to_string(),
        items: SizeStep::ALL
            .iter()
            .map(|&k| MenuItem::Toggle {
                id: id(k),
                label: size_label(k, lang).to_string(),
                checked: current == k,
                enabled: true,
            })
            .collect(),
    };
    items.push(sizes(Msg::PetSize, cfg.pet_size, MenuId::PetSize));
    items.push(sizes(Msg::TextSize, cfg.text_size, MenuId::TextSize));

    // 4. 에이전트 연결
    items.push(MenuItem::Submenu {
        label: t(Msg::ConnectAgents).to_string(),
        items: connect_items(ui, agents, lang),
    });
    items.push(MenuItem::Separator);

    // 5. 펫 숨기기, 방해 금지
    let hide = if ui.hotkey_ok {
        Msg::HidePetsHotkey
    } else {
        Msg::HidePets
    };
    items.push(MenuItem::Toggle {
        id: MenuId::HidePets,
        label: t(hide).to_string(),
        checked: ui.hidden,
        enabled: true,
    });
    let dnd_left = cfg.dnd_until_ms.filter(|&until| until > now_ms);
    items.push(MenuItem::Toggle {
        id: MenuId::Dnd30,
        label: match dnd_left {
            Some(until) => {
                let min = (until - now_ms).div_ceil(60_000).to_string();
                fill(t(Msg::DndLeft), &[("min", &min)])
            }
            None => t(Msg::Dnd30).to_string(),
        },
        checked: dnd_left.is_some(),
        enabled: true,
    });
    items.push(MenuItem::Separator);

    // 6. 체크 항목
    items.push(MenuItem::Toggle {
        id: MenuId::NameTags,
        label: t(Msg::NameTags).to_string(),
        checked: cfg.name_tags,
        enabled: true,
    });
    items.push(MenuItem::Toggle {
        id: MenuId::ConflictWarnings,
        label: t(Msg::ConflictWarnings).to_string(),
        checked: cfg.conflict_warnings,
        enabled: true,
    });
    items.push(MenuItem::Toggle {
        id: MenuId::LoginItem,
        label: match ui.login {
            LoginState::NeedsApproval => t(Msg::LoginItemNeedsApproval),
            LoginState::On | LoginState::Off => t(Msg::LoginItem),
        }
        .to_string(),
        checked: ui.login == LoginState::On,
        // 응용 프로그램 폴더 밖에서는 로그인 항목을 등록하지 않는다(누를 수 없게 둔다).
        enabled: ui.can_connect,
    });
    items.push(MenuItem::Separator);

    // 7. 새 버전, 설정, 종료
    if let Some(u) = update {
        items.push(MenuItem::Action {
            id: MenuId::OpenUpdate,
            label: fill(t(Msg::UpdateAvailable), &[("version", &u.version)]),
            enabled: true,
        });
    }
    items.push(MenuItem::Action {
        id: MenuId::OpenSettings,
        label: t(Msg::Settings).to_string(),
        enabled: true,
    });
    items.push(MenuItem::Action {
        id: MenuId::Quit,
        label: t(Msg::Quit).to_string(),
        enabled: true,
    });

    MenuModel { items }
}

fn find<'a>(snap: &'a Snapshot, key: &SessionKey) -> Option<&'a SessionView> {
    snap.sessions.iter().find(|s| &s.info.key == key)
}

/// 충돌 한쪽: `claude · feat-login`(브랜치가 없으면 이름표).
fn side(snap: &Snapshot, key: &SessionKey) -> String {
    match find(snap, key) {
        Some(s) => {
            let label = s.branch.as_deref().unwrap_or(&s.tag);
            format!("{} · {label}", key.agent)
        }
        None => key.agent.to_string(),
    }
}

/// `api-server · auth.rs › verify_token()` / `claude · feat-login ↔ codex · fix-session · 경고 보냄 · 3분 전`
fn conflict_card(snap: &Snapshot, c: &ConflictView, now_ms: u64, lang: Lang) -> MenuItem {
    let mut title = String::new();
    let repo = find(snap, &c.a)
        .or_else(|| find(snap, &c.b))
        .and_then(|s| s.repo.as_deref());
    if let Some(repo) = repo {
        title.push_str(repo);
        title.push_str(" · ");
    }
    title.push_str(&c.file);
    if let Some(f) = &c.function {
        title.push_str(&format!(" › {f}()"));
    }
    let mut detail = format!("{} ↔ {}", side(snap, &c.a), side(snap, &c.b));
    if let Some(at) = c.warned_at_ms {
        let min = now_ms.saturating_sub(at) / 60_000;
        detail.push_str(" · ");
        detail.push_str(&match min {
            0 => tr(Msg::WarnedJustNow, lang).to_string(),
            m => fill(tr(Msg::WarnedAgo, lang), &[("min", &m.to_string())]),
        });
    }
    MenuItem::Conflict { title, detail }
}

/// 세션 행의 이름표. 행이 이미 에이전트 id로 시작하므로 이름표 끝의 ` (에이전트 id)`(같은 브랜치에
/// 세션이 둘 이상일 때 붙는다)는 뺀다.
fn session_tag(s: &SessionView) -> &str {
    let agent = s.info.key.agent.as_str();
    if !s.tag.contains(TAG_SEPARATOR) {
        // 접미사는 `레포 › 브랜치` 꼴에만 붙는다. 폴더 이름이 우연히 `(claude)`로 끝나도 그대로 둔다.
        return &s.tag;
    }
    s.tag
        .strip_suffix(')')
        .and_then(|t| t.strip_suffix(agent))
        .and_then(|t| t.strip_suffix(" ("))
        .unwrap_or(&s.tag)
}

/// `Building · cargo test`, `승인 대기 · 0:42`.
fn session_detail(s: &SessionView, now_ms: u64, lang: Lang) -> String {
    let info = &s.info;
    let extra = match info.state {
        PetState::Thinking | PetState::Typing => info.last_tool.clone(),
        PetState::Building => info.last_command.clone(),
        PetState::Conducting { n } => Some(n.to_string()),
        PetState::Waiting => info.waiting_since_ms.map(|since| {
            let secs = now_ms.saturating_sub(since) / 1000;
            format!("{}:{:02}", secs / 60, secs % 60)
        }),
        PetState::Done => info
            .done_since_ms
            .map(|_| tr(Msg::DoneUnacked, lang).to_string()),
        PetState::Idle | PetState::Juggling | PetState::Error | PetState::Conflict { .. } => None,
    };
    let label = tr(state_msg(info.state), lang);
    match extra.filter(|e| !e.is_empty()) {
        Some(e) => format!("{label} · {e}"),
        None => label.to_string(),
    }
}

fn capability_label(c: Capability, lang: Lang) -> &'static str {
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

fn connect_items(ui: &UiState, agents: &[AgentRow], lang: Lang) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if !ui.can_connect {
        items.push(MenuItem::Header(
            tr(Msg::MoveToApplications, lang).to_string(),
        ));
        items.push(MenuItem::Separator);
    }
    for a in agents {
        let (label, usable) = if a.installed {
            (
                format!("✓ {} — {}", a.name, capability_label(a.capability, lang)),
                true,
            )
        } else if a.detected {
            (
                format!("{} — {}", a.name, tr(Msg::NotConnected, lang)),
                true,
            )
        } else {
            (
                format!("{} — {}", a.name, tr(Msg::NotInstalled, lang)),
                false,
            )
        };
        items.push(MenuItem::Action {
            id: MenuId::ConnectAgent(a.id),
            label,
            enabled: usable && ui.can_connect,
        });
    }
    items.push(MenuItem::Separator);
    items.push(MenuItem::Action {
        id: MenuId::DisconnectAll,
        label: tr(Msg::DisconnectAll, lang).to_string(),
        enabled: ui.can_connect && agents.iter().any(|a| a.installed),
    });
    items
}

/// 행 종류와 동작 id가 같은가(같으면 그 자리의 메뉴 항목을 그대로 고쳐 쓸 수 있다).
fn same_shape(a: &MenuItem, b: &MenuItem) -> bool {
    match (a, b) {
        (MenuItem::Header(_), MenuItem::Header(_))
        | (MenuItem::Conflict { .. }, MenuItem::Conflict { .. })
        | (MenuItem::Session { .. }, MenuItem::Session { .. })
        | (MenuItem::Separator, MenuItem::Separator) => true,
        (MenuItem::Toggle { id: x, .. }, MenuItem::Toggle { id: y, .. })
        | (MenuItem::Action { id: x, .. }, MenuItem::Action { id: y, .. }) => x == y,
        (MenuItem::Submenu { items: x, .. }, MenuItem::Submenu { items: y, .. }) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_shape(p, q))
        }
        _ => false,
    }
}

/// 앞 모델과 새 모델을 비교한다. 행 수나 종류가 바뀌면 [`MenuDiff::Rebuild`], 아니면 바뀐 행의 경로.
/// 하위 메뉴는 제목이 바뀌면 그 하위 메뉴 경로를, 안의 행이 바뀌면 그 행의 경로를 넣는다.
pub fn diff(old: &MenuModel, new: &MenuModel) -> MenuDiff {
    if old.items.len() != new.items.len()
        || !old
            .items
            .iter()
            .zip(&new.items)
            .all(|(a, b)| same_shape(a, b))
    {
        return MenuDiff::Rebuild;
    }
    let mut changed = Vec::new();
    for (i, (a, b)) in old.items.iter().zip(&new.items).enumerate() {
        match (a, b) {
            (
                MenuItem::Submenu {
                    label: la,
                    items: xa,
                },
                MenuItem::Submenu {
                    label: lb,
                    items: xb,
                },
            ) => {
                if la != lb {
                    changed.push(vec![i]);
                }
                for (j, (p, q)) in xa.iter().zip(xb).enumerate() {
                    if p != q {
                        changed.push(vec![i, j]);
                    }
                }
            }
            _ if a != b => changed.push(vec![i]),
            _ => {}
        }
    }
    MenuDiff::Patch(changed)
}
