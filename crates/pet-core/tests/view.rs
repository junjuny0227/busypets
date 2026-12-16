use std::path::PathBuf;

use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{PetState, SessionInfo};
use pet_core::view::{RepoLabel, SessionView, Snapshot, name_tags};
use pet_core::warning::ConflictView;

fn key(agent: AgentId, id: &str) -> SessionKey {
    SessionKey {
        agent,
        id: id.to_string(),
    }
}

fn git(repo: &str, branch: Option<&str>) -> RepoLabel {
    RepoLabel {
        repo_id: Some(format!("/src/{repo}/.git")),
        repo_name: repo.to_string(),
        branch: branch.map(str::to_string),
        folder_name: format!("{repo}-wt"),
    }
}

#[test]
fn single_agent_in_repo_shows_repo_name() {
    let a = key(AgentId::Claude, "a");
    let b = key(AgentId::Codex, "b");
    let tags = name_tags(&[
        (a.clone(), git("infra", Some("main"))),
        (b.clone(), git("api-server", Some("main"))),
    ]);
    assert_eq!(tags[&a], "infra");
    assert_eq!(tags[&b], "api-server");
}

#[test]
fn many_agents_in_repo_show_repo_and_branch() {
    let a = key(AgentId::Claude, "a");
    let b = key(AgentId::Codex, "b");
    let tags = name_tags(&[
        (a.clone(), git("api-server", Some("feat-login"))),
        (b.clone(), git("api-server", Some("fix-session"))),
    ]);
    assert_eq!(tags[&a], "api-server \u{203A} feat-login");
    assert_eq!(tags[&b], "api-server › fix-session");
}

#[test]
fn same_repo_same_branch_adds_agent() {
    let a = key(AgentId::Claude, "a");
    let b = key(AgentId::Codex, "b");
    let tags = name_tags(&[
        (a.clone(), git("api-server", Some("main"))),
        (b.clone(), git("api-server", Some("main"))),
    ]);
    assert_eq!(tags[&a], "api-server › main (claude)");
    assert_eq!(tags[&b], "api-server › main (codex)");
}

#[test]
fn non_git_folder_shows_folder_name() {
    let a = key(AgentId::Antigravity, "a");
    let b = key(AgentId::Copilot, "b");
    let plain = RepoLabel {
        repo_id: None,
        repo_name: String::new(),
        branch: None,
        folder_name: "notes".to_string(),
    };
    let tags = name_tags(&[(a.clone(), plain.clone()), (b.clone(), plain)]);
    assert_eq!(tags[&a], "notes");
    assert_eq!(tags[&b], "notes");
}

#[test]
fn detached_head_label() {
    let a = key(AgentId::Claude, "a");
    let b = key(AgentId::Codex, "b");
    let tags = name_tags(&[
        (a.clone(), git("api-server", None)),
        (b.clone(), git("api-server", Some("main"))),
    ]);
    assert_eq!(tags[&a], "api-server › (detached)");
    assert_eq!(tags[&b], "api-server › main");
}

#[test]
fn snapshot_serializes() {
    let a = key(AgentId::Claude, "a");
    let b = key(AgentId::Codex, "b");
    let snap = Snapshot {
        sessions: vec![SessionView {
            info: SessionInfo {
                key: a.clone(),
                cwd: PathBuf::from("/r"),
                state: PetState::Conflict { level: 2 },
                color: 0,
                subagents: 0,
                last_command: None,
                last_tool: Some("Edit".to_string()),
                waiting_since_ms: None,
                visible: true,
                last_event_ms: 5,
                window: None,
                done_since_ms: None,
            },
            tag: "api-server › main".to_string(),
            repo: Some("api-server".to_string()),
            branch: Some("main".to_string()),
        }],
        conflicts: vec![ConflictView {
            a,
            b,
            file: "src/auth.rs".to_string(),
            function: Some("verify_token".to_string()),
            level: 2,
            warned_at_ms: Some(7),
        }],
    };
    let json = serde_json::to_string(&snap).unwrap();
    let back: Snapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(back, snap);
}
