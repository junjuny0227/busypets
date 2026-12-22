use std::collections::HashSet;
use std::path::PathBuf;

use pet_core::conflict::{Conflict, IgnoreRules, Touch, detect, levels_by_session};
use pet_core::event::{AgentId, SessionKey};

fn key(agent: AgentId, id: &str) -> SessionKey {
    SessionKey {
        agent,
        id: id.to_string(),
    }
}

fn touch(k: &SessionKey, repo: &str, wt: &str, file: &str, function: Option<&str>) -> Touch {
    Touch {
        key: k.clone(),
        repo_id: repo.to_string(),
        worktree: PathBuf::from(wt),
        branch: Some(wt.trim_start_matches('/').to_string()),
        file: file.to_string(),
        lines: Some((1, 5)),
        function: function.map(str::to_string),
        at_ms: 0,
        merged_into: Vec::new(),
    }
}

fn a() -> SessionKey {
    key(AgentId::Claude, "a")
}
fn b() -> SessionKey {
    key(AgentId::Codex, "b")
}

fn run(touches: &[Touch]) -> Vec<Conflict> {
    detect(touches, &IgnoreRules::default(), &HashSet::new())
}

#[test]
fn same_file_is_level_1() {
    let c = run(&[
        touch(&a(), "r", "/wt1", "src/auth.rs", Some("login")),
        touch(&b(), "r", "/wt2", "src/auth.rs", Some("logout")),
    ]);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].level, 1);
    assert_eq!((c[0].a.clone(), c[0].b.clone()), (a(), b()));
    assert!(!c[0].same_worktree);
    assert_eq!(c[0].function, None);
}

#[test]
fn same_function_is_level_2() {
    let c = run(&[
        touch(&a(), "r", "/wt1", "src/auth.rs", Some("verify_token")),
        touch(&b(), "r", "/wt2", "src/auth.rs", Some("verify_token")),
    ]);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].level, 2);
    assert_eq!(c[0].function.as_deref(), Some("verify_token"));
}

#[test]
fn confirmed_merge_conflict_is_level_3() {
    let confirmed = HashSet::from([(a(), b(), "src/auth.rs".to_string())]);
    let c = detect(
        &[
            touch(&b(), "r", "/wt2", "src/auth.rs", Some("verify_token")),
            touch(&a(), "r", "/wt1", "src/auth.rs", Some("verify_token")),
        ],
        &IgnoreRules::default(),
        &confirmed,
    );
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].level, 3);
    assert_eq!(c[0].function.as_deref(), Some("verify_token"));
}

#[test]
fn same_worktree_same_file_is_at_least_2() {
    let c = run(&[
        touch(&a(), "r", "/wt", "src/auth.rs", Some("login")),
        touch(&b(), "r", "/wt", "src/auth.rs", Some("logout")),
    ]);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].level, 2);
    assert!(c[0].same_worktree);
}

#[test]
fn different_repo_never_conflicts() {
    let c = run(&[
        touch(&a(), "r1", "/wt1", "src/auth.rs", Some("f")),
        touch(&b(), "r2", "/wt2", "src/auth.rs", Some("f")),
    ]);
    assert!(c.is_empty());
}

#[test]
fn same_session_never_conflicts_with_itself() {
    let c = run(&[
        touch(&a(), "r", "/wt1", "src/auth.rs", Some("f")),
        touch(&a(), "r", "/wt1", "src/auth.rs", Some("f")),
    ]);
    assert!(c.is_empty());
}

#[test]
fn unknown_function_stays_level_1() {
    let c = run(&[
        touch(&a(), "r", "/wt1", "src/auth.rs", None),
        touch(&b(), "r", "/wt2", "src/auth.rs", Some("f")),
    ]);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].level, 1);
    let c = run(&[
        touch(&a(), "r", "/wt1", "src/auth.rs", None),
        touch(&b(), "r", "/wt2", "src/auth.rs", None),
    ]);
    assert_eq!(c[0].level, 1);
}

#[test]
fn lockfiles_ignored() {
    for file in [
        "Cargo.lock",
        "web/pnpm-lock.yaml",
        "package-lock.json",
        "deep/a/b/go.sum",
    ] {
        let c = run(&[
            touch(&a(), "r", "/wt1", file, None),
            touch(&b(), "r", "/wt2", file, None),
        ]);
        assert!(c.is_empty(), "{file}");
    }
    // 이름이 비슷한 일반 파일은 무시하지 않는다.
    let c = run(&[
        touch(&a(), "r", "/wt1", "src/Cargo.lock.rs", None),
        touch(&b(), "r", "/wt2", "src/Cargo.lock.rs", None),
    ]);
    assert_eq!(c.len(), 1);
    // 설정한 glob도 맞는다.
    let ignore = IgnoreRules {
        globs: vec!["gen/**".to_string(), "*.pb.go".to_string()],
    };
    for file in ["gen/x/y.rs", "api/v1/svc.pb.go"] {
        let c = detect(
            &[
                touch(&a(), "r", "/wt1", file, None),
                touch(&b(), "r", "/wt2", file, None),
            ],
            &ignore,
            &HashSet::new(),
        );
        assert!(c.is_empty(), "{file}");
    }
}

#[test]
fn pair_reported_once_per_file() {
    let c = run(&[
        touch(&a(), "r", "/wt1", "src/auth.rs", Some("f")),
        touch(&b(), "r", "/wt2", "src/auth.rs", Some("g")),
        touch(&b(), "r", "/wt2", "src/auth.rs", Some("f")),
        touch(&a(), "r", "/wt1", "src/auth.rs", Some("h")),
        touch(&a(), "r", "/wt1", "src/db.rs", None),
        touch(&b(), "r", "/wt2", "src/db.rs", None),
    ]);
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].file, "src/auth.rs");
    assert_eq!(c[0].level, 2);
    assert_eq!(c[0].function.as_deref(), Some("f"));
    assert_eq!(c[1].file, "src/db.rs");
    assert!(c.iter().all(|c| c.a == a() && c.b == b()));
    let levels = levels_by_session(&c);
    assert_eq!(levels[&a()], 2);
    assert_eq!(levels[&b()], 2);
}

/// 한쪽 수정이 이미 다른 쪽 worktree에 들어갔으면 그 둘은 겹치지 않는다. 다른 worktree와는 그대로 겹친다.
#[test]
fn merged_touch_conflicts_only_elsewhere() {
    let c = key(AgentId::Copilot, "c");
    let mut merged = touch(&a(), "r", "/wt1", "src/auth.rs", Some("login"));
    merged.merged_into = vec![PathBuf::from("/wt2")];
    let found = run(&[
        merged,
        touch(&b(), "r", "/wt2", "src/auth.rs", Some("login")),
        touch(&c, "r", "/wt3", "src/auth.rs", Some("login")),
    ]);
    let pairs: Vec<_> = found.into_iter().map(|c| (c.a, c.b)).collect();
    assert_eq!(pairs, vec![(a(), c.clone()), (b(), c)]);
}
