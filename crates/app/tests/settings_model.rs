//! 설정 창 모델(2026-12-16 사용자 결정: "설정…"은 설정 창을 연다). `settings_view`와 `apply`는 순수
//! 함수라 화면 없이 시험한다.

use busypets::l10n::Lang;
use busypets::ui::menu_model::{AgentRow, LoginState};
use busypets::ui::settings_model::{
    AgentLine, Applied, ListField, SettingsAction, SettingsUi, SettingsView, apply,
    list_error_text, settings_view,
};
use pet_agents::Capability;
use pet_core::classify::DEFAULT_BUILD_PATTERNS;
use pet_core::conflict::DEFAULT_IGNORE;
use pet_core::event::AgentId;
use pet_engine::{AppConfig, SizeStep};

fn ui() -> SettingsUi {
    SettingsUi {
        can_connect: true,
        login: LoginState::On,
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

fn ko(cfg: &AppConfig) -> SettingsView {
    settings_view(cfg, &ui(), &agents(), Lang::Ko)
}

fn config(applied: Applied) -> AppConfig {
    match applied {
        Applied::Config(cfg) => cfg,
        other => panic!("설정이 바뀌지 않음: {other:?}"),
    }
}

#[test]
fn general_values_come_from_config() {
    let cfg = AppConfig {
        name_tags: false,
        conflict_warnings: true,
        update_check: false,
        pet_size: SizeStep::Large,
        text_size: SizeStep::Small,
        ..AppConfig::default()
    };
    let v = ko(&cfg);
    assert_eq!(v.pet, "slime");
    let names: Vec<(&str, &str)> = v
        .pet_options
        .iter()
        .map(|(id, l)| (id.as_str(), l.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("slime", "슬라임"),
            ("cat", "고양이"),
            ("dog", "강아지"),
            ("hello-kitty", "헬로키티"),
            ("kuromi", "쿠로미"),
        ]
    );
    assert_eq!(v.pet_size, SizeStep::Large);
    assert_eq!(v.text_size, SizeStep::Small);
    assert!(!v.name_tags);
    assert!(v.conflict_warnings);
    assert!(!v.update_check);
    assert!(v.login_on);
    assert!(v.login_enabled);
    assert_eq!(v.login_note, None);
}

#[test]
fn login_row_follows_state_and_place() {
    let approval = settings_view(
        &AppConfig::default(),
        &SettingsUi {
            can_connect: true,
            login: LoginState::NeedsApproval,
        },
        &agents(),
        Lang::Ko,
    );
    assert!(!approval.login_on);
    assert_eq!(
        approval.login_note.as_deref(),
        Some("시스템 설정 › 일반 › 로그인 항목에서 허용해 주세요")
    );
    // 응용 프로그램 폴더 밖에서는 로그인 항목을 등록하지 않으므로 누를 수 없다.
    let outside = settings_view(
        &AppConfig::default(),
        &SettingsUi {
            can_connect: false,
            login: LoginState::Off,
        },
        &agents(),
        Lang::Ko,
    );
    assert!(!outside.login_enabled);
}

#[test]
fn agent_rows_show_state_capability_and_button() {
    let v = ko(&AppConfig::default());
    assert_eq!(
        v.agents,
        [
            AgentLine {
                id: AgentId::Claude,
                name: "Claude Code".into(),
                status: "연결됨 · 전체".into(),
                button: "연결 해제".into(),
                enabled: true,
            },
            AgentLine {
                id: AgentId::Codex,
                name: "Codex CLI".into(),
                status: "연결 안 됨 · 전체".into(),
                button: "연결".into(),
                enabled: true,
            },
            AgentLine {
                id: AgentId::Antigravity,
                name: "Antigravity CLI".into(),
                status: "설치 안 됨 · 전체(경고는 수정 직후)".into(),
                button: "연결".into(),
                enabled: false,
            },
            AgentLine {
                id: AgentId::Copilot,
                name: "Copilot CLI".into(),
                status: "연결됨 · 전체".into(),
                button: "연결 해제".into(),
                enabled: true,
            },
        ]
    );
    assert!(v.disconnect_all_enabled);
    assert_eq!(v.move_hint, None);
}

/// 사용자가 에이전트 설정 파일에서 hook을 지우면, 창을 열 때(또는 탭을 바꿀 때) 다시 읽은
/// `is_installed`로 "연결 안 됨"이 된다(Review Focus, 전에는 메뉴 하위 메뉴가 맡았다).
#[test]
fn menu_reflects_installed_state_on_refresh() {
    let mut rows = agents();
    rows[0].installed = false;
    let v = settings_view(&AppConfig::default(), &ui(), &rows, Lang::Ko);
    assert_eq!(v.agents[0].status, "연결 안 됨 · 전체");
    assert_eq!(v.agents[0].button, "연결");
    assert!(v.agents[0].enabled);
}

#[test]
fn cannot_connect_disables_connect() {
    let v = settings_view(
        &AppConfig::default(),
        &SettingsUi {
            can_connect: false,
            login: LoginState::Off,
        },
        &agents(),
        Lang::Ko,
    );
    assert_eq!(
        v.move_hint.as_deref(),
        Some("응용 프로그램 폴더로 옮긴 뒤 다시 열어 주세요")
    );
    assert!(v.agents.iter().all(|a| !a.enabled), "{:?}", v.agents);
    assert!(!v.disconnect_all_enabled);
    // 연결된 에이전트가 없으면 모든 연결 해제도 누를 수 없다.
    let none: Vec<AgentRow> = agents()
        .into_iter()
        .map(|mut r| {
            r.installed = false;
            r
        })
        .collect();
    assert!(!settings_view(&AppConfig::default(), &ui(), &none, Lang::Ko).disconnect_all_enabled);
}

/// 동작과 바뀐 설정이 맞는지 보는 검사.
type Check = Box<dyn Fn(&AppConfig) -> bool>;

#[test]
fn each_action_updates_its_key() {
    let base = AppConfig::default();
    let cases: Vec<(SettingsAction, Check)> = vec![
        (
            SettingsAction::PetSize(SizeStep::Small),
            Box::new(|c| c.pet_size == SizeStep::Small),
        ),
        (
            SettingsAction::TextSize(SizeStep::Large),
            Box::new(|c| c.text_size == SizeStep::Large),
        ),
        (SettingsAction::NameTags(false), Box::new(|c| !c.name_tags)),
        (
            SettingsAction::ConflictWarnings(false),
            Box::new(|c| !c.conflict_warnings),
        ),
        (
            SettingsAction::UpdateCheck(false),
            Box::new(|c| !c.update_check),
        ),
    ];
    for (action, check) in cases {
        let new = config(apply(&base, &action));
        assert!(check(&new), "{action:?}");
        // 그 키만 바뀐다.
        let mut back = new.clone();
        back.pet_size = base.pet_size;
        back.text_size = base.text_size;
        back.name_tags = base.name_tags;
        back.conflict_warnings = base.conflict_warnings;
        back.update_check = base.update_check;
        assert_eq!(back, base, "{action:?}");
    }
    // 이미 그 값이면 저장하지 않는다.
    assert_eq!(
        apply(&base, &SettingsAction::NameTags(true)),
        Applied::Unchanged
    );
    assert_eq!(
        apply(&base, &SettingsAction::PetType("slime".into())),
        Applied::Unchanged
    );
    // 모르는 펫 종류는 받지 않는다.
    assert_eq!(
        apply(&base, &SettingsAction::PetType("../x".into())),
        Applied::Unchanged
    );
}

#[test]
fn non_config_actions_are_external() {
    let base = AppConfig::default();
    for action in [
        SettingsAction::LoginItem(false),
        SettingsAction::ToggleAgent(AgentId::Codex),
        SettingsAction::DisconnectAll,
        SettingsAction::OpenConfigFile,
        SettingsAction::Refresh,
    ] {
        assert_eq!(apply(&base, &action), Applied::External, "{action:?}");
    }
}

#[test]
fn lists_show_effective_values() {
    let v = ko(&AppConfig::default());
    assert_eq!(v.build_text, DEFAULT_BUILD_PATTERNS.join("\n"));
    assert!(v.build_default);
    assert_eq!(v.ignore_text, DEFAULT_IGNORE.join("\n"));
    assert!(v.ignore_default);
    let cfg = AppConfig {
        build_patterns: Some(vec!["just build".into(), "nox".into()]),
        ignore: Some(vec!["*.snap".into()]),
        ..AppConfig::default()
    };
    let v = ko(&cfg);
    assert_eq!(v.build_text, "just build\nnox");
    assert!(!v.build_default);
    assert_eq!(v.ignore_text, "*.snap");
    assert!(!v.ignore_default);
}

#[test]
fn list_text_saves_one_entry_per_line() {
    let base = AppConfig::default();
    let new = config(apply(
        &base,
        &SettingsAction::SetList(
            ListField::BuildPatterns,
            "  just (build|test)\n\nnox  \n".into(),
        ),
    ));
    assert_eq!(
        new.build_patterns,
        Some(vec!["just (build|test)".to_string(), "nox".to_string()])
    );
    let new = config(apply(
        &base,
        &SettingsAction::SetList(ListField::Ignore, "*.snap\ndist/**".into()),
    ));
    assert_eq!(
        new.ignore,
        Some(vec!["*.snap".to_string(), "dist/**".to_string()])
    );
}

#[test]
fn empty_or_default_text_means_default() {
    let cfg = AppConfig {
        build_patterns: Some(vec!["nox".into()]),
        ignore: Some(vec!["*.snap".into()]),
        ..AppConfig::default()
    };
    let new = config(apply(
        &cfg,
        &SettingsAction::SetList(ListField::BuildPatterns, " \n\n".into()),
    ));
    assert_eq!(new.build_patterns, None);
    // 기본값과 같은 목록이면 기본값을 따르도록 키를 지운다.
    let new = config(apply(
        &cfg,
        &SettingsAction::SetList(ListField::Ignore, DEFAULT_IGNORE.join("\n")),
    ));
    assert_eq!(new.ignore, None);
    // 보이는 글이 그대로면 저장하지 않는다.
    assert_eq!(
        apply(
            &AppConfig::default(),
            &SettingsAction::SetList(ListField::BuildPatterns, DEFAULT_BUILD_PATTERNS.join("\n")),
        ),
        Applied::Unchanged
    );
}

#[test]
fn reset_button_restores_defaults() {
    let cfg = AppConfig {
        build_patterns: Some(vec!["nox".into()]),
        ignore: Some(vec!["*.snap".into()]),
        ..AppConfig::default()
    };
    let new = config(apply(
        &cfg,
        &SettingsAction::ResetList(ListField::BuildPatterns),
    ));
    assert_eq!(new.build_patterns, None);
    assert_eq!(new.ignore, cfg.ignore);
    let new = config(apply(&cfg, &SettingsAction::ResetList(ListField::Ignore)));
    assert_eq!(new.ignore, None);
    assert_eq!(
        apply(
            &AppConfig::default(),
            &SettingsAction::ResetList(ListField::Ignore)
        ),
        Applied::Unchanged
    );
}

#[test]
fn invalid_regex_lines_are_reported_and_not_saved() {
    let cfg = AppConfig {
        build_patterns: Some(vec!["nox".into()]),
        ..AppConfig::default()
    };
    let applied = apply(
        &cfg,
        &SettingsAction::SetList(
            ListField::BuildPatterns,
            "just build\ncargo (build\n\nmake[".into(),
        ),
    );
    let Applied::Invalid(ListField::BuildPatterns, errors) = applied else {
        panic!("틀린 정규식을 받았다: {applied:?}");
    };
    let lines: Vec<(usize, &str)> = errors.iter().map(|e| (e.line, e.text.as_str())).collect();
    assert_eq!(lines, [(2, "cargo (build"), (4, "make[")]);
    assert!(errors.iter().all(|e| !e.message.is_empty()));
    let text = list_error_text(&errors, Lang::Ko);
    assert!(text.starts_with("2번째 줄 `cargo (build`: "), "{text}");
    assert!(text.contains("4번째 줄 `make[`"), "{text}");
    assert!(
        !list_error_text(&errors, Lang::En)
            .chars()
            .any(|c| ('가'..='힣').contains(&c))
    );
}

#[test]
fn ignore_list_is_glob_not_regex() {
    // 충돌 무시 목록은 glob이다(엔진 `IgnoreRules`). 정규식으로 틀린 글자도 그대로 저장한다.
    let new = config(apply(
        &AppConfig::default(),
        &SettingsAction::SetList(ListField::Ignore, "gen/[".into()),
    ));
    assert_eq!(new.ignore, Some(vec!["gen/[".to_string()]));
}

#[test]
fn english_view_has_no_hangul() {
    let v = settings_view(
        &AppConfig::default(),
        &SettingsUi {
            can_connect: false,
            login: LoginState::NeedsApproval,
        },
        &agents(),
        Lang::En,
    );
    let mut texts = vec![v.move_hint.clone().unwrap(), v.login_note.clone().unwrap()];
    for a in &v.agents {
        texts.push(a.status.clone());
        texts.push(a.button.clone());
    }
    texts.extend(v.pet_options.iter().map(|(_, l)| l.clone()));
    for t in texts {
        assert!(!t.chars().any(|c| ('가'..='힣').contains(&c)), "{t}");
    }
}

#[test]
fn pet_list_has_english_names_and_switches_pet() {
    let v = settings_view(&AppConfig::default(), &ui(), &agents(), Lang::En);
    let labels: Vec<&str> = v.pet_options.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(labels, ["Slime", "Cat", "Dog", "Hello Kitty", "Kuromi"]);
    let base = AppConfig::default();
    for pet in ["cat", "dog", "hello-kitty", "kuromi", "slime"] {
        let from = if pet == "slime" {
            config(apply(&base, &SettingsAction::PetType("cat".into())))
        } else {
            base.clone()
        };
        let new = config(apply(&from, &SettingsAction::PetType(pet.into())));
        assert_eq!(new.pet, pet);
    }
}

/// 목록의 펫마다 `assets/pets/<id>/`에 17개 상태 시트가 모두 있고 읽힌다.
#[test]
fn every_listed_pet_has_a_full_pack() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/pets");
    for pet in busypets::ui::menu_model::PET_TYPES {
        let pack =
            pet_render::load_pack(&assets.join(pet)).unwrap_or_else(|e| panic!("{pet}: {e}"));
        assert_eq!(pack.id, pet);
        assert_eq!(pack.sheets.len(), 17, "{pet}");
        assert_eq!(pack.agent_palettes.len(), 8, "{pet}");
    }
}
