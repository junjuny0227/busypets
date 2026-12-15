//! Claude Code 연결부. 공통 테스트 13개(Task 10–12가 따른다)와 Claude 전용 4개.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{all_fixtures, event_of, fixture_path, fixture_request, parent_cmd, read_record};
use pet_agents::claude::ClaudeConnector;
use pet_agents::{Capability, Connector, HOOK_MARKER, hook_cmd};
use pet_core::event::{AgentId, EditDetail, EventKind, ToolKind};
use serde_json::{Value, json};

const NOW: u64 = 1_765_000_000_000;

/// 설치하는 이벤트 13개와 matcher 유무.
const EVENTS: [(&str, bool); 13] = [
    ("SessionStart", true),
    ("SessionEnd", true),
    ("UserPromptSubmit", false),
    ("PreToolUse", true),
    ("PostToolUse", true),
    ("PostToolUseFailure", true),
    ("Notification", true),
    ("PermissionRequest", true),
    ("SubagentStart", true),
    ("SubagentStop", true),
    ("Stop", false),
    ("PreCompact", true),
    ("Interrupt", false),
];

fn fx(name: &str) -> PathBuf {
    fixture_path("claude", name)
}

fn settings_path(home: &Path) -> PathBuf {
    home.join(".claude/settings.json")
}

fn read_settings(home: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(settings_path(home)).unwrap()).unwrap()
}

/// 이벤트의 모든 command 문자열.
fn commands(settings: &Value, event: &str) -> Vec<String> {
    settings["hooks"][event]
        .as_array()
        .map(|groups| {
            groups
                .iter()
                .flat_map(|g| g["hooks"].as_array().cloned().unwrap_or_default())
                .filter_map(|h| h["command"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn ours(settings: &Value, event: &str) -> Vec<String> {
    commands(settings, event)
        .into_iter()
        .filter(|c| c.contains(HOOK_MARKER))
        .collect()
}

fn foreign_settings() -> Value {
    json!({
        "model": "opus",
        "permissions": { "allow": ["Bash(ls:*)"] },
        "hooks": {
            "PreToolUse": [
                { "matcher": "Bash", "hooks": [{ "type": "command", "command": "~/bin/guard.sh" }] }
            ],
            "Stop": [
                { "hooks": [{ "type": "command", "command": "say done" }] }
            ],
            "CustomEvent": [
                { "hooks": [{ "type": "command", "command": "echo custom", "timeout": 5 }] }
            ]
        }
    })
}

fn write_settings(home: &Path, v: &Value) -> String {
    let path = settings_path(home);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = serde_json::to_string_pretty(v).unwrap();
    fs::write(&path, &text).unwrap();
    text
}

fn kind_of(name: &str) -> Option<EventKind> {
    ClaudeConnector
        .parse(&fixture_request(&fx(name)), NOW)
        .map(|e| e.kind)
}

// ---- 공통 테스트 13개 ----

#[test]
fn parses_all_fixtures() {
    let files = all_fixtures("claude");
    assert_eq!(files.len(), 22);
    for path in files {
        let req = fixture_request(&path);
        let ev = ClaudeConnector.parse(&req, NOW);
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let ev = ev.unwrap_or_else(|| panic!("{name}: None"));
        assert_eq!(ev.key.agent, AgentId::Claude, "{name}");
        assert_eq!(
            ev.key.id,
            req.payload["session_id"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(ev.at_ms, NOW, "{name}");
        assert_eq!(ev.ppid, req.ppid, "{name}");
        assert_eq!(ev.interactive, None, "{name}");
        assert!(ev.creates_session, "{name}");
        assert_eq!(ev.cwd, PathBuf::from(req.payload["cwd"].as_str().unwrap()));
        let p = &req.payload;
        let ok = match (event_of(&path).as_str(), &ev.kind) {
            ("SessionStart", EventKind::SessionStart { source }) => {
                source.as_deref() == p["source"].as_str()
            }
            ("SessionEnd", EventKind::SessionEnd { reason }) => {
                reason.as_deref() == p["reason"].as_str()
            }
            ("UserPromptSubmit", EventKind::PromptSubmit) => true,
            ("PreToolUse", EventKind::ToolStart(t)) => t.name == p["tool_name"],
            ("PostToolUse", EventKind::ToolEnd { tool: Some(t), ok }) => {
                *ok && t.name == p["tool_name"]
            }
            ("PostToolUseFailure", EventKind::ToolEnd { tool: Some(_), ok }) => {
                *ok == (p["is_interrupt"] == json!(true))
            }
            ("PermissionRequest", EventKind::PermissionWait) => true,
            ("Notification", EventKind::PermissionWait) => {
                p["notification_type"] == "permission_prompt"
            }
            ("SubagentStart", EventKind::SubagentStart { id })
            | ("SubagentStop", EventKind::SubagentStop { id }) => {
                id.as_deref() == p["agent_id"].as_str()
            }
            ("Stop", EventKind::Stop) => true,
            ("Interrupt", EventKind::Interrupt) => true,
            ("PreCompact", EventKind::Compact) => true,
            _ => false,
        };
        assert!(ok, "{name}: {:?}", ev.kind);
    }
}

#[test]
fn edit_fixture_yields_file_and_detail() {
    let req = fixture_request(&fx("PreToolUse.json"));
    let Some(EventKind::ToolStart(t)) = ClaudeConnector.parse(&req, NOW).map(|e| e.kind) else {
        panic!("not ToolStart");
    };
    assert_eq!(t.name, "Edit");
    assert_eq!(t.kind, ToolKind::Edit);
    assert_eq!(
        t.files,
        vec![PathBuf::from(
            "/Users/dev/agent-pet/spikes/out/hook-lab/src/lib.rs"
        )]
    );
    assert!(t.files[0].is_absolute());
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: Some("pub fn mul(a: i32, b: i32) -> i32 {".into()),
            new_text: Some("/// 두 수를 곱한다\npub fn mul(a: i32, b: i32) -> i32 {".into()),
            whole_file: false,
        })
    );
    assert_eq!(t.command, None);
}

#[test]
fn bash_fixture_yields_command() {
    let Some(EventKind::ToolStart(t)) = kind_of("PreToolUse.interactive.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.name, "Bash");
    assert_eq!(t.kind, ToolKind::Exec);
    assert_eq!(t.command.as_deref(), Some("cargo test 2>&1"));
    assert!(t.files.is_empty());
    assert_eq!(t.edit, None);
}

#[test]
fn pre_edit_detection() {
    let c = ClaudeConnector;
    assert!(c.is_pre_edit(&fixture_request(&fx("PreToolUse.json"))));
    // Read(서브에이전트), Bash
    assert!(!c.is_pre_edit(&fixture_request(&fx("PreToolUse.subagent.json"))));
    assert!(!c.is_pre_edit(&fixture_request(&fx("PreToolUse.interactive.json"))));
    // Edit이지만 수정 직전이 아님
    assert!(!c.is_pre_edit(&fixture_request(&fx("PostToolUse.json"))));
    assert!(!c.is_pre_edit(&fixture_request(&fx("PermissionRequest.json"))));
    // Write, MultiEdit, NotebookEdit
    for tool in ["Write", "MultiEdit", "NotebookEdit"] {
        let mut req = fixture_request(&fx("PreToolUse.json"));
        req.payload["tool_name"] = json!(tool);
        assert!(c.is_pre_edit(&req), "{tool}");
    }
}

#[test]
fn warning_stdout_format() {
    let c = ClaudeConnector;
    assert_eq!(c.capability(), Capability::Full);
    let text = "⚠ busypets: codex 세션이 src/lib.rs의 add를 고치는 중입니다. \"따옴표\"\n둘째 줄";
    let out = c.warning_stdout(text, &fixture_request(&fx("PreToolUse.json")));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v,
        json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "additionalContext": text } })
    );
    for key in ["permissionDecision", "decision", "continue"] {
        assert!(!out.contains(key), "{key}");
    }
}

#[test]
fn install_into_empty_home() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let c = ClaudeConnector;
    assert!(!c.is_installed(home.path(), exe));
    c.install(home.path(), exe).unwrap();
    assert_eq!(
        c.config_files(home.path()),
        vec![settings_path(home.path())]
    );
    let s = read_settings(home.path());
    let hooks = s["hooks"].as_object().unwrap();
    assert_eq!(hooks.len(), 13);
    let expected = hook_cmd(exe, AgentId::Claude, None);
    for (event, has_matcher) in EVENTS {
        let groups = s["hooks"][event].as_array().unwrap();
        assert_eq!(groups.len(), 1, "{event}");
        let g = &groups[0];
        assert_eq!(g.get("matcher").is_some(), has_matcher, "{event}");
        if has_matcher {
            assert_eq!(g["matcher"], "*", "{event}");
        }
        assert_eq!(
            g["hooks"],
            json!([{ "type": "command", "command": expected }]),
            "{event}"
        );
    }
    assert!(c.is_installed(home.path(), exe));
    assert!(c.has_entries(home.path()));
    assert!(
        !home
            .path()
            .join(".claude/settings.json.busypets.bak")
            .exists()
    );
}

#[test]
fn install_preserves_foreign_entries() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let original = write_settings(home.path(), &foreign_settings());
    ClaudeConnector.install(home.path(), exe).unwrap();

    let backup = home.path().join(".claude/settings.json.busypets.bak");
    assert_eq!(fs::read_to_string(backup).unwrap(), original);

    let s = read_settings(home.path());
    assert_eq!(s["model"], "opus");
    assert_eq!(s["permissions"], json!({ "allow": ["Bash(ls:*)"] }));
    assert_eq!(
        s["hooks"]["CustomEvent"],
        foreign_settings()["hooks"]["CustomEvent"]
    );
    assert_eq!(
        s["hooks"]["PreToolUse"][0],
        foreign_settings()["hooks"]["PreToolUse"][0]
    );
    assert_eq!(
        s["hooks"]["Stop"][0],
        foreign_settings()["hooks"]["Stop"][0]
    );
    assert_eq!(commands(&s, "PreToolUse").len(), 2);
    assert_eq!(ours(&s, "PreToolUse").len(), 1);
    assert_eq!(ours(&s, "Stop").len(), 1);
}

#[test]
fn install_is_idempotent() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/opt/busypets/busypets");
    write_settings(home.path(), &foreign_settings());
    let c = ClaudeConnector;
    c.install(home.path(), exe).unwrap();
    let path = settings_path(home.path());
    let first = fs::read(&path).unwrap();
    let first_mtime = fs::metadata(&path).unwrap().modified().unwrap();
    let backup = home.path().join(".claude/settings.json.busypets.bak");
    let first_backup = fs::read(&backup).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));

    c.install(home.path(), exe).unwrap();
    assert_eq!(fs::read(&path).unwrap(), first);
    assert_eq!(
        fs::metadata(&path).unwrap().modified().unwrap(),
        first_mtime
    );
    assert_eq!(fs::read(&backup).unwrap(), first_backup);
    let s = read_settings(home.path());
    for (event, _) in EVENTS {
        assert_eq!(ours(&s, event).len(), 1, "{event}");
    }
}

#[test]
fn reinstall_keeps_first_backup() {
    let home = tempfile::tempdir().unwrap();
    let original = write_settings(home.path(), &foreign_settings());
    let c = ClaudeConnector;
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    // 앱을 옮겨 다시 설치하면 파일은 바뀌지만, 백업은 우리 항목이 없던 처음 원본으로 남는다
    c.install(home.path(), Path::new("/New/busypets")).unwrap();
    let backup = home.path().join(".claude/settings.json.busypets.bak");
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);
    c.uninstall(home.path()).unwrap();
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);
}

#[test]
fn uninstall_removes_only_ours() {
    let home = tempfile::tempdir().unwrap();
    write_settings(home.path(), &foreign_settings());
    let c = ClaudeConnector;
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    // 다른 경로로 한 번 더(낡은 경로 항목이 섞인 상태도 지워져야 한다)
    c.install(home.path(), Path::new("/New/busypets")).unwrap();
    c.uninstall(home.path()).unwrap();

    let s = read_settings(home.path());
    assert_eq!(s, foreign_settings());
    assert!(!c.has_entries(home.path()));
    // 지울 것이 없으면 그대로 둔다
    c.uninstall(home.path()).unwrap();
    assert_eq!(read_settings(home.path()), foreign_settings());

    // 설정 파일이 없어도 오류가 아니다
    let empty = tempfile::tempdir().unwrap();
    c.uninstall(empty.path()).unwrap();
    assert!(!settings_path(empty.path()).exists());
}

#[test]
fn has_entries_ignores_path() {
    let home = tempfile::tempdir().unwrap();
    let c = ClaudeConnector;
    write_settings(home.path(), &foreign_settings());
    assert!(!c.has_entries(home.path()));

    let old = hook_cmd(Path::new("/Old/busypets"), AgentId::Claude, None);
    let mut s = foreign_settings();
    s["hooks"]["SessionStart"] =
        json!([{ "matcher": "*", "hooks": [{ "type": "command", "command": old }] }]);
    write_settings(home.path(), &s);
    assert!(c.has_entries(home.path()));
    assert!(!c.is_installed(home.path(), Path::new("/New/busypets")));
    assert!(!c.is_installed(home.path(), Path::new("/Old/busypets")));

    let empty = tempfile::tempdir().unwrap();
    assert!(!c.has_entries(empty.path()));
}

#[test]
fn install_replaces_stale_path_entries() {
    let home = tempfile::tempdir().unwrap();
    let c = ClaudeConnector;
    write_settings(home.path(), &foreign_settings());
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    let new = Path::new("/New/busypets");
    c.install(home.path(), new).unwrap();

    let s = read_settings(home.path());
    let expected = hook_cmd(new, AgentId::Claude, None);
    for (event, _) in EVENTS {
        assert_eq!(ours(&s, event), vec![expected.clone()], "{event}");
    }
    assert!(!serde_json::to_string(&s).unwrap().contains("/Old/busypets"));
    assert_eq!(commands(&s, "PreToolUse").len(), 2);
    assert!(c.is_installed(home.path(), new));
}

#[test]
fn hook_cmd_survives_missing_binary() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no such dir/busypets");
    let cmd = hook_cmd(&missing, AgentId::Claude, None);
    assert_eq!(
        cmd,
        format!(
            "\"{}\" hook --agent claude 2>/dev/null || true # busypets-hook",
            missing.display()
        )
    );
    assert_eq!(
        hook_cmd(
            Path::new("/x/busypets"),
            AgentId::Copilot,
            Some("preToolUse")
        ),
        "\"/x/busypets\" hook --agent copilot --event preToolUse 2>/dev/null || true # busypets-hook"
    );
    for cmd in [
        cmd,
        hook_cmd(
            Path::new("/nope/$HOME/`x`/\"q\"/busypets"),
            AgentId::Copilot,
            Some("sessionEnd"),
        ),
    ] {
        let out = Command::new("sh").arg("-c").arg(&cmd).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{cmd}");
        assert!(out.stdout.is_empty(), "{cmd}");
        assert!(
            out.stderr.is_empty(),
            "{cmd}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn headless_flag() {
    let c = ClaudeConnector;
    let headless = fx("PreToolUse.json");
    let req = fixture_request(&headless);
    assert_eq!(req.env["CLAUDE_CODE_ENTRYPOINT"], "sdk-cli");
    assert_eq!(
        c.interactive(&req, parent_cmd(&headless).as_deref()),
        Some(false)
    );

    let interactive = fx("PreToolUse.interactive.json");
    let req = fixture_request(&interactive);
    assert_eq!(req.env["CLAUDE_CODE_ENTRYPOINT"], "cli");
    assert_eq!(
        c.interactive(&req, parent_cmd(&interactive).as_deref()),
        Some(true)
    );

    let mut req = fixture_request(&interactive);
    req.env.clear();
    assert_eq!(
        c.interactive(&req, parent_cmd(&interactive).as_deref()),
        None
    );
    // CLAUDE_CODE_SESSION_ATTENDED는 쓰지 않는다
    req.env
        .insert("CLAUDE_CODE_SESSION_ATTENDED".into(), "1".into());
    assert_eq!(c.interactive(&req, None), None);
}

// ---- Claude 전용 ----

#[test]
fn subagent_fixture_is_from_subagent() {
    let path = fx("PreToolUse.subagent.json");
    let rec = read_record(&path);
    let ev = ClaudeConnector.parse(&fixture_request(&path), NOW).unwrap();
    assert!(ev.from_subagent);
    assert_eq!(ev.key.id, rec["input"]["session_id"].as_str().unwrap());
    let EventKind::ToolStart(t) = ev.kind else {
        panic!("not ToolStart")
    };
    assert_eq!(t.kind, ToolKind::Read);

    let ev = ClaudeConnector
        .parse(&fixture_request(&fx("PreToolUse.json")), NOW)
        .unwrap();
    assert!(!ev.from_subagent);
}

#[test]
fn interrupt_fixture_maps_to_interrupt() {
    assert_eq!(kind_of("Interrupt.json"), Some(EventKind::Interrupt));
}

#[test]
fn clear_fixtures_carry_reason_and_source() {
    assert_eq!(
        kind_of("SessionEnd.clear.json"),
        Some(EventKind::SessionEnd {
            reason: Some("clear".into())
        })
    );
    assert_eq!(
        kind_of("SessionStart.clear.json"),
        Some(EventKind::SessionStart {
            source: Some("clear".into())
        })
    );
}

#[test]
fn notification_only_permission_prompt_waits() {
    let path = fx("Notification.permission_prompt.json");
    assert_eq!(
        kind_of("Notification.permission_prompt.json"),
        Some(EventKind::PermissionWait)
    );
    let mut req = fixture_request(&path);
    req.payload["notification_type"] = json!("idle_prompt");
    assert_eq!(ClaudeConnector.parse(&req, NOW), None);
}

#[test]
fn connector_identity() {
    let c = ClaudeConnector;
    assert_eq!(c.id(), AgentId::Claude);
    assert_eq!(c.display_name(), "Claude Code");
    assert_eq!(c.post_install_note(), None);
    let all = pet_agents::all_connectors();
    assert_eq!(all[0].id(), AgentId::Claude);
}

#[test]
fn interrupted_failure_is_not_error() {
    let mut req = fixture_request(&fx("PostToolUseFailure.json"));
    assert!(matches!(
        ClaudeConnector.parse(&req, NOW).unwrap().kind,
        EventKind::ToolEnd { ok: false, .. }
    ));
    req.payload["is_interrupt"] = json!(true);
    assert!(matches!(
        ClaudeConnector.parse(&req, NOW).unwrap().kind,
        EventKind::ToolEnd { ok: true, .. }
    ));
}
