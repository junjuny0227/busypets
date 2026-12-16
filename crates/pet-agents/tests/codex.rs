//! Codex CLI 연결부. 공통 테스트 13개와 Codex 전용 6개.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{all_fixtures, event_of, fixture_path, fixture_request, parent_cmd, read_record};
use pet_agents::codex::CodexConnector;
use pet_agents::{Capability, Connector, HOOK_MARKER, hook_cmd};
use pet_core::event::{AgentId, EditDetail, EventKind, ToolKind};
use serde_json::{Value, json};

const NOW: u64 = 1_765_000_000_000;

const CWD: &str = "/Users/dev/agent-pet/spikes/out/hook-lab";

/// 설치하는 이벤트 10개와 matcher 유무.
const EVENTS: [(&str, bool); 10] = [
    ("SessionStart", true),
    ("SessionEnd", true),
    ("UserPromptSubmit", false),
    ("PreToolUse", true),
    ("PermissionRequest", true),
    ("PostToolUse", true),
    ("SubagentStart", true),
    ("SubagentStop", true),
    ("Stop", false),
    ("Interrupt", false),
];

fn fx(name: &str) -> PathBuf {
    fixture_path("codex", name)
}

fn hooks_path(home: &Path) -> PathBuf {
    home.join(".codex/hooks.json")
}

fn read_hooks(home: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(hooks_path(home)).unwrap()).unwrap()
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

fn foreign_hooks() -> Value {
    json!({
        "hooks": {
            "PreToolUse": [
                { "matcher": "Bash", "hooks": [{ "type": "command", "command": "~/bin/guard.sh" }] }
            ],
            "Stop": [
                { "hooks": [{ "type": "command", "command": "say done" }] }
            ],
            "PostCompact": [
                { "hooks": [{ "type": "command", "command": "echo compacted", "timeout": 5 }] }
            ]
        }
    })
}

fn write_hooks(home: &Path, v: &Value) -> String {
    let path = hooks_path(home);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = serde_json::to_string_pretty(v).unwrap();
    fs::write(&path, &text).unwrap();
    text
}

fn kind_of(name: &str) -> Option<EventKind> {
    CodexConnector
        .parse(&fixture_request(&fx(name)), NOW)
        .map(|e| e.kind)
}

// ---- 공통 테스트 13개 ----

#[test]
fn parses_all_fixtures() {
    let files = all_fixtures("codex");
    assert_eq!(files.len(), 20);
    for path in files {
        let req = fixture_request(&path);
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let ev = CodexConnector.parse(&req, NOW);
        if event_of(&path) == "PostCompact" {
            assert_eq!(ev, None, "{name}");
            continue;
        }
        let ev = ev.unwrap_or_else(|| panic!("{name}: None"));
        assert_eq!(ev.key.agent, AgentId::Codex, "{name}");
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
            ("PermissionRequest", EventKind::PermissionWait) => true,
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
    let Some(EventKind::ToolStart(t)) = kind_of("PreToolUse.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.name, "apply_patch");
    assert_eq!(t.kind, ToolKind::Edit);
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("src/lib.rs")]);
    assert!(t.files[0].is_absolute());
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: Some("pub fn add(a: i32, b: i32) -> i32 {".into()),
            new_text: Some("/// 두 수를 더한다\npub fn add(a: i32, b: i32) -> i32 {".into()),
            whole_file: false,
        })
    );
    assert_eq!(t.command, None);
}

#[test]
fn bash_fixture_yields_command() {
    let Some(EventKind::ToolStart(t)) = kind_of("PreToolUse.subagent.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.name, "Bash");
    assert_eq!(t.kind, ToolKind::Exec);
    assert_eq!(t.command.as_deref(), Some("wc -l src/lib.rs"));
    assert!(t.files.is_empty());
    assert_eq!(t.edit, None);
}

#[test]
fn pre_edit_detection() {
    let c = CodexConnector;
    assert!(c.is_pre_edit(&fixture_request(&fx("PreToolUse.json"))));
    assert!(c.is_pre_edit(&fixture_request(&fx("PreToolUse.interactive.json"))));
    // Bash, 서브에이전트 도구
    assert!(!c.is_pre_edit(&fixture_request(&fx("PreToolUse.subagent.json"))));
    assert!(!c.is_pre_edit(&fixture_request(&fx("PreToolUse.spawn_agent.json"))));
    // apply_patch지만 수정 직전이 아님
    assert!(!c.is_pre_edit(&fixture_request(&fx("PostToolUse.json"))));
    assert!(!c.is_pre_edit(&fixture_request(&fx("PermissionRequest.json"))));
}

#[test]
fn warning_stdout_format() {
    let c = CodexConnector;
    assert_eq!(c.capability(), Capability::Full);
    let text = "⚠ busypets: claude 세션이 src/lib.rs의 add를 고치는 중입니다. \"따옴표\"\n둘째 줄";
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
    let c = CodexConnector;
    assert!(!c.is_installed(home.path(), exe));
    c.install(home.path(), exe).unwrap();
    assert_eq!(c.config_files(home.path()), vec![hooks_path(home.path())]);
    let s = read_hooks(home.path());
    let hooks = s["hooks"].as_object().unwrap();
    assert_eq!(hooks.len(), 10);
    let expected = hook_cmd(exe, AgentId::Codex, None);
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
    for event in ["PreCompact", "PostCompact"] {
        assert!(hooks.get(event).is_none(), "{event}");
    }
    assert!(c.is_installed(home.path(), exe));
    assert!(c.has_entries(home.path()));
    // config.toml은 만들지도 건드리지도 않는다
    let entries: Vec<String> = fs::read_dir(home.path().join(".codex"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(entries, vec!["hooks.json".to_owned()]);
}

#[test]
fn install_preserves_foreign_entries() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let original = write_hooks(home.path(), &foreign_hooks());
    let config = home.path().join(".codex/config.toml");
    let config_text =
        "model = \"gpt\"\n# 사용자 주석\n[hooks.state.\"x\"]\ntrusted_hash = \"abc\"\n";
    fs::write(&config, config_text).unwrap();
    CodexConnector.install(home.path(), exe).unwrap();

    let backup = home.path().join(".codex/hooks.json.busypets.bak");
    assert_eq!(fs::read_to_string(backup).unwrap(), original);
    assert_eq!(fs::read_to_string(&config).unwrap(), config_text);

    let s = read_hooks(home.path());
    let foreign = foreign_hooks();
    assert_eq!(s["hooks"]["PostCompact"], foreign["hooks"]["PostCompact"]);
    assert_eq!(
        s["hooks"]["PreToolUse"][0],
        foreign["hooks"]["PreToolUse"][0]
    );
    assert_eq!(s["hooks"]["Stop"][0], foreign["hooks"]["Stop"][0]);
    assert_eq!(commands(&s, "PreToolUse").len(), 2);
    assert_eq!(ours(&s, "PreToolUse").len(), 1);
    assert_eq!(ours(&s, "Stop").len(), 1);
    assert!(ours(&s, "PostCompact").is_empty());
}

#[test]
fn install_is_idempotent() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/opt/busypets/busypets");
    write_hooks(home.path(), &foreign_hooks());
    let c = CodexConnector;
    c.install(home.path(), exe).unwrap();
    let path = hooks_path(home.path());
    let first = fs::read(&path).unwrap();
    let first_mtime = fs::metadata(&path).unwrap().modified().unwrap();
    let backup = home.path().join(".codex/hooks.json.busypets.bak");
    let first_backup = fs::read(&backup).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));

    c.install(home.path(), exe).unwrap();
    assert_eq!(fs::read(&path).unwrap(), first);
    assert_eq!(
        fs::metadata(&path).unwrap().modified().unwrap(),
        first_mtime
    );
    assert_eq!(fs::read(&backup).unwrap(), first_backup);
    let s = read_hooks(home.path());
    for (event, _) in EVENTS {
        assert_eq!(ours(&s, event).len(), 1, "{event}");
    }
}

#[test]
fn uninstall_removes_only_ours() {
    let home = tempfile::tempdir().unwrap();
    write_hooks(home.path(), &foreign_hooks());
    let c = CodexConnector;
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    c.install(home.path(), Path::new("/New/busypets")).unwrap();
    c.uninstall(home.path()).unwrap();

    assert_eq!(read_hooks(home.path()), foreign_hooks());
    assert!(!c.has_entries(home.path()));
    c.uninstall(home.path()).unwrap();
    assert_eq!(read_hooks(home.path()), foreign_hooks());

    let empty = tempfile::tempdir().unwrap();
    c.uninstall(empty.path()).unwrap();
    assert!(!hooks_path(empty.path()).exists());
}

#[test]
fn has_entries_ignores_path() {
    let home = tempfile::tempdir().unwrap();
    let c = CodexConnector;
    write_hooks(home.path(), &foreign_hooks());
    assert!(!c.has_entries(home.path()));

    let old = hook_cmd(Path::new("/Old/busypets"), AgentId::Codex, None);
    let mut s = foreign_hooks();
    s["hooks"]["SessionStart"] =
        json!([{ "matcher": "*", "hooks": [{ "type": "command", "command": old }] }]);
    write_hooks(home.path(), &s);
    assert!(c.has_entries(home.path()));
    assert!(!c.is_installed(home.path(), Path::new("/New/busypets")));
    assert!(!c.is_installed(home.path(), Path::new("/Old/busypets")));

    let empty = tempfile::tempdir().unwrap();
    assert!(!c.has_entries(empty.path()));
}

#[test]
fn install_replaces_stale_path_entries() {
    let home = tempfile::tempdir().unwrap();
    let c = CodexConnector;
    write_hooks(home.path(), &foreign_hooks());
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    let new = Path::new("/New/busypets");
    c.install(home.path(), new).unwrap();

    let s = read_hooks(home.path());
    let expected = hook_cmd(new, AgentId::Codex, None);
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
    let cmd = hook_cmd(&missing, AgentId::Codex, None);
    assert_eq!(
        cmd,
        format!(
            "\"{}\" hook --agent codex 2>/dev/null || true # busypets-hook",
            missing.display()
        )
    );
    let out = Command::new("sh").arg("-c").arg(&cmd).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{cmd}");
    assert!(out.stdout.is_empty(), "{cmd}");
    assert!(
        out.stderr.is_empty(),
        "{cmd}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn headless_flag() {
    let c = CodexConnector;
    let mut req = fixture_request(&fx("SessionStart.interactive.json"));

    // 세션 기록 첫 줄(실측): exec → 헤드리스, 대화형 TUI → 대화형. parent_args보다 먼저 본다.
    // 대화형 TUI는 app-server 데몬을 거쳐 `source`가 "vscode"라 `originator` "codex-tui"로 정한다.
    let head = |name: &str| -> Value {
        let text = std::fs::read_to_string(fx(name)).unwrap();
        assert_eq!(text.lines().count(), 1, "{name}");
        serde_json::from_str(&text).unwrap()
    };
    let cli = head("transcript-head.cli.jsonl");
    assert_eq!(cli["type"], "session_meta");
    assert_eq!(cli["payload"]["source"], "vscode");
    assert_eq!(cli["payload"]["originator"], "codex-tui");
    let exec = head("transcript-head.exec.jsonl");
    assert_eq!(exec["payload"]["source"], "exec");
    assert_eq!(exec["payload"]["originator"], "codex_exec");
    req.payload["transcript_path"] = json!(fx("transcript-head.exec.jsonl"));
    assert_eq!(
        c.interactive(&req, Some("/Users/dev/.local/bin/codex -c x=y")),
        Some(false)
    );
    req.payload["transcript_path"] = json!(fx("transcript-head.cli.jsonl"));
    assert_eq!(
        c.interactive(&req, Some("/Users/dev/.local/bin/codex exec --json")),
        Some(true)
    );

    // 파일 없음 → parent_args의 하위 명령
    req.payload["transcript_path"] = json!("/nonexistent/rollout.jsonl");
    let exec = fx("SessionStart.json");
    assert_eq!(
        parent_cmd(&exec).as_deref(),
        Some("/Users/dev/.local/bin/codex exec --json")
    );
    assert_eq!(
        c.interactive(&req, parent_cmd(&exec).as_deref()),
        Some(false)
    );
    // 대화형 명령줄은 판단하지 않는다
    let tui = fx("SessionStart.interactive.json");
    assert_eq!(c.interactive(&req, parent_cmd(&tui).as_deref()), None);

    // 둘 다 없음
    assert_eq!(c.interactive(&req, None), None);
    req.payload
        .as_object_mut()
        .unwrap()
        .remove("transcript_path");
    assert_eq!(c.interactive(&req, None), None);
}

// ---- Codex 전용 ----

#[test]
fn apply_patch_extracts_paths_and_hunk() {
    let Some(EventKind::ToolStart(t)) = kind_of("PreToolUse.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("src/lib.rs")]);
    let rec = read_record(&fx("PreToolUse.json"));
    assert!(
        rec["input"]["tool_input"]["command"]
            .as_str()
            .unwrap()
            .contains("*** Update File: src/lib.rs")
    );
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: Some("pub fn add(a: i32, b: i32) -> i32 {".into()),
            new_text: Some("/// 두 수를 더한다\npub fn add(a: i32, b: i32) -> i32 {".into()),
            whole_file: false,
        })
    );

    // Add, Update+Move, Delete가 섞인 패치. EditDetail은 첫 Update의 첫 @@ 덩어리.
    let patch = [
        "*** Begin Patch",
        "*** Add File: src/new.rs",
        "+pub fn new() {}",
        "*** Update File: src/old.rs",
        "*** Move to: src/moved.rs",
        "@@ fn first",
        " fn first() {",
        "-    1",
        "+    2",
        " }",
        "@@ fn second",
        "-    3",
        "+    4",
        "*** Delete File: /abs/gone.rs",
        "*** End Patch",
    ]
    .join("\n");
    let mut req = fixture_request(&fx("PreToolUse.json"));
    req.payload["tool_input"]["command"] = json!(patch);
    let Some(EventKind::ToolStart(t)) = CodexConnector.parse(&req, NOW).map(|e| e.kind) else {
        panic!("not ToolStart");
    };
    let cwd = PathBuf::from(CWD);
    assert_eq!(
        t.files,
        vec![
            cwd.join("src/new.rs"),
            cwd.join("src/old.rs"),
            cwd.join("src/moved.rs"),
            PathBuf::from("/abs/gone.rs"),
        ]
    );
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: Some("fn first() {\n    1\n}".into()),
            new_text: Some("fn first() {\n    2\n}".into()),
            whole_file: false,
        })
    );

    // Add만 있으면 파일 전체
    req.payload["tool_input"]["command"] =
        json!("*** Begin Patch\n*** Add File: a.txt\n+one\n+two\n*** End Patch\n");
    let Some(EventKind::ToolStart(t)) = CodexConnector.parse(&req, NOW).map(|e| e.kind) else {
        panic!("not ToolStart");
    };
    assert_eq!(t.files, vec![cwd.join("a.txt")]);
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: None,
            new_text: Some("one\ntwo".into()),
            whole_file: true,
        })
    );
}

#[test]
fn post_tool_use_is_never_failure() {
    let rec = read_record(&fx("PostToolUse.bash-exit101.json"));
    // `cargo test`가 101로 끝났지만 Codex는 실패 이벤트 없이 PostToolUse만 보낸다(c6).
    assert_eq!(rec["input"]["tool_input"]["command"], "cargo test");
    let Some(EventKind::ToolEnd { tool: Some(t), ok }) = kind_of("PostToolUse.bash-exit101.json")
    else {
        panic!("not ToolEnd");
    };
    assert!(ok);
    assert_eq!(t.kind, ToolKind::Exec);
    assert!(matches!(
        kind_of("PostToolUse.json"),
        Some(EventKind::ToolEnd { ok: true, .. })
    ));
}

#[test]
fn interrupt_fixtures_map_to_interrupt() {
    assert_eq!(kind_of("Interrupt.json"), Some(EventKind::Interrupt));
    assert_eq!(kind_of("Interrupt.esc.json"), Some(EventKind::Interrupt));
}

#[test]
fn subagent_tool_is_from_subagent() {
    let path = fx("PreToolUse.subagent.json");
    let rec = read_record(&path);
    let ev = CodexConnector.parse(&fixture_request(&path), NOW).unwrap();
    assert!(ev.from_subagent);
    assert_eq!(ev.key.id, rec["input"]["session_id"].as_str().unwrap());

    // 서브에이전트를 띄우는 도구 자체는 부모의 Other
    let ev = CodexConnector
        .parse(&fixture_request(&fx("PreToolUse.spawn_agent.json")), NOW)
        .unwrap();
    assert!(!ev.from_subagent);
    let EventKind::ToolStart(t) = ev.kind else {
        panic!("not ToolStart")
    };
    assert_eq!(t.kind, ToolKind::Other);
}

#[test]
fn post_compact_is_ignored() {
    assert_eq!(kind_of("PostCompact.json"), None);
    assert_eq!(kind_of("PreCompact.json"), Some(EventKind::Compact));
}

#[test]
fn post_install_note_mentions_hooks_trust() {
    let note = CodexConnector.post_install_note().unwrap();
    assert!(note.contains("Hooks need review"), "{note}");
    assert!(note.contains("Source"), "{note}");
    assert!(note.contains("~/.codex/hooks.json"), "{note}");
    assert!(note.contains("trust them again"), "{note}");
    assert!(note.is_ascii(), "{note}");
}

#[test]
fn connector_identity() {
    let c = CodexConnector;
    assert_eq!(c.id(), AgentId::Codex);
    assert_eq!(c.display_name(), "Codex CLI");
    let ids: Vec<AgentId> = pet_agents::all_connectors()
        .iter()
        .map(|c| c.id())
        .collect();
    assert_eq!(&ids[..2], &[AgentId::Claude, AgentId::Codex]);
}
