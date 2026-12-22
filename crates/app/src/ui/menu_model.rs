//! 메뉴 구성 (계획 4 Task 8). OS와 무관한 순수 함수로 메뉴 모델을 만들고, 앞 모델과 비교해
//! 바뀐 행만 고칠지 메뉴를 다시 만들지 정한다. 실제 메뉴는 `ui::menubar`가 그린다.
//! 메뉴에는 자주 쓰는 항목만 둔다. 펫 종류·크기, 에이전트 연결, 체크 항목은 설정 창(`ui::settings_model`)에
//! 있다(2026-12-16 사용자 결정).

use pet_agents::Capability;
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::PetState;
use pet_core::view::{SessionView, Snapshot, TAG_SEPARATOR};
use pet_core::warning::ConflictView;
use pet_engine::AppConfig;

use crate::attention::jump_target;
use crate::l10n::{Lang, Msg, fill, state_msg, tr};
use crate::ui::overlay_view::tag_with_branch;

/// 세션 행 세부에 넣는 마지막 도구·명령(`도구: 명령`)의 최대 글자 수(넘으면 `…`로 자른다). 메뉴 행이 화면 폭을
/// 넘지 않게 한다.
pub const SESSION_TOOL_CHARS: usize = 32;

/// 메뉴에 필요한 화면 상태 중 설정 파일에 없는 것.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiState {
    pub hidden: bool,
    pub config_error: bool,
    /// 단축키(⌥⌘P) 등록에 성공했는가. 실패하면 메뉴에서 단축키 표시를 뺀다.
    pub hotkey_ok: bool,
    /// 단축키(⇧⌥⌘P) 등록에 성공했는가.
    pub jump_hotkey_ok: bool,
    /// 메뉴에서 누른 업데이트 확인이 도는 중인가.
    pub checking_update: bool,
}

/// 로그인 항목 상태(Task 10). 설정 창이 보여 준다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginState {
    On,
    Off,
    NeedsApproval,
}

/// 새 버전 정보(Task 10, 계획 5 Task 4a).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    /// 릴리스 페이지.
    pub url: String,
    /// 받아서 서명·번들 검사를 마친 새 `.app`(데이터 폴더 안). 있으면 메뉴가 "설치 후 다시 시작"이 된다.
    /// 없으면(스스로 바꿀 수 없는 자리, 받기·검증 실패) 릴리스 페이지 안내만 한다.
    pub staged: Option<std::path::PathBuf>,
}

/// 에이전트 한 줄(첫 실행 알림, 설정 창 에이전트 탭). `installed`는 설정 창을 열 때와 탭을 바꿀 때 연결부
/// `is_installed`로 다시 채운다.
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
    /// 기다리는 에이전트로 가기(⇧⌥⌘P).
    JumpWaiting,
    HidePets,
    Dnd30,
    /// 설정 창을 연다(⌘,).
    OpenSettings,
    OpenUpdate,
    /// 지금 업데이트를 확인한다.
    CheckUpdate,
    /// 준비한 새 버전을 설치하고 다시 시작한다.
    InstallUpdate,
    Quit,
}

impl MenuId {
    /// 메뉴 라이브러리에 넘기는 문자열 id.
    pub fn key(&self) -> String {
        match self {
            MenuId::JumpWaiting => "jump-waiting".into(),
            MenuId::HidePets => "hide-pets".into(),
            MenuId::Dnd30 => "dnd30".into(),
            MenuId::OpenSettings => "open-settings".into(),
            MenuId::OpenUpdate => "open-update".into(),
            MenuId::CheckUpdate => "check-update".into(),
            MenuId::InstallUpdate => "install-update".into(),
            MenuId::Quit => "quit".into(),
        }
    }

    /// [`MenuId::key`]의 반대. 모르는 id(정보 행 등)는 None.
    pub fn from_key(key: &str) -> Option<MenuId> {
        Some(match key {
            "jump-waiting" => MenuId::JumpWaiting,
            "hide-pets" => MenuId::HidePets,
            "dnd30" => MenuId::Dnd30,
            "open-settings" => MenuId::OpenSettings,
            "open-update" => MenuId::OpenUpdate,
            "check-update" => MenuId::CheckUpdate,
            "install-update" => MenuId::InstallUpdate,
            "quit" => MenuId::Quit,
            _ => return None,
        })
    }
}

/// 메뉴 행 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    /// 정보 행(설정 파일 오류).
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
        /// false면 누를 수 없다.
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

/// 메뉴 모델(스펙 5.5 순서): 설정 파일 오류, 충돌 카드, 세션, 기다리는 에이전트로 가기·펫 숨기기·방해 금지, 새 버전·업데이트 확인·설정…·종료.
/// 순수 함수다.
pub fn build_menu(
    snap: &Snapshot,
    cfg: &AppConfig,
    ui: &UiState,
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
            text: session_text(s),
            detail: session_detail(s, now_ms, lang),
        }));
        items.push(MenuItem::Separator);
    }

    // 3. 기다리는 에이전트로 가기, 펫 숨기기, 방해 금지
    let jump = if ui.jump_hotkey_ok {
        Msg::JumpWaitingHotkey
    } else {
        Msg::JumpWaiting
    };
    items.push(MenuItem::Action {
        id: MenuId::JumpWaiting,
        label: t(jump).to_string(),
        enabled: jump_target(snap).is_some(),
    });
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

    // 4. 새 버전, 설정, 종료
    if let Some(u) = update {
        let (id, msg) = if u.staged.is_some() {
            (MenuId::InstallUpdate, Msg::UpdateInstall)
        } else {
            (MenuId::OpenUpdate, Msg::UpdateAvailable)
        };
        items.push(MenuItem::Action {
            id,
            label: fill(t(msg), &[("version", &u.version)]),
            enabled: true,
        });
    }
    // 설치할 새 버전이 준비됐으면 위의 "설치 후 다시 시작"만 보인다.
    if update.is_none_or(|u| u.staged.is_none()) {
        let label = if ui.checking_update {
            Msg::CheckingUpdate
        } else {
            Msg::CheckUpdate
        };
        items.push(MenuItem::Action {
            id: MenuId::CheckUpdate,
            label: t(label).to_string(),
            enabled: !ui.checking_update,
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

/// 세션 행의 글: `<에이전트 id> · <이름표> · <브랜치>`(예: `claude · api-server · main`). 브랜치는 이름표 설정
/// (`tag_branch`)과 관계없이 늘 붙인다(git이 아니면 이름표만, detached HEAD는 `(detached)`, [`tag_with_branch`]).
pub fn session_text(s: &SessionView) -> String {
    let tag = tag_with_branch(session_tag(s), s.repo.as_deref(), s.branch.as_deref(), true);
    format!("{} · {tag}", s.info.key.agent)
}

/// 세션 행의 세부(2026-12-17 사용자 결정, 호버 말풍선 대신): 상태 이름([`state_label`]), 승인 대기면 기다린 시간,
/// 확인 전 완료면 `확인 전`, 그 뒤에 마지막 도구와 명령(`도구: 명령`, [`SESSION_TOOL_CHARS`]자에서 `…`).
/// 예: `Typing · Bash: cargo test`, `승인 대기 · 0:42`, `완료 · 확인 전`.
pub fn session_detail(s: &SessionView, now_ms: u64, lang: Lang) -> String {
    let info = &s.info;
    let mut parts = vec![state_label(info.state, lang)];
    match info.state {
        PetState::Waiting => parts.extend(info.waiting_since_ms.map(|since| {
            let secs = now_ms.saturating_sub(since) / 1000;
            format!("{}:{:02}", secs / 60, secs % 60)
        })),
        PetState::Done => parts.extend(
            info.done_since_ms
                .map(|_| tr(Msg::DoneUnacked, lang).to_string()),
        ),
        _ => {}
    }
    let tool = match (&info.last_tool, &info.last_command) {
        (Some(t), Some(c)) => Some(format!("{t}: {c}")),
        (Some(t), None) => Some(t.clone()),
        (None, Some(c)) => Some(c.clone()),
        (None, None) => None,
    };
    parts.extend(
        tool.map(|t| truncate(&t, SESSION_TOOL_CHARS))
            .filter(|t| !t.trim().is_empty()),
    );
    parts.join(" · ")
}

/// 상태 이름. [`state_msg`] 문구에 지휘 수와 충돌 단계를 붙인다.
pub fn state_label(state: PetState, lang: Lang) -> String {
    let label = tr(state_msg(state), lang);
    match state {
        PetState::Conducting { n } => format!("{label} ({n})"),
        PetState::Conflict { level } => fill(
            tr(Msg::StateConflictLevel, lang),
            &[("level", &level.to_string())],
        ),
        _ => label.to_string(),
    }
}

/// 한 줄로 만들고(제어 문자는 공백) `max`자를 넘으면 `…`로 자른다.
fn truncate(s: &str, max: usize) -> String {
    let one_line: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if one_line.chars().count() <= max {
        return one_line;
    }
    let mut out: String = one_line.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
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
