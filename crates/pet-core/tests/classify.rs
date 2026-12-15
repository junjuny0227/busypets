use pet_core::classify::BuildPatterns;
use pet_core::event::AgentId;

#[test]
fn default_build_patterns_match_spec() {
    let p = BuildPatterns::default();
    for c in [
        "cargo build",
        "cargo test --all",
        "cargo check",
        "cargo clippy",
        "npm test",
        "pnpm run build",
        "yarn build",
        "bun test",
        "make",
        "make -j8",
        "go test ./...",
        "go build",
        "pytest -q",
        "gradle build",
        "mvn package",
        "xcodebuild -scheme X",
        "swift build",
        "swift test",
    ] {
        assert!(p.is_build(c), "{c}");
    }
    for c in [
        "cargo fmt",
        "npm install",
        "ls",
        "git status",
        "echo make",
        "cat Makefile",
    ] {
        assert!(!p.is_build(c), "{c}");
    }
}

#[test]
fn build_patterns_see_through_env_and_cd_prefixes() {
    let p = BuildPatterns::default();
    assert!(p.is_build("cd crates/app && cargo test"));
    assert!(p.is_build("RUST_LOG=debug cargo test"));
}

#[test]
fn agent_id_round_trips() {
    for a in ["claude", "codex", "antigravity", "copilot"] {
        assert_eq!(a.parse::<AgentId>().unwrap().as_str(), a);
    }
}
