use std::collections::HashMap;
use std::path::PathBuf;

use pet_core::conflict::Touch;
use pet_core::event::{AgentId, SessionKey};
use pet_core::warning::{WarnPolicy, Warning, warning_text};

fn key(agent: AgentId, id: &str) -> SessionKey {
    SessionKey {
        agent,
        id: id.to_string(),
    }
}

fn editor() -> SessionKey {
    key(AgentId::Claude, "me")
}
fn other() -> SessionKey {
    key(AgentId::Codex, "them")
}

fn touch(k: &SessionKey, wt: &str, function: Option<&str>) -> Touch {
    Touch {
        key: k.clone(),
        repo_id: "r".to_string(),
        worktree: PathBuf::from(wt),
        branch: None,
        file: "src/auth.rs".to_string(),
        lines: Some((10, 20)),
        function: function.map(str::to_string),
        at_ms: 0,
        merged_into: Vec::new(),
    }
}

fn tags() -> HashMap<SessionKey, String> {
    HashMap::from([
        (editor(), "api-server › main".to_string()),
        (other(), "api-server › fix-session".to_string()),
    ])
}

#[test]
fn warn_editor_only_level_2_plus() {
    let mut p = WarnPolicy::new();
    let target = touch(&editor(), "/wt1", Some("login"));
    let level1 = [touch(&other(), "/wt2", Some("logout"))];
    assert_eq!(p.decide(&editor(), &target, &level1, &tags(), 0), None);

    let target = touch(&editor(), "/wt1", Some("verify_token"));
    let level2 = [touch(&other(), "/wt2", Some("verify_token"))];
    let w = p.decide(&editor(), &target, &level2, &tags(), 0).unwrap();
    assert_eq!(w.other, other());
    assert_eq!(w.other_tag, "api-server › fix-session");
    assert_eq!(w.other_worktree, PathBuf::from("/wt2"));
    assert_eq!(w.file, "src/auth.rs");
    assert_eq!(w.function.as_deref(), Some("verify_token"));
    assert_eq!(w.level, 2);
    assert!(!w.same_worktree);
    assert_eq!(p.last_warned(&editor(), &other(), "src/auth.rs"), Some(0));
    assert_eq!(p.last_warned(&other(), &editor(), "src/auth.rs"), Some(0));

    // 편집자 자신의 기록은 상대가 아니다.
    let mut p = WarnPolicy::new();
    let own = [touch(&editor(), "/wt1", Some("verify_token"))];
    assert_eq!(p.decide(&editor(), &target, &own, &tags(), 0), None);
}

#[test]
fn warn_same_worktree_from_level_1() {
    let mut p = WarnPolicy::new();
    let target = touch(&editor(), "/wt", Some("login"));
    let others = [touch(&other(), "/wt", Some("logout"))];
    let w = p.decide(&editor(), &target, &others, &tags(), 0).unwrap();
    assert!(w.same_worktree);
    assert_eq!(w.other, other());
    assert!(w.level >= 2);
}

#[test]
fn warn_dedupes_for_10_minutes() {
    let mut p = WarnPolicy::new();
    let target = touch(&editor(), "/wt1", Some("verify_token"));
    let others = [touch(&other(), "/wt2", Some("verify_token"))];
    assert!(p.decide(&editor(), &target, &others, &tags(), 0).is_some());
    assert!(
        p.decide(&editor(), &target, &others, &tags(), 599_999)
            .is_none()
    );
    assert_eq!(p.last_warned(&editor(), &other(), "src/auth.rs"), Some(0));
    assert!(
        p.decide(&editor(), &target, &others, &tags(), 600_000)
            .is_some()
    );
    assert_eq!(
        p.last_warned(&editor(), &other(), "src/auth.rs"),
        Some(600_000)
    );
}

#[test]
fn ended_sessions_are_forgotten() {
    let mut p = WarnPolicy::new();
    let target = touch(&editor(), "/wt1", Some("verify_token"));
    let others = [touch(&other(), "/wt2", Some("verify_token"))];
    assert!(p.decide(&editor(), &target, &others, &tags(), 0).is_some());
    p.retain_sessions(|_| true);
    assert_eq!(p.last_warned(&editor(), &other(), "src/auth.rs"), Some(0));
    p.retain_sessions(|k| *k != other());
    assert_eq!(p.last_warned(&editor(), &other(), "src/auth.rs"), None);
}

#[test]
fn warning_text_variants() {
    let mut w = Warning {
        other: other(),
        other_tag: "api-server › fix-session".to_string(),
        other_worktree: PathBuf::from("/src/wt/fix-session"),
        file: "src/auth.rs".to_string(),
        function: Some("verify_token".to_string()),
        level: 2,
        same_worktree: false,
    };
    assert_eq!(
        warning_text(&w, "busypets"),
        "⚠ busypets: Another agent is editing the same function. codex · api-server › fix-session is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their work first: git -C /src/wt/fix-session diff -- src/auth.rs"
    );
    w.level = 3;
    assert_eq!(
        warning_text(&w, "busypets"),
        "⚠ busypets: A merge conflict with another agent is already certain. codex · api-server › fix-session is changing `verify_token()` in src/auth.rs. Narrow your change or check their work first: git -C /src/wt/fix-session diff -- src/auth.rs"
    );
    w.level = 2;
    w.same_worktree = true;
    assert_eq!(
        warning_text(&w, "busypets"),
        "⚠ busypets: Another agent is editing src/auth.rs in this same working directory (codex · api-server › fix-session). Your edits can overwrite each other. Re-read the file right before editing and keep changes small."
    );
}
