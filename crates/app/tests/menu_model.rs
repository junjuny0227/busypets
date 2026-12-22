//! 메뉴 구성(계획 4 Task 8). `build_menu`는 순수 함수라 화면 없이 시험한다.

use std::path::PathBuf;

use busypets::l10n::{Lang, Msg, agent_note, state_msg, tr};
use busypets::ui::menu_model::{
    MenuDiff, MenuId, MenuItem, MenuModel, MenuPlan, SESSION_TOOL_CHARS, UiState, UpdateInfo,
    build_menu, diff, menubar_title, plan, session_detail, session_text, state_label,
};
use pet_agents::all_connectors;
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{PetState, SessionInfo};
use pet_core::view::{SessionView, Snapshot};
use pet_core::warning::ConflictView;
use pet_engine::AppConfig;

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
        hidden: false,
        config_error: false,
        hotkey_ok: true,
        jump_hotkey_ok: true,
        checking_update: false,
    }
}

fn ko(snap: &Snapshot) -> MenuModel {
    build_menu(snap, &AppConfig::default(), &ui(), None, NOW, Lang::Ko)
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
        staged: None,
    };
    let model = build_menu(
        &conflict_snapshot(),
        &AppConfig::default(),
        &ui(),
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
            "JumpWaiting",
            "HidePets",
            "Dnd30",
            "-",
            "OpenUpdate",
            "CheckUpdate",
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
            "기다리는 에이전트로 가기 (⇧⌥⌘P)",
            "펫 숨기기 (⌥⌘P)",
            "방해 금지 (30분)",
            "새 버전 0.2.0 있음",
            "업데이트 확인",
            "설정…",
            "종료",
        ]
    );

    // 새 버전이 없으면 그 행도 없다.
    let plain = ko(&conflict_snapshot());
    assert!(!plain.items.iter().any(|i| kind(i) == "OpenUpdate"));
}

/// 받아서 검증까지 끝난 새 버전은 같은 자리에서 "설치 후 다시 시작"이 된다(계획 5 Task 4a).
#[test]
fn staged_update_offers_install_and_restart() {
    let update = UpdateInfo {
        version: "0.2.0".into(),
        url: "https://github.com/junjuny0227/busypets/releases/tag/v0.2.0".into(),
        staged: Some("/tmp/updates/0.2.0/unpacked/busypets.app".into()),
    };
    for (lang, label) in [
        (Lang::Ko, "새 버전 0.2.0 설치 후 다시 시작"),
        (Lang::En, "Install version 0.2.0 and restart"),
    ] {
        let model = build_menu(
            &conflict_snapshot(),
            &AppConfig::default(),
            &ui(),
            Some(&update),
            NOW,
            lang,
        );
        let kinds: Vec<String> = model.items.iter().map(kind).collect();
        assert!(kinds.contains(&"InstallUpdate".to_string()));
        assert!(!kinds.contains(&"OpenUpdate".to_string()));
        assert!(model.items.iter().any(
            |i| matches!(i, MenuItem::Action { id: MenuId::InstallUpdate, label: l, .. } if l == label)
        ));
    }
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
                "claude · api-server · main".to_string(),
                "승인 대기 · 0:42".to_string()
            ),
            (
                0,
                "codex · web · main".to_string(),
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
    let mut claude = session(
        AgentId::Claude,
        "a",
        "busypets › feat/app (claude)",
        "feat/app",
        PetState::Idle,
    );
    claude.repo = Some("busypets".into());
    let mut codex = session(
        AgentId::Codex,
        "b",
        "busypets › feat/app (codex)",
        "feat/app",
        PetState::Building,
    );
    codex.repo = Some("busypets".into());
    codex.info.last_command = Some("cargo test".into());
    // 접미사 꼴이 아닌 이름표(git이 아닌 폴더 이름)는 그대로 둔다.
    let mut folder = session(AgentId::Claude, "c", "notes (claude)", "", PetState::Idle);
    folder.repo = None;
    folder.branch = None;
    let snap = Snapshot {
        sessions: vec![claude, codex, folder],
        conflicts: vec![],
    };
    assert_eq!(
        session_rows(&ko(&snap)),
        [
            (
                "claude · busypets · feat/app".to_string(),
                "Idle".to_string()
            ),
            (
                "codex · busypets · feat/app".to_string(),
                "Building · cargo test".to_string()
            ),
            ("claude · notes (claude)".to_string(), "Idle".to_string()),
        ]
    );
}

/// 세션 행이 호버 말풍선 대신 상태와 마지막 도구·명령을 보인다(2026-12-17 사용자 결정).
#[test]
fn session_row_shows_state_and_last_tool() {
    let mut typing = session(AgentId::Claude, "t", "api-server", "main", PetState::Typing);
    typing.info.last_tool = Some("Bash".into());
    typing.info.last_command = Some("cargo test".into());
    assert_eq!(session_text(&typing), "claude · api-server · main");
    assert_eq!(
        session_detail(&typing, NOW, Lang::En),
        "Typing · Bash: cargo test"
    );
    // 도구만, 명령만.
    typing.info.last_command = None;
    assert_eq!(session_detail(&typing, NOW, Lang::En), "Typing · Bash");
    typing.info.last_tool = None;
    typing.info.last_command = Some("make".into());
    assert_eq!(session_detail(&typing, NOW, Lang::En), "Typing · make");
    // 긴 명령은 자르고(…), 줄바꿈은 공백으로 바꾼다.
    typing.info.last_tool = Some("Bash".into());
    typing.info.last_command = Some(format!("cargo test\n{}", "x".repeat(80)));
    let detail = session_detail(&typing, NOW, Lang::En);
    let tool = detail.strip_prefix("Typing · ").unwrap();
    assert_eq!(tool.chars().count(), SESSION_TOOL_CHARS);
    assert!(
        tool.starts_with("Bash: cargo test x") && tool.ends_with('…'),
        "{tool}"
    );
    // 승인 대기: 기다린 시간 뒤에 도구.
    let mut w = session(AgentId::Codex, "w", "web", "main", PetState::Waiting);
    w.info.waiting_since_ms = Some(NOW - 65_000);
    w.info.last_tool = Some("apply_patch".into());
    assert_eq!(
        session_detail(&w, NOW, Lang::Ko),
        "승인 대기 · 1:05 · apply_patch"
    );
    // 지휘 수와 충돌 단계는 상태 이름에 붙는다.
    let c = session(
        AgentId::Claude,
        "c",
        "x",
        "main",
        PetState::Conducting { n: 3 },
    );
    assert_eq!(session_detail(&c, NOW, Lang::En), "Conducting (3)");
    // git이 아니면 이름표만, detached HEAD는 `(detached)`.
    let mut plain = session(AgentId::Copilot, "p", "notes", "", PetState::Idle);
    plain.repo = None;
    plain.branch = None;
    assert_eq!(session_text(&plain), "copilot · notes");
    let mut detached = session(AgentId::Claude, "d", "api-server", "", PetState::Idle);
    detached.branch = None;
    assert_eq!(session_text(&detached), "claude · api-server · (detached)");
}

#[test]
fn state_label_uses_state_wording() {
    for lang in [Lang::Ko, Lang::En] {
        for st in [
            PetState::Idle,
            PetState::Thinking,
            PetState::Typing,
            PetState::Building,
            PetState::Juggling,
            PetState::Waiting,
            PetState::Done,
            PetState::Error,
        ] {
            assert_eq!(state_label(st, lang), tr(state_msg(st), lang), "{st:?}");
        }
    }
    assert_eq!(state_label(PetState::Waiting, Lang::Ko), "승인 대기");
    assert_eq!(
        state_label(PetState::Conducting { n: 3 }, Lang::En),
        "Conducting (3)"
    );
    assert_eq!(
        state_label(PetState::Conflict { level: 2 }, Lang::Ko),
        "충돌 (2단계)"
    );
    assert_eq!(
        state_label(PetState::Conflict { level: 2 }, Lang::En),
        "Conflict (level 2)"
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
        dnd_until_ms: Some(NOW + 60_000),
        ..AppConfig::default()
    };
    let gone = build_menu(&Snapshot::default(), &cfg, &ui(), None, NOW, Lang::Ko);
    let row = |m: &MenuModel, want: MenuId| {
        let at = m.items.iter().position(|i| match i {
            MenuItem::Toggle { id, .. } | MenuItem::Action { id, .. } => *id == want,
            _ => false,
        });
        vec![at.expect("동작 행")]
    };
    let pair = |id: MenuId| (row(&shown, id.clone()), row(&gone, id));
    match plan(&shown, &gone, true) {
        // 기다리는 세션이 사라졌으니 "기다리는 에이전트로 가기"도 누를 수 없게 바뀐다.
        MenuPlan::Defer(pairs) => {
            assert_eq!(pairs, [pair(MenuId::JumpWaiting), pair(MenuId::Dnd30)]);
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
        hotkey_ok: false,
        jump_hotkey_ok: false,
        checking_update: false,
        config_error: true,
    };
    let model = build_menu(&Snapshot::default(), &cfg, &ui, None, NOW, Lang::Ko);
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
        ]
    );
}

/// "기다리는 에이전트로 가기"는 갈 곳이 있을 때만 누를 수 있고, 등록된 단축키만 보인다.
#[test]
fn jump_row_follows_waiting_sessions() {
    let row = |snap: &Snapshot, jump_hotkey_ok| {
        let ui = UiState {
            jump_hotkey_ok,
            ..ui()
        };
        build_menu(snap, &AppConfig::default(), &ui, None, NOW, Lang::Ko)
            .items
            .into_iter()
            .find_map(|i| match i {
                MenuItem::Action {
                    id: MenuId::JumpWaiting,
                    label,
                    enabled,
                } => Some((label, enabled)),
                _ => None,
            })
            .unwrap()
    };
    let mut snap = conflict_snapshot();
    let hotkey = "기다리는 에이전트로 가기 (⇧⌥⌘P)".to_string();
    assert_eq!(row(&snap, true), (hotkey.clone(), false));
    snap.sessions[0].info.waiting_since_ms = Some(NOW);
    assert_eq!(row(&snap, true), (hotkey, true));
    assert_eq!(
        row(&snap, false),
        ("기다리는 에이전트로 가기".to_string(), true)
    );
}

/// "업데이트 확인"은 확인하는 동안 누를 수 없고, 설치할 새 버전이 준비되면 "설치 후 다시 시작"에 자리를 내준다.
#[test]
fn check_update_row_shows_progress_and_gives_way_to_install() {
    let row = |checking_update, update: Option<&UpdateInfo>| {
        let ui = UiState {
            checking_update,
            ..ui()
        };
        let cfg = AppConfig::default();
        build_menu(&Snapshot::default(), &cfg, &ui, update, NOW, Lang::Ko)
            .items
            .into_iter()
            .find_map(|i| match i {
                MenuItem::Action {
                    id: MenuId::CheckUpdate,
                    label,
                    enabled,
                } => Some((label, enabled)),
                _ => None,
            })
    };
    assert_eq!(row(false, None), Some(("업데이트 확인".into(), true)));
    assert_eq!(row(true, None), Some(("업데이트 확인 중…".into(), false)));
    let ready = UpdateInfo {
        version: "0.3.0".into(),
        url: "u".into(),
        staged: Some("/tmp/busypets.app".into()),
    };
    assert_eq!(row(false, Some(&ready)), None);
}

#[test]
fn menu_ids_round_trip_through_keys() {
    let ids = [
        MenuId::JumpWaiting,
        MenuId::HidePets,
        MenuId::Dnd30,
        MenuId::OpenSettings,
        MenuId::OpenUpdate,
        MenuId::CheckUpdate,
        MenuId::InstallUpdate,
        MenuId::Quit,
    ];
    for id in ids {
        assert_eq!(MenuId::from_key(&id.key()), Some(id.clone()), "{id:?}");
    }
    assert_eq!(MenuId::from_key("nope"), None);
    // 설정 창으로 옮긴 행의 옛 id는 더 받지 않는다.
    for old in [
        "pet:slime",
        "pet-size:small",
        "connect:codex",
        "name-tags",
        "login-item",
    ] {
        assert_eq!(MenuId::from_key(old), None, "{old}");
    }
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

/// 설정 창으로 옮긴 항목(2026-12-16 사용자 결정)은 메뉴에 없고, 자주 쓰는 항목만 남는다.
#[test]
fn moved_items_are_not_in_the_menu() {
    let update = UpdateInfo {
        version: "0.2.0".into(),
        url: "https://github.com/junjuny0227/busypets/releases/tag/v0.2.0".into(),
        staged: None,
    };
    let model = build_menu(
        &conflict_snapshot(),
        &AppConfig::default(),
        &ui(),
        Some(&update),
        NOW,
        Lang::Ko,
    );
    let mut texts = Vec::new();
    collect_text(&model.items, &mut texts);
    for moved in [
        Msg::PetType,
        Msg::PetSize,
        Msg::TextSize,
        Msg::DisconnectAll,
        Msg::NameTags,
        Msg::ConflictWarnings,
        Msg::LoginItem,
    ] {
        let label = tr(moved, Lang::Ko);
        assert!(!texts.iter().any(|t| t == label), "{label} 행이 남음");
    }
    assert!(
        !model
            .items
            .iter()
            .any(|i| matches!(i, MenuItem::Submenu { .. })),
        "하위 메뉴가 남음"
    );
    // 남는 행: 세션, 펫 숨기기, 방해 금지, 새 버전, 설정…, 종료.
    for kept in [
        "펫 숨기기 (⌥⌘P)",
        "방해 금지 (30분)",
        "새 버전 0.2.0 있음",
        "설정…",
        "종료",
    ] {
        assert!(texts.iter().any(|t| t == kept), "{kept} 행이 없음");
    }
    assert_eq!(
        model
            .items
            .iter()
            .filter(|i| matches!(i, MenuItem::Session { .. }))
            .count(),
        2
    );
}
