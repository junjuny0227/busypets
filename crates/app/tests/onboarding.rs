//! 첫 실행과 에이전트 연결 (계획 4 Task 9). 설치는 모두 임시 home에만 한다.

use std::fs;
use std::path::{Path, PathBuf};

use busypets::l10n::{Lang, agent_note};
use busypets::onboarding::{
    LaunchPlace, Onboarding, apply_choice, apply_reinstall, connect, disconnect_all,
    first_run_text, inside_app_bundle, launch_place, move_text, onboarding_plan, stale_agents,
    startup_plan,
};
use busypets::ui::menu_model::AgentRow;
use pet_agents::{Capability, all_connectors};
use pet_core::event::AgentId;
use pet_engine::AppConfig;

const HOME: &str = "/Users/dev";

fn row(id: AgentId, detected: bool, installed: bool) -> AgentRow {
    let c = all_connectors().into_iter().find(|c| c.id() == id).unwrap();
    AgentRow {
        id,
        name: c.display_name(),
        detected,
        installed,
        capability: Capability::Full,
        has_note: c.post_install_note().is_some(),
    }
}

fn cfg(onboarded: bool) -> AppConfig {
    AppConfig {
        onboarded,
        ..AppConfig::default()
    }
}

fn app_exe(home: &Path) -> PathBuf {
    home.join("Applications/busypets.app/Contents/MacOS/busypets")
}

/// 연결부가 바꾸는 파일(백업 파일 포함)의 이름과 내용.
fn snapshot(home: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![home.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.clone(), fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn translocated_path_refuses_install() {
    let exe = Path::new(
        "/private/var/folders/xy/abc123/T/AppTranslocation/0B1C2D3E-1111-2222-3333-444455556666/d/busypets.app/Contents/MacOS/busypets",
    );
    let place = launch_place(exe, Path::new(HOME));
    assert_eq!(place, LaunchPlace::Translocated);
    let agents = [row(AgentId::Claude, true, false)];
    for onboarded in [false, true] {
        let plan = onboarding_plan(
            &place,
            &cfg(onboarded),
            &agents,
            &[AgentId::Claude],
            Path::new(HOME),
        );
        assert_eq!(plan, Onboarding::MoveToApplications);
    }
    assert!(!place.can_connect());
}

#[test]
fn translocated_inside_applications_still_refuses() {
    for exe in [
        "/Applications/AppTranslocation/X/d/busypets.app/Contents/MacOS/busypets",
        "/Users/dev/Applications/busypets.app/AppTranslocation/busypets.app/Contents/MacOS/busypets",
        "/Volumes/busypets/AppTranslocation/busypets.app/Contents/MacOS/busypets",
    ] {
        assert_eq!(
            launch_place(Path::new(exe), Path::new(HOME)),
            LaunchPlace::Translocated,
            "{exe}"
        );
    }
}

#[test]
fn dmg_volume_path_refuses_install() {
    let exe = Path::new("/Volumes/busypets/busypets.app/Contents/MacOS/busypets");
    let place = launch_place(exe, Path::new(HOME));
    assert_eq!(place, LaunchPlace::Elsewhere(exe.to_path_buf()));
    let plan = onboarding_plan(
        &place,
        &cfg(false),
        &[row(AgentId::Claude, true, false)],
        &[],
        Path::new(HOME),
    );
    assert_eq!(plan, Onboarding::MoveToApplications);
    assert!(!place.can_connect());

    // 다운로드 폴더, 개발 빌드, .app 밖의 실행 파일, 이름만 비슷한 폴더도 밖이다.
    for exe in [
        "/Users/dev/Downloads/busypets.app/Contents/MacOS/busypets",
        "/Users/dev/Developer/busypets/target/debug/busypets",
        "/Applications/busypets",
        "/ApplicationsX/busypets.app/Contents/MacOS/busypets",
        "/Users/other/Applications/busypets.app/Contents/MacOS/busypets",
    ] {
        assert!(
            matches!(
                launch_place(Path::new(exe), Path::new(HOME)),
                LaunchPlace::Elsewhere(_)
            ),
            "{exe}"
        );
    }
}

#[test]
fn applications_and_home_applications_are_ok() {
    for exe in [
        "/Applications/busypets.app/Contents/MacOS/busypets",
        "/Users/dev/Applications/busypets.app/Contents/MacOS/busypets",
        "/Applications/Utilities/busypets.app/Contents/MacOS/busypets",
    ] {
        let place = launch_place(Path::new(exe), Path::new(HOME));
        assert_eq!(place, LaunchPlace::Applications, "{exe}");
        assert!(place.can_connect());
    }
}

#[test]
fn first_run_asks_with_detected_agents_only() {
    let home = Path::new(HOME);
    let agents = [
        row(AgentId::Claude, true, false),
        row(AgentId::Codex, false, false),
        row(AgentId::Antigravity, true, false),
        row(AgentId::Copilot, false, false),
    ];
    let plan = onboarding_plan(&LaunchPlace::Applications, &cfg(false), &agents, &[], home);
    let mut files = Vec::new();
    for c in all_connectors() {
        if matches!(c.id(), AgentId::Claude | AgentId::Antigravity) {
            files.extend(c.config_files(home));
        }
    }
    assert_eq!(
        plan,
        Onboarding::AskToConnect {
            agents: vec![AgentId::Claude, AgentId::Antigravity],
            files,
            turn_on_login: true,
        }
    );
}

#[test]
fn first_run_connects_only_checked_agents() {
    let agents = [
        row(AgentId::Claude, true, false),
        row(AgentId::Codex, true, false),
        row(AgentId::Antigravity, false, false),
        row(AgentId::Copilot, true, false),
    ];
    let plan = onboarding_plan(
        &LaunchPlace::Applications,
        &cfg(false),
        &agents,
        &[],
        Path::new(HOME),
    );
    assert_eq!(
        apply_choice(&plan, &[AgentId::Copilot, AgentId::Claude]),
        vec![AgentId::Claude, AgentId::Copilot]
    );
    // 감지되지 않은 에이전트는 체크로 넘어와도 연결하지 않는다.
    assert_eq!(
        apply_choice(&plan, &[AgentId::Antigravity]),
        Vec::<AgentId>::new()
    );
    assert_eq!(apply_choice(&plan, &[]), Vec::<AgentId>::new());
    let Onboarding::AskToConnect { turn_on_login, .. } = plan else {
        panic!("{plan:?}");
    };
    assert!(turn_on_login);
    // 다른 계획에는 고를 것이 없다.
    assert!(apply_choice(&Onboarding::Nothing, &[AgentId::Claude]).is_empty());
}

#[test]
fn first_run_mentions_menubar_overflow() {
    for lang in [Lang::Ko, Lang::En] {
        let (title, body) = first_run_text(lang);
        assert!(!title.is_empty());
        assert!(body.contains('≪'), "{lang:?}: {body}");
    }
    assert!(first_run_text(Lang::Ko).1.contains("메뉴바"));
    assert!(first_run_text(Lang::En).1.contains("menu bar"));
}

#[test]
fn move_text_asks_for_finder_drag_only() {
    for lang in [Lang::Ko, Lang::En] {
        let (_, body) = move_text(lang);
        assert!(body.contains("Finder"), "{lang:?}: {body}");
        // 터미널 명령이나 스크립트 복사를 안내하지 않는다(사본은 translocation이 남는다).
        for bad in ["cp ", "ditto", "xattr", "sudo", "mv "] {
            assert!(!body.contains(bad), "{lang:?}: {bad}");
        }
    }
}

#[test]
fn broken_config_skips_first_run() {
    // 설정 파일이 틀려 기본값(onboarded = false)으로 돌 때: 첫 실행 알림·로그인 항목 켜기·설정 저장을 하지 않는다.
    let home = Path::new(HOME);
    let place = launch_place(&app_exe(home), home);
    let agents = [row(AgentId::Claude, true, false)];
    assert!(matches!(
        startup_plan(&place, &AppConfig::default(), false, &agents, &[], home),
        Onboarding::AskToConnect { .. }
    ));
    assert_eq!(
        startup_plan(&place, &AppConfig::default(), true, &agents, &[], home),
        Onboarding::Nothing
    );
    // 앱을 옮긴 뒤의 다시 설치는 그대로다.
    assert!(matches!(
        startup_plan(
            &place,
            &AppConfig::default(),
            true,
            &agents,
            &[AgentId::Claude],
            home
        ),
        Onboarding::Reinstall { .. }
    ));
}

#[test]
fn app_bundle_component_is_detected() {
    assert!(inside_app_bundle(Path::new(
        "/Users/dev/Downloads/busypets.app/Contents/MacOS/busypets"
    )));
    assert!(!inside_app_bundle(Path::new(
        "/Users/dev/busypets/target/debug/busypets"
    )));
    assert!(!inside_app_bundle(Path::new("/Users/dev/app/busypets")));
}

#[test]
fn onboarded_does_nothing() {
    let agents = [
        row(AgentId::Claude, true, true),
        row(AgentId::Codex, true, false),
    ];
    let plan = onboarding_plan(
        &LaunchPlace::Applications,
        &cfg(true),
        &agents,
        &[],
        Path::new(HOME),
    );
    assert_eq!(plan, Onboarding::Nothing);
}

#[test]
fn moved_app_reinstalls_connected_agents() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let old = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let new = app_exe(home);
    assert!(!connect(AgentId::Claude, old, home).unwrap());
    connect(AgentId::Copilot, old, home).unwrap();

    let stale = stale_agents(home, &new);
    assert_eq!(stale, vec![AgentId::Claude, AgentId::Copilot]);
    let place = launch_place(&new, home);
    assert_eq!(place, LaunchPlace::Applications);
    let agents = [
        row(AgentId::Claude, true, false),
        row(AgentId::Copilot, true, false),
    ];
    let plan = onboarding_plan(&place, &cfg(true), &agents, &stale, home);
    assert_eq!(
        plan,
        Onboarding::Reinstall {
            agents: vec![AgentId::Claude, AgentId::Copilot],
            notes: vec![],
        }
    );
    assert!(apply_reinstall(&plan, &new, home).is_empty());

    for c in all_connectors() {
        let want = matches!(c.id(), AgentId::Claude | AgentId::Copilot);
        assert_eq!(c.is_installed(home, &new), want, "{}", c.id());
        assert!(!c.is_installed(home, old), "{}", c.id());
    }
    assert!(stale_agents(home, &new).is_empty());
}

#[test]
fn moved_app_reinstall_shows_post_install_note() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let old = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let new = app_exe(home);
    assert!(connect(AgentId::Codex, old, home).unwrap());
    connect(AgentId::Claude, old, home).unwrap();

    let stale = stale_agents(home, &new);
    let agents = [
        row(AgentId::Claude, true, false),
        row(AgentId::Codex, true, false),
    ];
    let plan = onboarding_plan(
        &LaunchPlace::Applications,
        &cfg(true),
        &agents,
        &stale,
        home,
    );
    let Onboarding::Reinstall { agents, notes } = &plan else {
        panic!("{plan:?}");
    };
    assert_eq!(agents, &vec![AgentId::Claude, AgentId::Codex]);
    assert_eq!(notes, &vec![AgentId::Codex]);
    for lang in [Lang::Ko, Lang::En] {
        assert!(agent_note(AgentId::Codex, lang).is_some());
    }
}

#[test]
fn elsewhere_never_reinstalls() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let old = app_exe(home);
    for id in AgentId::ALL {
        connect(id, &old, home).unwrap();
    }
    let before = snapshot(home);

    for exe in [
        PathBuf::from("/Volumes/busypets/busypets.app/Contents/MacOS/busypets"),
        PathBuf::from(
            "/private/var/folders/xy/T/AppTranslocation/ABC/d/busypets.app/Contents/MacOS/busypets",
        ),
    ] {
        let place = launch_place(&exe, home);
        assert!(!place.can_connect());
        let stale = stale_agents(home, &exe);
        assert_eq!(stale.len(), AgentId::ALL.len());
        let agents: Vec<AgentRow> = AgentId::ALL
            .iter()
            .map(|&id| row(id, true, false))
            .collect();
        let plan = onboarding_plan(&place, &cfg(true), &agents, &stale, home);
        assert_eq!(plan, Onboarding::MoveToApplications);
        assert!(apply_reinstall(&plan, &exe, home).is_empty());
    }
    assert_eq!(snapshot(home), before);
}

#[test]
fn disconnect_all_removes_every_entry() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let exe = app_exe(home);
    for id in AgentId::ALL {
        connect(id, &exe, home).unwrap();
    }
    assert!(disconnect_all(home).is_empty());
    for c in all_connectors() {
        assert!(!c.has_entries(home), "{}", c.id());
    }
}
