//! 메뉴 구성(계획 4 Task 8). `build_menu`는 순수 함수라 화면 없이 시험한다.

use std::path::PathBuf;

use busypets::l10n::{Lang, Msg, agent_note, tr};
use busypets::ui::menu_model::{
    AgentRow, LoginState, MenuDiff, MenuId, MenuItem, MenuModel, MenuPlan, UiState, UpdateInfo,
    build_menu, diff, menubar_title, plan,
};
use pet_agents::{Capability, all_connectors};
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{PetState, SessionInfo};
use pet_core::view::{SessionView, Snapshot};
use pet_core::warning::ConflictView;
use pet_engine::{AppConfig, SizeStep};

const NOW: u64 = 1_000_000_000;

fn key(agent: AgentId, id: &str) -> SessionKey {
    SessionKey {
        agent,
        id: id.to_string(),
    }
}

fn session(agent: AgentId, id: &str, tag: &str, branch: &str, state: PetState) -> SessionView {
    SessionView {
        info: SessionInfo {
            key: key(agent, id),
            cwd: PathBuf::from("/Users/dev/api-server"),
            state,
            color: 0,
            subagents: 0,
            last_command: None,
            last_tool: None,
            waiting_since_ms: None,
            visible: true,
            last_event_ms: NOW,
            window: None,
            done_since_ms: None,
        },
        tag: tag.to_string(),
        repo: Some("api-server".to_string()),
        branch: Some(branch.to_string()),
    }
}

/// 충돌 하나, 세션 둘(claude feat-login, codex fix-session).
fn conflict_snapshot() -> Snapshot {
    Snapshot {
        sessions: vec![
            session(
                AgentId::Claude,
                "s1",
                "api-server › feat-login",
                "feat-login",
                PetState::Conflict { level: 2 },
            ),
            session(
                AgentId::Codex,
                "s2",
                "api-server › fix-session",
                "fix-session",
                PetState::Conflict { level: 2 },
            ),
        ],
        conflicts: vec![ConflictView {
            a: key(AgentId::Claude, "s1"),
            b: key(AgentId::Codex, "s2"),
            file: "auth.rs".to_string(),
            function: Some("verify_token".to_string()),
            level: 2,
            warned_at_ms: Some(NOW - 3 * 60_000),
        }],
    }
}

fn ui() -> UiState {
    UiState {
        can_connect: true,
        hidden: false,
        login: LoginState::On,
        config_error: false,
        hotkey_ok: true,
    }
}

fn row(id: AgentId, name: &'static str, detected: bool, installed: bool) -> AgentRow {
    let capability = match id {
        AgentId::Antigravity => Capability::PostEditWarning,
        _ => Capability::Full,
    };
    AgentRow {
        id,
        name,
        detected,
        installed,
        capability,
        has_note: matches!(id, AgentId::Codex | AgentId::Antigravity),
    }
}

fn agents() -> Vec<AgentRow> {
    vec![
        row(AgentId::Claude, "Claude Code", true, true),
        row(AgentId::Codex, "Codex CLI", true, false),
        row(AgentId::Antigravity, "Antigravity CLI", false, false),
        row(AgentId::Copilot, "Copilot CLI", true, true),
    ]
}

fn ko(snap: &Snapshot) -> MenuModel {
    build_menu(
        snap,
        &AppConfig::default(),
        &ui(),
        &agents(),
        None,
        NOW,
        Lang::Ko,
    )
}

fn submenu<'a>(model: &'a MenuModel, label: &str) -> &'a [MenuItem] {
    model
        .items
        .iter()
        .find_map(|i| match i {
            MenuItem::Submenu { label: l, items } if l == label => Some(items.as_slice()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("submenu {label} 없음: {:#?}", model.items))
}

fn action<'a>(items: &'a [MenuItem], want: &MenuId) -> (&'a str, bool) {
    items
        .iter()
        .find_map(|i| match i {
            MenuItem::Action { id, label, enabled } if id == want => {
                Some((label.as_str(), *enabled))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("action {want:?} 없음: {items:#?}"))
}

/// 행 종류를 짧은 이름으로(순서 비교용).
fn kind(item: &MenuItem) -> String {
    match item {
        MenuItem::Header(_) => "header".into(),
        MenuItem::Conflict { .. } => "conflict".into(),
        MenuItem::Session { .. } => "session".into(),
        MenuItem::Toggle { id, .. } | MenuItem::Action { id, .. } => format!("{id:?}"),
        MenuItem::Submenu { label, .. } => format!("submenu:{label}"),
        MenuItem::Separator => "-".into(),
    }
}

#[test]
fn menu_order_matches_spec() {
    let update = UpdateInfo {
        version: "0.2.0".into(),
        url: "https://github.com/junjuny0227/busypets/releases/tag/v0.2.0".into(),
    };
    let model = build_menu(
        &conflict_snapshot(),
        &AppConfig::default(),
        &ui(),
        &agents(),
        Some(&update),
        NOW,
        Lang::Ko,
    );
    let kinds: Vec<String> = model.items.iter().map(kind).collect();
    assert_eq!(
        kinds,
        [
            "conflict",
            "-",
            "session",
            "session",
            "-",
            "submenu:펫 종류",
            "submenu:펫 크기",
            "submenu:글자 크기",
            "submenu:에이전트 연결",
            "-",
            "HidePets",
            "Dnd30",
            "-",
            "NameTags",
            "ConflictWarnings",
            "LoginItem",
            "-",
            "OpenUpdate",
            "OpenSettings",
            "Quit",
        ]
    );
    let labels: Vec<&str> = model
        .items
        .iter()
        .filter_map(|i| match i {
            MenuItem::Toggle { label, .. } | MenuItem::Action { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        labels,
        [
            "펫 숨기기 (⌥⌘P)",
            "방해 금지 (30분)",
            "이름표 표시",
            "에이전트에게 충돌 경고 보내기",
            "로그인 시 실행",
            "새 버전 0.2.0 있음",
            "설정…",
            "종료",
        ]
    );

    // 펫 종류: v1은 slime 하나이고 체크되어 있다.
    let pets = submenu(&model, "펫 종류");
    assert_eq!(pets.len(), 1);
    assert!(matches!(
        &pets[0],
        MenuItem::Toggle { id: MenuId::PetType(p), checked: true, .. } if p == "slime"
    ));

    // 에이전트 연결: 연결부 순서, 기능 수준 문구, 마지막에 모든 연결 해제.
    let conn = submenu(&model, "에이전트 연결");
    let conn_labels: Vec<String> = conn
        .iter()
        .map(|i| match i {
            MenuItem::Action { label, .. } => label.clone(),
            other => kind(other),
        })
        .collect();
    assert_eq!(
        conn_labels,
        [
            "✓ Claude Code — 전체",
            "Codex CLI — 연결 안 됨",
            "Antigravity CLI — 설치 안 됨",
            "✓ Copilot CLI — 전체",
            "-",
            "모든 연결 해제",
        ]
    );
    assert!(action(conn, &MenuId::ConnectAgent(AgentId::Codex)).1);
    assert!(!action(conn, &MenuId::ConnectAgent(AgentId::Antigravity)).1);

    // 새 버전이 없으면 그 행도 없다.
    let plain = ko(&conflict_snapshot());
    assert!(!plain.items.iter().any(|i| kind(i) == "OpenUpdate"));
}

#[test]
fn post_edit_warning_capability_label() {
    let mut rows = agents();
    rows[2].detected = true;
    rows[2].installed = true;
    let model = build_menu(
        &Snapshot::default(),
        &AppConfig::default(),
        &ui(),
        &rows,
        None,
        NOW,
        Lang::Ko,
    );
    let conn = submenu(&model, "에이전트 연결");
    assert_eq!(
        action(conn, &MenuId::ConnectAgent(AgentId::Antigravity)).0,
        "✓ Antigravity CLI — 전체(경고는 수정 직후)"
    );
}

#[test]
fn conflict_card_text() {
    let model = ko(&conflict_snapshot());
    match &model.items[0] {
        MenuItem::Conflict { title, detail } => {
            assert_eq!(title, "api-server · auth.rs › verify_token()");
            assert_eq!(
                detail,
                "claude · feat-login ↔ codex · fix-session · 경고 보냄 · 3분 전"
            );
        }
        other => panic!("첫 행이 충돌 카드가 아님: {other:?}"),
    }
}

#[test]
fn waiting_detail_shows_elapsed() {
    let mut s = session(
        AgentId::Claude,
        "w",
        "api-server",
        "main",
        PetState::Waiting,
    );
    s.info.waiting_since_ms = Some(NOW - 42_000);
    s.info.color = 3;
    let mut building = session(AgentId::Codex, "b", "web", "main", PetState::Building);
    building.info.last_command = Some("cargo test".into());
    let mut hidden = session(AgentId::Copilot, "h", "x", "main", PetState::Idle);
    hidden.info.visible = false;
    let snap = Snapshot {
        sessions: vec![s, building, hidden],
        conflicts: vec![],
    };
    let sessions: Vec<(u8, String, String)> = ko(&snap)
        .items
        .iter()
        .filter_map(|i| match i {
            MenuItem::Session {
                color,
                text,
                detail,
                ..
            } => Some((*color, text.clone(), detail.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        sessions,
        [
            (
                3,
                "claude · api-server".to_string(),
                "승인 대기 · 0:42".to_string()
            ),
            (
                0,
                "codex · web".to_string(),
                "Building · cargo test".to_string()
            ),
        ]
    );
}

/// 확인 전 완료는 세부에 "확인 전"을 붙인다(스펙 6.3 "완료 확인").
#[test]
fn done_detail_says_unacknowledged() {
    let mut s = session(AgentId::Claude, "d", "api-server", "main", PetState::Done);
    s.info.done_since_ms = Some(NOW - 5_000);
    let snap = Snapshot {
        sessions: vec![s],
        conflicts: vec![],
    };
    assert_eq!(session_rows(&ko(&snap))[0].1, "완료 · 확인 전");
}

/// 보이는 세션 행의 (글, 세부).
fn session_rows(model: &MenuModel) -> Vec<(String, String)> {
    model
        .items
        .iter()
        .filter_map(|i| match i {
            MenuItem::Session { text, detail, .. } => Some((text.clone(), detail.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn session_row_drops_agent_suffix_from_tag() {
    // 같은 브랜치에 세션이 둘 이상이면 이름표 끝에 ` (에이전트 id)`가 붙는다. 행은 이미
    // `<에이전트 id> · `로 시작하므로 그 접미사는 빼야 한다(화면 확인 2026-12-16).
    let claude = session(
        AgentId::Claude,
        "a",
        "busypets › feat/app (claude)",
        "feat/app",
        PetState::Idle,
    );
    let mut codex = session(
        AgentId::Codex,
        "b",
        "busypets › feat/app (codex)",
        "feat/app",
        PetState::Building,
    );
    codex.info.last_command = Some("cargo test".into());
    // 접미사 꼴이 아닌 이름표(git이 아닌 폴더 이름)는 그대로 둔다.
    let folder = session(AgentId::Claude, "c", "notes (claude)", "", PetState::Idle);
    let snap = Snapshot {
        sessions: vec![claude, codex, folder],
        conflicts: vec![],
    };
    assert_eq!(
        session_rows(&ko(&snap)),
        [
            (
                "claude · busypets › feat/app".to_string(),
                "Idle".to_string()
            ),
            (
                "codex · busypets › feat/app".to_string(),
                "Building · cargo test".to_string()
            ),
            ("claude · notes (claude)".to_string(), "Idle".to_string()),
        ]
    );
}

#[test]
fn open_menu_defers_structural_change() {
    let mut w = session(
        AgentId::Claude,
        "w",
        "api-server",
        "main",
        PetState::Waiting,
    );
    w.info.waiting_since_ms = Some(NOW - 42_000);
    let one = Snapshot {
        sessions: vec![w.clone()],
        conflicts: vec![],
    };
    let shown = ko(&one);
    // 1초 뒤 세션이 하나 늘었다: 행 수가 바뀐다.
    let two = Snapshot {
        sessions: vec![
            w,
            session(AgentId::Codex, "n", "web", "main", PetState::Idle),
        ],
        conflicts: vec![],
    };
    let new = build_menu(
        &two,
        &AppConfig::default(),
        &ui(),
        &agents(),
        None,
        NOW + 1_000,
        Lang::Ko,
    );
    // 닫혀 있으면 다시 만든다.
    assert_eq!(plan(&shown, &new, false), MenuPlan::Rebuild);
    // 열려 있으면 다시 만들지 않는다(열린 메뉴가 닫힌다). 남아 있는 세션 행(승인 대기 시간)만
    // 제자리에서 고친다.
    match plan(&shown, &new, true) {
        MenuPlan::Defer(pairs) => assert_eq!(pairs, [(vec![0], vec![0])]),
        other => panic!("열린 메뉴를 바꾼다: {other:?}"),
    }
    let MenuItem::Session { detail, .. } = &new.items[0] else {
        panic!("첫 행이 세션이 아니다");
    };
    assert_eq!(detail, "승인 대기 · 0:43");
    // 구조가 같으면 열려 있어도 바뀐 행만 고친다.
    let later = ko(&Snapshot {
        sessions: vec![],
        conflicts: vec![],
    });
    assert_eq!(plan(&later, &later, true), MenuPlan::Patch(vec![]));
    // 열린 채 세션이 사라져도 미룬다. 체크가 바뀐 동작 행은 경로가 달라도 id로 찾아 고친다.
    let cfg = AppConfig {
        name_tags: false,
        ..AppConfig::default()
    };
    let gone = build_menu(
        &Snapshot::default(),
        &cfg,
        &ui(),
        &agents(),
        None,
        NOW,
        Lang::Ko,
    );
    let name_tags = |m: &MenuModel| {
        m.items
            .iter()
            .position(|i| {
                matches!(
                    i,
                    MenuItem::Toggle {
                        id: MenuId::NameTags,
                        ..
                    }
                )
            })
            .expect("이름표 행")
    };
    match plan(&shown, &gone, true) {
        MenuPlan::Defer(pairs) => {
            assert_eq!(pairs, [(vec![name_tags(&shown)], vec![name_tags(&gone)])])
        }
        other => panic!("열린 메뉴를 바꾼다: {other:?}"),
    }
}

#[test]
fn menubar_title_counts() {
    let mut snap = conflict_snapshot();
    for i in 0..5 {
        snap.sessions.push(session(
            AgentId::Claude,
            &format!("x{i}"),
            "t",
            "main",
            PetState::Idle,
        ));
    }
    assert_eq!(snap.sessions.len(), 7);
    assert_eq!(menubar_title(&snap), "7  ⚔ 1");
    snap.conflicts.clear();
    assert_eq!(menubar_title(&snap), "7");
}

#[test]
fn menu_reflects_installed_state_on_refresh() {
    let snap = Snapshot::default();
    let mut rows = agents();
    let before = build_menu(
        &snap,
        &AppConfig::default(),
        &ui(),
        &rows,
        None,
        NOW,
        Lang::Ko,
    );
    assert_eq!(
        action(
            submenu(&before, "에이전트 연결"),
            &MenuId::ConnectAgent(AgentId::Claude)
        )
        .0,
        "✓ Claude Code — 전체"
    );
    // 사용자가 설정 파일에서 hook을 지웠고, 5초마다 다시 부른 is_installed가 false를 돌려줬다.
    rows[0].installed = false;
    let after = build_menu(
        &snap,
        &AppConfig::default(),
        &ui(),
        &rows,
        None,
        NOW + 5_000,
        Lang::Ko,
    );
    let (label, enabled) = action(
        submenu(&after, "에이전트 연결"),
        &MenuId::ConnectAgent(AgentId::Claude),
    );
    assert_eq!(label, "Claude Code — 연결 안 됨");
    assert!(enabled);
    assert!(matches!(diff(&before, &after), MenuDiff::Patch(ref rows) if rows.len() == 1));
}

#[test]
fn cannot_connect_disables_connect() {
    let ui = UiState {
        can_connect: false,
        ..ui()
    };
    let model = build_menu(
        &Snapshot::default(),
        &AppConfig::default(),
        &ui,
        &agents(),
        None,
        NOW,
        Lang::Ko,
    );
    let conn = submenu(&model, "에이전트 연결");
    assert!(matches!(
        &conn[0],
        MenuItem::Header(h) if h == "응용 프로그램 폴더로 옮긴 뒤 다시 열어 주세요"
    ));
    let actions: Vec<bool> = conn
        .iter()
        .filter_map(|i| match i {
            MenuItem::Action { enabled, .. } => Some(*enabled),
            _ => None,
        })
        .collect();
    assert_eq!(actions.len(), 5);
    assert!(actions.iter().all(|e| !e), "{conn:#?}");
}

#[test]
fn menu_diff_only_text_changes_keeps_structure() {
    let mut s = session(
        AgentId::Claude,
        "w",
        "api-server",
        "main",
        PetState::Waiting,
    );
    s.info.waiting_since_ms = Some(NOW - 42_000);
    let snap = Snapshot {
        sessions: vec![s],
        conflicts: vec![],
    };
    let a = ko(&snap);
    let b = build_menu(
        &snap,
        &AppConfig::default(),
        &ui(),
        &agents(),
        None,
        NOW + 1_000,
        Lang::Ko,
    );
    match diff(&a, &b) {
        MenuDiff::Patch(rows) => assert_eq!(rows.len(), 1, "{rows:?}"),
        MenuDiff::Rebuild => panic!("행 수가 같은데 다시 만든다"),
    }
    assert!(matches!(diff(&a, &a), MenuDiff::Patch(ref r) if r.is_empty()));
    // 세션이 하나 늘면 행 수가 바뀌어 다시 만든다.
    assert!(matches!(
        diff(&a, &ko(&conflict_snapshot())),
        MenuDiff::Rebuild
    ));
}

#[test]
fn toggles_and_dnd_reflect_state() {
    let cfg = AppConfig {
        name_tags: false,
        dnd_until_ms: Some(NOW + 11 * 60_000 + 30_000),
        ..AppConfig::default()
    };
    let ui = UiState {
        hidden: true,
        login: LoginState::NeedsApproval,
        hotkey_ok: false,
        config_error: true,
        ..ui()
    };
    let model = build_menu(
        &Snapshot::default(),
        &cfg,
        &ui,
        &agents(),
        None,
        NOW,
        Lang::Ko,
    );
    assert!(matches!(
        &model.items[0],
        MenuItem::Header(h) if h == "설정 파일 오류 — 기본값 사용 중"
    ));
    let toggles: Vec<(MenuId, String, bool)> = model
        .items
        .iter()
        .filter_map(|i| match i {
            MenuItem::Toggle {
                id, label, checked, ..
            } => Some((id.clone(), label.clone(), *checked)),
            _ => None,
        })
        .collect();
    assert_eq!(
        toggles,
        [
            (MenuId::HidePets, "펫 숨기기".to_string(), true),
            (MenuId::Dnd30, "방해 금지 · 12분 남음".to_string(), true),
            (MenuId::NameTags, "이름표 표시".to_string(), false),
            (
                MenuId::ConflictWarnings,
                "에이전트에게 충돌 경고 보내기".to_string(),
                true
            ),
            (
                MenuId::LoginItem,
                tr(Msg::LoginItemNeedsApproval, Lang::Ko).to_string(),
                false
            ),
        ]
    );
}

/// 로그인 항목 체크 행의 `enabled`.
fn login_toggle_enabled(model: &MenuModel) -> bool {
    model
        .items
        .iter()
        .find_map(|i| match i {
            MenuItem::Toggle {
                id: MenuId::LoginItem,
                enabled,
                ..
            } => Some(*enabled),
            _ => None,
        })
        .expect("로그인 항목 행")
}

#[test]
fn login_toggle_disabled_outside_applications() {
    // 응용 프로그램 폴더 밖에서는 눌러도 아무것도 하지 않으므로 누를 수 없게 둔다(체크가 혼자 뒤집히지 않게).
    assert!(login_toggle_enabled(&ko(&Snapshot::default())));
    let outside = UiState {
        can_connect: false,
        login: LoginState::Off,
        ..ui()
    };
    let model = build_menu(
        &Snapshot::default(),
        &AppConfig::default(),
        &outside,
        &agents(),
        None,
        NOW,
        Lang::Ko,
    );
    assert!(!login_toggle_enabled(&model));
    // 다른 체크 행은 그대로 누를 수 있다.
    let mut all = Vec::new();
    collect_toggles(&model.items, &mut all);
    assert!(
        all.iter()
            .filter(|(id, _)| *id != MenuId::LoginItem)
            .all(|(_, enabled)| *enabled),
        "{all:?}"
    );
}

fn collect_toggles(items: &[MenuItem], out: &mut Vec<(MenuId, bool)>) {
    for i in items {
        match i {
            MenuItem::Toggle { id, enabled, .. } => out.push((id.clone(), *enabled)),
            MenuItem::Submenu { items, .. } => collect_toggles(items, out),
            _ => {}
        }
    }
}

#[test]
fn menu_ids_round_trip_through_keys() {
    let ids = [
        MenuId::PetType("slime".into()),
        MenuId::PetSize(SizeStep::Small),
        MenuId::PetSize(SizeStep::Large),
        MenuId::TextSize(SizeStep::Medium),
        MenuId::TextSize(SizeStep::Large),
        MenuId::ConnectAgent(AgentId::Antigravity),
        MenuId::DisconnectAll,
        MenuId::HidePets,
        MenuId::Dnd30,
        MenuId::NameTags,
        MenuId::ConflictWarnings,
        MenuId::LoginItem,
        MenuId::OpenSettings,
        MenuId::OpenUpdate,
        MenuId::Quit,
    ];
    for id in ids {
        assert_eq!(MenuId::from_key(&id.key()), Some(id.clone()), "{id:?}");
    }
    assert_eq!(MenuId::from_key("nope"), None);
    assert_eq!(MenuId::from_key("pet-size:huge"), None);
}

#[test]
fn english_strings_exist_for_every_korean_string() {
    for msg in Msg::ALL {
        let k = tr(msg, Lang::Ko);
        let e = tr(msg, Lang::En);
        assert!(!k.is_empty() && !e.is_empty(), "{msg:?}");
        // 자리표시자(`{name}`)가 두 언어에서 같아야 한다.
        assert_eq!(placeholders(k), placeholders(e), "{msg:?}");
        assert!(!e.chars().any(is_hangul), "영어 문구에 한글: {msg:?} {e}");
    }
    // 영어 메뉴도 같은 구조로 만들어진다.
    let en = build_menu(
        &conflict_snapshot(),
        &AppConfig::default(),
        &ui(),
        &agents(),
        None,
        NOW,
        Lang::En,
    );
    assert_eq!(en.items.len(), ko(&conflict_snapshot()).items.len());
    let mut texts = Vec::new();
    collect_text(&en.items, &mut texts);
    for t in texts {
        assert!(!t.chars().any(is_hangul), "영어 메뉴에 한글: {t}");
    }
}

#[test]
fn agent_notes_match_connectors() {
    for c in all_connectors() {
        let id = c.id();
        let has = c.post_install_note().is_some();
        assert_eq!(has, agent_note(id, Lang::Ko).is_some(), "{id}");
        assert_eq!(has, agent_note(id, Lang::En).is_some(), "{id}");
    }
    assert!(
        agent_note(AgentId::Codex, Lang::Ko)
            .unwrap()
            .contains("/hooks")
    );
}

#[test]
fn system_language_tag_picks_lang() {
    assert_eq!(Lang::from_tag("ko"), Lang::Ko);
    assert_eq!(Lang::from_tag("ko-KR"), Lang::Ko);
    assert_eq!(Lang::from_tag("en"), Lang::En);
    assert_eq!(Lang::from_tag("ja-JP"), Lang::En);
}

fn placeholders(s: &str) -> Vec<&str> {
    let mut out: Vec<&str> = s
        .split('{')
        .skip(1)
        .filter_map(|r| r.split_once('}').map(|(p, _)| p))
        .collect();
    out.sort();
    out
}

fn is_hangul(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{3131}'..='\u{318E}').contains(&c)
}

fn collect_text(items: &[MenuItem], out: &mut Vec<String>) {
    for i in items {
        match i {
            MenuItem::Header(t) => out.push(t.clone()),
            MenuItem::Conflict { title, detail }
            | MenuItem::Session {
                text: title,
                detail,
                ..
            } => {
                out.push(title.clone());
                out.push(detail.clone());
            }
            MenuItem::Toggle { label, .. } | MenuItem::Action { label, .. } => {
                out.push(label.clone())
            }
            MenuItem::Submenu { label, items } => {
                out.push(label.clone());
                collect_text(items, out);
            }
            MenuItem::Separator => {}
        }
    }
}

/// 하위 메뉴 안 체크 행의 (문구, 체크).
fn checks(items: &[MenuItem]) -> Vec<(String, bool)> {
    items
        .iter()
        .map(|i| match i {
            MenuItem::Toggle {
                label,
                checked,
                enabled: true,
                ..
            } => (label.clone(), *checked),
            other => panic!("체크 행이 아님: {other:?}"),
        })
        .collect()
}

#[test]
fn size_submenus_check_the_current_choice() {
    let cfg = AppConfig {
        pet_size: SizeStep::Large,
        text_size: SizeStep::Small,
        ..AppConfig::default()
    };
    let model = build_menu(
        &Snapshot::default(),
        &cfg,
        &ui(),
        &agents(),
        None,
        NOW,
        Lang::Ko,
    );
    assert_eq!(
        checks(submenu(&model, "펫 크기")),
        [
            ("작게".to_string(), false),
            ("보통".to_string(), false),
            ("크게".to_string(), true)
        ]
    );
    assert_eq!(
        checks(submenu(&model, "글자 크기")),
        [
            ("작게".to_string(), true),
            ("보통".to_string(), false),
            ("크게".to_string(), false)
        ]
    );
    let ids: Vec<MenuId> = submenu(&model, "펫 크기")
        .iter()
        .chain(submenu(&model, "글자 크기"))
        .map(|i| match i {
            MenuItem::Toggle { id, .. } => id.clone(),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(
        ids,
        [
            MenuId::PetSize(SizeStep::Small),
            MenuId::PetSize(SizeStep::Medium),
            MenuId::PetSize(SizeStep::Large),
            MenuId::TextSize(SizeStep::Small),
            MenuId::TextSize(SizeStep::Medium),
            MenuId::TextSize(SizeStep::Large),
        ]
    );
    let en = build_menu(
        &Snapshot::default(),
        &AppConfig::default(),
        &ui(),
        &agents(),
        None,
        NOW,
        Lang::En,
    );
    assert_eq!(
        checks(submenu(&en, "Pet size")),
        [
            ("Small".to_string(), false),
            ("Medium".to_string(), true),
            ("Large".to_string(), false)
        ]
    );
    assert_eq!(
        checks(submenu(&en, "Text size"))[1],
        ("Medium".to_string(), true)
    );
}

#[test]
fn size_change_patches_checks_in_place_even_when_open() {
    // 크기를 바꾸면 행 수가 같아 체크만 제자리에서 고친다(열린 메뉴도 다시 만들지 않는다).
    let before = build_menu(
        &Snapshot::default(),
        &AppConfig::default(),
        &ui(),
        &agents(),
        None,
        NOW,
        Lang::Ko,
    );
    let cfg = AppConfig {
        pet_size: SizeStep::Small,
        text_size: SizeStep::Large,
        ..AppConfig::default()
    };
    let after = build_menu(
        &Snapshot::default(),
        &cfg,
        &ui(),
        &agents(),
        None,
        NOW,
        Lang::Ko,
    );
    let at = |label: &str| {
        before
            .items
            .iter()
            .position(|i| matches!(i, MenuItem::Submenu { label: l, .. } if l == label))
            .unwrap()
    };
    let (p, t) = (at("펫 크기"), at("글자 크기"));
    let want = vec![vec![p, 0], vec![p, 1], vec![t, 1], vec![t, 2]];
    for open in [false, true] {
        assert_eq!(
            plan(&before, &after, open),
            MenuPlan::Patch(want.clone()),
            "open={open}"
        );
    }
}
