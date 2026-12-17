//! 앱 조립과 설정 다시 읽기 (계획 4 Task 11).

use std::path::Path;
use std::time::{Duration, SystemTime};

use busypets::app::{
    DEFAULT_PET, Step, after_first_wait, assets_dir_from, broken_config_fallback,
    duplicate_launch_message, engine_config_changed, menu_dot_colors, overlay_pet, startup_order,
};
use busypets::l10n::Lang;
use busypets::settings_watch::reload_if_changed;
use pet_engine::{AppConfig, SizeStep};

/// 수정 시각을 분명히 다르게 남긴다(파일 시스템 시각 단위와 관계없이).
fn write_at(path: &Path, text: &str, secs_after_epoch: u64) {
    std::fs::write(path, text).unwrap();
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs_after_epoch))
        .unwrap();
}

#[test]
fn reload_detects_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    write_at(&path, "name_tags = true\n", 1_000);
    let mut last = None;
    let first = reload_if_changed(&path, &mut last).expect("처음은 읽는다");
    assert!(first.unwrap().name_tags);

    write_at(&path, "name_tags = false\n", 2_000);
    let cfg = reload_if_changed(&path, &mut last)
        .expect("수정 시각이 바뀌면 다시 읽는다")
        .expect("맞는 설정");
    assert!(!cfg.name_tags);
    assert_eq!(
        cfg,
        AppConfig {
            name_tags: false,
            ..AppConfig::default()
        }
    );
}

#[test]
fn hand_edited_sizes_are_picked_up() {
    // 손으로 고친 펫·글자 크기도 다른 키처럼 다시 읽는다. 모르는 값은 오류가 아니라 보통이다.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    write_at(
        &path,
        "pet_size = \"large\"\ntext_size = \"small\"\n",
        1_000,
    );
    let mut last = None;
    let cfg = reload_if_changed(&path, &mut last).unwrap().unwrap();
    assert_eq!(
        (cfg.pet_size, cfg.text_size),
        (SizeStep::Large, SizeStep::Small)
    );
    write_at(
        &path,
        "pet_size = \"giant\"\ntext_size = \"large\"\n",
        2_000,
    );
    let cfg = reload_if_changed(&path, &mut last)
        .expect("수정 시각이 바뀌면 다시 읽는다")
        .expect("모르는 크기 값은 설정 파일 오류가 아니다");
    assert_eq!(
        (cfg.pet_size, cfg.text_size),
        (SizeStep::Medium, SizeStep::Large)
    );
}

#[test]
fn broken_config_falls_back_and_flags() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut last = None;
    for (n, text) in [
        "name_tags = [\n",          // 문법 오류
        "name_tags = \"yes\"\n",    // 형식 오류
        "pet = 3\nonboarded = 1\n", // 형식 오류
    ]
    .into_iter()
    .enumerate()
    {
        write_at(&path, text, 1_000 + n as u64);
        let got = reload_if_changed(&path, &mut last).expect("바뀌었다");
        assert!(got.is_err(), "{text:?} → {got:?}");
    }
    // 판정은 원본을 바꾸거나 백업을 남기지 않는다.
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "pet = 3\nonboarded = 1\n"
    );
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("config.toml")]);

    // 기본값과 같은 내용·빈 파일은 오류가 아니다.
    write_at(&path, "", 2_000);
    assert_eq!(
        reload_if_changed(&path, &mut last).unwrap(),
        Ok(AppConfig::default())
    );
    write_at(&path, "# 주석\nname_tags = true\nunknown_key = 1\n", 3_000);
    assert_eq!(
        reload_if_changed(&path, &mut last).unwrap(),
        Ok(AppConfig::default())
    );
}

#[test]
fn unchanged_file_returns_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut last = None;
    // 파일이 없고 처음부터 없었으면 바뀐 것이 없다.
    assert!(reload_if_changed(&path, &mut last).is_none());

    write_at(&path, "name_tags = false\n", 1_000);
    assert!(reload_if_changed(&path, &mut last).is_some());
    assert!(reload_if_changed(&path, &mut last).is_none());
    assert!(reload_if_changed(&path, &mut last).is_none());

    // 지우면 기본값으로 한 번 돌아간다.
    std::fs::remove_file(&path).unwrap();
    assert_eq!(
        reload_if_changed(&path, &mut last),
        Some(Ok(AppConfig::default()))
    );
    assert!(reload_if_changed(&path, &mut last).is_none());
}

#[test]
fn engine_starts_before_any_alert() {
    let order = startup_order();
    let pos = |s: Step| order.iter().position(|&x| x == s).unwrap();
    assert_eq!(
        order,
        [
            Step::EventLoop,
            Step::LoadConfig,
            Step::StartEngine,
            Step::MenuBar,
            Step::Overlay,
            Step::FirstRun,
            Step::Hotkey,
            Step::LoginItem,
            Step::UpdateSchedule,
        ]
    );
    // 첫 실행 알림창(모달)이 떠 있는 동안에도 소켓 서버가 hook에 답한다.
    assert!(pos(Step::StartEngine) < pos(Step::FirstRun));
    assert!(pos(Step::EventLoop) < pos(Step::StartEngine));
}

#[test]
fn duplicate_launch_message_mentions_overflow() {
    for lang in [Lang::Ko, Lang::En] {
        let (title, body) = duplicate_launch_message(lang);
        assert!(!title.is_empty());
        assert!(body.contains('≪'), "{lang:?}: {body}");
    }
    assert!(
        duplicate_launch_message(Lang::Ko)
            .0
            .contains("이미 실행 중")
    );
    assert!(
        duplicate_launch_message(Lang::En)
            .0
            .contains("already running")
    );
}

/// 내장 팩 하나를 사용자 펫 폴더 `pets/<id>/`로 복사하고 `pet.toml`의 `id`를 바꾼다.
fn copy_pack(pets: &Path, from: &str, id: &str) -> std::path::PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/pets")
        .join(from);
    let dst = pets.join(id);
    std::fs::create_dir_all(&dst).unwrap();
    for e in std::fs::read_dir(&src).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
    }
    let toml = std::fs::read_to_string(dst.join("pet.toml")).unwrap();
    let toml = toml.replace(&format!("id = \"{from}\""), &format!("id = \"{id}\""));
    std::fs::write(dst.join("pet.toml"), toml).unwrap();
    dst
}

#[test]
fn unknown_pet_falls_back_to_slime() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let dir = tempfile::tempdir().unwrap();
    let user = dir.path().join("pets");
    assert_eq!(
        overlay_pet(&assets, &user, "slime"),
        assets.join("pets/slime")
    );
    let slime = assets.join("pets").join(DEFAULT_PET);
    for bad in ["hamster", "", "..", "../pets/slime", "slime/../slime"] {
        assert_eq!(overlay_pet(&assets, &user, bad), slime, "{bad:?}");
    }
    assert_eq!(DEFAULT_PET, "slime");
}

/// 사용자 펫 폴더(`<데이터 폴더>/pets/<id>/`)의 읽히는 팩을 쓴다. 내장 펫과 id가 같으면 내장 펫, 틀린 팩은 슬라임.
#[test]
fn user_pet_pack_is_used_and_built_ins_win() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let dir = tempfile::tempdir().unwrap();
    let user = dir.path().join("pets");
    let mine = copy_pack(&user, "slime", "my-pet");
    // 슬라임과 점 색이 달라야 사용자 팩을 읽었는지 안다: 에이전트 색 1(파랑)과 2(보라)를 맞바꾼다.
    let toml = std::fs::read_to_string(mine.join("pet.toml")).unwrap();
    let blue = toml.lines().find(|l| l.ends_with("# 1 파랑")).unwrap();
    let purple = toml.lines().find(|l| l.ends_with("# 2 보라")).unwrap();
    let swapped = toml
        .replace(blue, "@BLUE@")
        .replace(purple, blue)
        .replace("@BLUE@", purple);
    std::fs::write(mine.join("pet.toml"), swapped).unwrap();
    // 내장 펫과 id가 같은 사용자 팩은 쓰지 않는다.
    copy_pack(&user, "slime", "slime");
    std::fs::create_dir_all(user.join("broken")).unwrap();
    std::fs::write(user.join("broken/pet.toml"), "id = ").unwrap();
    assert_eq!(overlay_pet(&assets, &user, "my-pet"), mine);
    assert_eq!(
        overlay_pet(&assets, &user, "slime"),
        assets.join("pets/slime")
    );
    let slime = assets.join("pets").join(DEFAULT_PET);
    assert_eq!(overlay_pet(&assets, &user, "broken"), slime);
    assert_eq!(overlay_pet(&assets, &user, "../pets/my-pet"), slime);
    let pack = pet_render::load_pack(&mine).unwrap();
    let dots: Vec<u32> = (0..pack.agent_palettes.len())
        .filter_map(|i| pack.body_color(i as u8))
        .collect();
    assert_eq!(menu_dot_colors(&assets, &user, "my-pet"), dots);
    assert_ne!(dots, menu_dot_colors(&assets, &user, "slime"));
}

#[test]
fn assets_dir_prefers_bundle_resources() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("busypets.app/Contents");
    let exe = app.join("MacOS/busypets");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    let bundle = app.join("Resources/assets");
    std::fs::create_dir_all(&bundle).unwrap();
    let dev = dir.path().join("repo/assets");
    std::fs::create_dir_all(&dev).unwrap();
    let env = dir.path().join("override");

    // 번들 안이면 개발 폴더보다 번들 리소스.
    assert_eq!(assets_dir_from(None, &exe, &dev), bundle);
    // 환경 변수가 가리키는 폴더가 있으면 그것이 먼저다. 없는 폴더면 건너뛴다.
    assert_eq!(assets_dir_from(Some(&env), &exe, &dev), bundle);
    std::fs::create_dir_all(&env).unwrap();
    assert_eq!(assets_dir_from(Some(&env), &exe, &dev), env);
    // 번들 밖 실행 파일(개발 빌드)은 개발 폴더.
    let bare = dir.path().join("target/debug/busypets");
    assert_eq!(assets_dir_from(None, &bare, &dev), dev);
}

/// 메뉴바 세션 점 색은 지금 펫 팩의 본체 색이다. 펫을 바꾸면 다시 읽고, 모르는 펫은 슬라임 색이다.
#[test]
fn menu_dots_follow_the_chosen_pack() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let colors = |pet: &str| {
        let pack = pet_render::load_pack(&assets.join("pets").join(pet)).unwrap();
        (0..pack.agent_palettes.len())
            .filter_map(|i| pack.body_color(i as u8))
            .collect::<Vec<u32>>()
    };
    let user = Path::new("/nonexistent-busypets-user-pets");
    let dots = menu_dot_colors(&assets, user, "slime");
    assert_eq!(dots.len(), 8);
    assert_eq!(dots, colors("slime"));
    assert_eq!(menu_dot_colors(&assets, user, "../x"), colors("slime"));
    assert_eq!(menu_dot_colors(&assets, user, "hamster"), colors("slime"));
}

/// 엔진에 설정을 다시 넣는 것은 엔진이 쓰는 값(충돌 경고, 무시 목록, Building 패턴)이 바뀐 때뿐이다.
#[test]
fn engine_config_pushed_only_for_engine_fields() {
    let base = AppConfig::default();
    for other in [
        AppConfig {
            pet: "my-pet".into(),
            ..base.clone()
        },
        AppConfig {
            name_tags: false,
            ..base.clone()
        },
        AppConfig {
            dnd_until_ms: Some(5),
            ..base.clone()
        },
        AppConfig {
            pet_size: SizeStep::Large,
            ..base.clone()
        },
        base.clone(),
    ] {
        assert!(!engine_config_changed(&base, &other), "{other:?}");
    }
    for other in [
        AppConfig {
            conflict_warnings: false,
            ..base.clone()
        },
        AppConfig {
            ignore: Some(vec!["*.snap".into()]),
            ..base.clone()
        },
        AppConfig {
            build_patterns: Some(vec!["nox".into()]),
            ..base.clone()
        },
    ] {
        assert!(engine_config_changed(&base, &other), "{other:?}");
    }
}

/// 설정 파일이 틀려 기본값으로 돌 때 저장해도 첫 실행으로 돌아가지 않는다(`onboarded`를 잃지 않는다).
#[test]
fn broken_config_keeps_onboarded() {
    // 시작할 때 틀렸다: 파일이 있었으니 첫 실행이 아니다.
    let cfg = broken_config_fallback(None);
    assert!(cfg.onboarded);
    assert_eq!(
        AppConfig {
            onboarded: false,
            ..cfg
        },
        AppConfig::default()
    );
    // 돌던 중 틀렸다: 마지막으로 읽은 값을 따른다.
    let last = AppConfig {
        onboarded: false,
        ..AppConfig::default()
    };
    assert!(!broken_config_fallback(Some(&last)).onboarded);
    let last = AppConfig {
        onboarded: true,
        pet: "my-pet".into(),
        ..AppConfig::default()
    };
    let cfg = broken_config_fallback(Some(&last));
    assert!(cfg.onboarded);
    assert_eq!(cfg.pet, "slime", "other keys are defaults");
}

#[test]
fn alerts_wait_for_the_first_event_loop_wait() {
    // `StartCause::Init` 안에서는 winit의 100ns 깨우기 타이머가 켜져 있어 모달 알림창이 CPU를 쓴다.
    // 알림창을 띄울 수 있는 첫 실행 처리와 그 뒤 단계는 모두 첫 `about_to_wait` 뒤에 한다.
    assert_eq!(
        after_first_wait(),
        [
            Step::FirstRun,
            Step::Hotkey,
            Step::LoginItem,
            Step::UpdateSchedule,
        ]
    );
    // 순서는 startup_order의 끝 부분 그대로다.
    assert!(startup_order().ends_with(after_first_wait()));
}
