//! 설정 창 모델(2026-12-16 사용자 결정: "설정…"은 설정 창을 연다). `settings_view`와 `apply`는 순수
//! 함수라 화면 없이 시험한다.

use busypets::l10n::Lang;
use busypets::ui::menu_model::{AgentRow, LoginState};
use busypets::ui::settings_model::{
    AgentLine, Applied, LineError, ListErrors, ListField, PETS, Popup, SettingsAction, SettingsUi,
    SettingsView, UserPet, apply, is_pet_id, list_error_text, list_needs_refill, pet_label,
    settings_view, user_pets,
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
        list_errors: ListErrors::default(),
        user_pets: Vec::new(),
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
            ("axolotl", "우파루파"),
            ("redpanda", "레서판다"),
            ("penguin", "목도리 펭귄"),
            ("dragon", "꼬마 용")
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

/// 소리 알림은 기본으로 꺼져 있고(놀라지 않게) 설정 파일에 남는다.
#[test]
fn sounds_are_off_by_default_and_saved() {
    assert!(!ko(&AppConfig::default()).sounds);
    let on = config(apply(&AppConfig::default(), &SettingsAction::Sounds(true)));
    assert!(ko(&on).sounds);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    pet_engine::save_config(&path, &on).unwrap();
    assert!(pet_engine::load_config(&path).sounds);
}

/// 이름표에 브랜치 표시(2026-12-17 사용자 결정): 기본은 켜짐, 이름표를 끄면 누를 수 없다(값은 남는다).
#[test]
fn tag_branch_follows_name_tags() {
    let on = ko(&AppConfig::default());
    assert!(on.tag_branch && on.tag_branch_enabled);
    let off = ko(&AppConfig {
        name_tags: false,
        ..AppConfig::default()
    });
    assert!(off.tag_branch && !off.tag_branch_enabled);
    let no_branch = ko(&AppConfig {
        tag_branch: false,
        ..AppConfig::default()
    });
    assert!(!no_branch.tag_branch && no_branch.tag_branch_enabled);
    // 이름표 끄기와 브랜치 끄기는 서로를 바꾸지 않는다.
    let cfg = config(apply(
        &AppConfig::default(),
        &SettingsAction::NameTags(false),
    ));
    assert!(cfg.tag_branch);
    let cfg = config(apply(&cfg, &SettingsAction::TagBranch(false)));
    assert!(!cfg.name_tags && !cfg.tag_branch);
}

#[test]
fn login_row_follows_state_and_place() {
    let approval = settings_view(
        &AppConfig::default(),
        &SettingsUi {
            can_connect: true,
            login: LoginState::NeedsApproval,
            list_errors: ListErrors::default(),
            user_pets: Vec::new(),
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
            list_errors: ListErrors::default(),
            user_pets: Vec::new(),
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
            list_errors: ListErrors::default(),
            user_pets: Vec::new(),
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
            SettingsAction::TagBranch(false),
            Box::new(|c| !c.tag_branch),
        ),
        (
            SettingsAction::ConflictWarnings(false),
            Box::new(|c| !c.conflict_warnings),
        ),
        (SettingsAction::Sounds(true), Box::new(|c| c.sounds)),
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
        back.tag_branch = base.tag_branch;
        back.conflict_warnings = base.conflict_warnings;
        back.sounds = base.sounds;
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
            list_errors: ListErrors::default(),
            user_pets: Vec::new(),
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
    assert_eq!(
        labels,
        ["Slime", "Axolotl", "Red Panda", "Penguin", "Dragon"]
    );
    let base = AppConfig::default();
    for pet in ["my-pet", "other-pet", "slime"] {
        let from = if pet == "slime" {
            config(apply(&base, &SettingsAction::PetType("my-pet".into())))
        } else {
            base.clone()
        };
        let new = config(apply(&from, &SettingsAction::PetType(pet.into())));
        assert_eq!(new.pet, pet);
    }
}

/// 목록의 펫마다 `assets/pets/<id>/`에 필수 상태 17개의 시트가 모두 있고 읽힌다(선택 상태 `held`는 있어도
/// 없어도 된다).
#[test]
fn every_listed_pet_has_a_full_pack() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/pets");
    for pet in PETS.iter().map(|p| p.id) {
        let pack =
            pet_render::load_pack(&assets.join(pet)).unwrap_or_else(|e| panic!("{pet}: {e}"));
        assert_eq!(pack.id, pet);
        for a in pet_render::PetAnim::ALL {
            let optional = pet_render::PetAnim::OPTIONAL.iter().any(|(o, _)| *o == a);
            assert!(optional || pack.sheets.contains_key(&a), "{pet} {a:?}");
        }
        assert_eq!(pack.agent_palettes.len(), 8, "{pet}");
    }
}

/// 펫 목록은 `PETS` 한 곳에서 오고, `assets/pets/`의 팩 폴더와 같다(새 팩을 더하면 목록에도 더한다).
#[test]
fn pet_catalog_matches_asset_folders() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/pets");
    let mut folders: Vec<String> = std::fs::read_dir(&assets)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("pet.toml").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    let mut ids: Vec<String> = PETS.iter().map(|p| p.id.to_string()).collect();
    ids.sort();
    assert_eq!(ids, folders);
    let v = ko(&AppConfig::default());
    let view_ids: Vec<&str> = v.pet_options.iter().map(|(id, _)| id.as_str()).collect();
    let catalog: Vec<&str> = PETS.iter().map(|p| p.id).collect();
    assert_eq!(view_ids, catalog);
    assert_eq!(pet_label("slime", Lang::Ko), "슬라임");
    assert_eq!(pet_label("custom", Lang::En), "custom");
}

/// 팝업 순번 ↔ 동작은 창이 아니라 화면 값(`SettingsView`)이 정한다(다른 OS의 창도 같은 것을 쓴다).
#[test]
fn popups_map_index_through_view_options() {
    let cfg = AppConfig {
        pet: "other-pet".into(),
        pet_size: SizeStep::Small,
        text_size: SizeStep::Large,
        ..AppConfig::default()
    };
    // 팝업 에 사용자 펫 둘을 더한다.
    let with_user_pets = SettingsUi {
        user_pets: vec![
            UserPet {
                id: "my-pet".into(),
                name: "My Pet".into(),
            },
            UserPet {
                id: "other-pet".into(),
                name: "Other Pet".into(),
            },
        ],
        ..ui()
    };
    let v = settings_view(&cfg, &with_user_pets, &agents(), Lang::Ko);
    let sizes: Vec<(SizeStep, &str)> = v
        .size_options
        .iter()
        .map(|(k, l)| (*k, l.as_str()))
        .collect();
    assert_eq!(
        sizes,
        [
            (SizeStep::Small, "작게"),
            (SizeStep::Medium, "보통"),
            (SizeStep::Large, "크게")
        ]
    );
    assert_eq!(
        v.popup_items(Popup::Pet),
        [
            "슬라임",
            "우파루파",
            "레서판다",
            "목도리 펭귄",
            "꼬마 용",
            "My Pet",
            "Other Pet"
        ]
    );
    assert_eq!(v.popup_items(Popup::TextSize), ["작게", "보통", "크게"]);
    assert_eq!(v.popup_index(Popup::Pet), Some(6));
    assert_eq!(v.popup_index(Popup::PetSize), Some(0));
    assert_eq!(v.popup_index(Popup::TextSize), Some(2));
    assert_eq!(
        v.popup_action(Popup::Pet, 5),
        Some(SettingsAction::PetType("my-pet".into()))
    );
    assert_eq!(
        v.popup_action(Popup::PetSize, 1),
        Some(SettingsAction::PetSize(SizeStep::Medium))
    );
    assert_eq!(
        v.popup_action(Popup::TextSize, 0),
        Some(SettingsAction::TextSize(SizeStep::Small))
    );
    assert_eq!(v.popup_action(Popup::Pet, 7), None);
    // 목록에 없는 펫(손으로 고친 설정)은 고른 줄이 없다.
    let odd = ko(&AppConfig {
        pet: "custom".into(),
        ..AppConfig::default()
    });
    assert_eq!(odd.popup_index(Popup::Pet), None);
}

/// 목록 칸 글을 설정 값으로 다시 채우는 규칙: 고치는 중이 아니고, 마지막으로 채운 글과 설정 값이 다를 때만.
#[test]
fn list_refill_rule() {
    assert!(list_needs_refill(None, "a", false), "first fill");
    assert!(
        !list_needs_refill(Some("a"), "a", false),
        "user's text stays"
    );
    assert!(list_needs_refill(Some("a"), "b", false), "config changed");
    assert!(
        !list_needs_refill(Some("a"), "b", true),
        "never while editing"
    );
    assert!(!list_needs_refill(None, "a", true));
}

fn bad_line() -> Vec<LineError> {
    vec![LineError {
        line: 1,
        text: "make[".into(),
        message: "unclosed character class".into(),
    }]
}

/// 목록 오류는 화면 값에 들어가고(창이 따로 들고 있지 않는다), 그 칸을 저장하거나 되돌리거나 설정 값이
/// 바뀌면 지워진다.
#[test]
fn list_errors_live_in_view_and_clear_on_change() {
    let base = AppConfig::default();
    let mut errors = ListErrors::default();
    let bad = SettingsAction::SetList(ListField::BuildPatterns, "make[".into());
    errors.record(&bad, &apply(&base, &bad));
    let view = settings_view(
        &base,
        &SettingsUi {
            can_connect: true,
            login: LoginState::Off,
            list_errors: errors.clone(),
            user_pets: Vec::new(),
        },
        &agents(),
        Lang::Ko,
    );
    let Applied::Invalid(_, lines) = apply(&base, &bad) else {
        panic!("틀린 정규식을 받았다");
    };
    assert_eq!(view.build_error, Some(list_error_text(&lines, Lang::Ko)));
    assert_eq!(view.ignore_error, None);
    // 다른 칸·다른 동작은 오류를 그대로 둔다.
    let other = SettingsAction::NameTags(false);
    errors.record(&other, &apply(&base, &other));
    let ign = SettingsAction::SetList(ListField::Ignore, "*.snap".into());
    errors.record(&ign, &apply(&base, &ign));
    assert!(errors.get(ListField::BuildPatterns).is_some());
    // 고친 글을 저장하면 지운다.
    let good = SettingsAction::SetList(ListField::BuildPatterns, "nox".into());
    errors.record(&good, &apply(&base, &good));
    assert_eq!(errors.get(ListField::BuildPatterns), None);
    // "기본값으로"도 지운다(설정이 이미 기본값이라 그대로여도).
    errors.set(ListField::BuildPatterns, bad_line());
    let reset = SettingsAction::ResetList(ListField::BuildPatterns);
    errors.record(&reset, &apply(&base, &reset));
    assert_eq!(errors.get(ListField::BuildPatterns), None);
    // 손으로 고친 설정 파일로 그 칸의 값이 바뀌면 창 글이 다시 채워지므로 지운다. 다른 칸은 둔다.
    errors.set(ListField::BuildPatterns, bad_line());
    errors.set(ListField::Ignore, bad_line());
    let edited = AppConfig {
        ignore: Some(vec!["dist/**".into()]),
        ..base.clone()
    };
    errors.config_changed(&base, &edited);
    assert!(errors.get(ListField::BuildPatterns).is_some());
    assert_eq!(errors.get(ListField::Ignore), None);
}

/// 내장 팩 하나를 사용자 펫 폴더 `pets/<id>/`로 복사하고 `pet.toml`의 `id`·`name`을 바꾼다.
fn copy_pack(pets: &std::path::Path, from: &str, id: &str, name: &str) -> std::path::PathBuf {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/pets")
        .join(from);
    let dst = pets.join(id);
    std::fs::create_dir_all(&dst).unwrap();
    for e in std::fs::read_dir(&src).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
    }
    let toml = std::fs::read_to_string(dst.join("pet.toml")).unwrap();
    let toml = toml
        .replace(&format!("id = \"{from}\""), &format!("id = \"{id}\""))
        .replace("name = \"Slime\"", &format!("name = \"{name}\""));
    std::fs::write(dst.join("pet.toml"), toml).unwrap();
    dst
}

/// 사용자 펫 폴더: 읽히는 팩만 id 순으로, 이름은 `pet.toml`의 `name`(비었으면 폴더 이름). 내장 펫과 id가 같은
/// 팩, 틀린 팩, 파일, 폴더가 없을 때는 뺀다.
#[test]
fn user_pet_folder_lists_valid_packs() {
    let dir = tempfile::tempdir().unwrap();
    let pets = dir.path().join("pets");
    assert_eq!(user_pets(&pets), Vec::new(), "no folder");
    copy_pack(&pets, "slime", "my-pet", "My Pet");
    copy_pack(&pets, "slime", "a-nameless", "");
    copy_pack(&pets, "slime", "slime", "Not The Built-in Slime");
    std::fs::create_dir_all(pets.join("broken")).unwrap();
    std::fs::write(pets.join("broken/pet.toml"), "id = ").unwrap();
    std::fs::create_dir_all(pets.join("empty")).unwrap();
    std::fs::write(pets.join("notes.txt"), "x").unwrap();
    assert_eq!(
        user_pets(&pets),
        [
            UserPet {
                id: "a-nameless".into(),
                name: "a-nameless".into()
            },
            UserPet {
                id: "my-pet".into(),
                name: "My Pet".into()
            },
        ]
    );
}

/// 펫 목록은 내장 펫 다음에 사용자 펫이고, 사용자 펫도 고를 수 있다. 경로 성분 하나가 아닌 값은 받지 않는다.
#[test]
fn user_pets_follow_built_ins_in_the_popup() {
    let ui = SettingsUi {
        user_pets: vec![UserPet {
            id: "my-pet".into(),
            name: "My Pet".into(),
        }],
        ..ui()
    };
    let cfg = AppConfig {
        pet: "my-pet".into(),
        ..AppConfig::default()
    };
    let v = settings_view(&cfg, &ui, &agents(), Lang::En);
    assert_eq!(
        v.popup_items(Popup::Pet),
        [
            "Slime",
            "Axolotl",
            "Red Panda",
            "Penguin",
            "Dragon",
            "My Pet"
        ]
    );
    assert_eq!(v.popup_index(Popup::Pet), Some(5));
    let action = v.popup_action(Popup::Pet, 5).unwrap();
    assert_eq!(action, SettingsAction::PetType("my-pet".into()));
    let new = config(apply(&AppConfig::default(), &action));
    assert_eq!(new.pet, "my-pet");
    for bad in ["", ".", "..", "a/b", "a\\b", "../slime"] {
        assert!(!is_pet_id(bad), "{bad:?}");
        assert_eq!(
            apply(&AppConfig::default(), &SettingsAction::PetType(bad.into())),
            Applied::Unchanged,
            "{bad:?}"
        );
    }
}
