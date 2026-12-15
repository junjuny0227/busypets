//! Gemini CLI 연결부. 공통 테스트 13개와 Gemini 전용 2개.
//!
//! 문서 기준, 실측 대기: Gemini CLI를 설치해 실측하지 않았다(결과 문서 "Gemini CLI: 문서 확인").
//! fixture는 gemini-cli `docs/hooks/reference.md`와 소스의 필드로 손으로 만들었다.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{all_fixtures, event_of, fixture_path, fixture_request, parent_cmd, read_record};
use pet_agents::gemini::GeminiConnector;
use pet_agents::{Capability, Connector, HOOK_MARKER, hook_cmd};
use pet_core::event::{AgentId, EditDetail, EventKind, ToolKind};
use serde_json::{Value, json};

const NOW: u64 = 1_765_000_000_000;

const CWD: &str = "/Users/dev/hook-lab";

/// 설치하는 이벤트 8개와 matcher 유무(도구 이벤트만 matcher).
const EVENTS: [(&str, bool); 8] = [
    ("SessionStart", false),
    ("SessionEnd", false),
    ("BeforeAgent", false),
    ("AfterAgent", false),
    ("BeforeTool", true),
    ("AfterTool", true),
    ("Notification", false),
    ("PreCompress", false),
];

const WARNING: &str = "⚠ busypets: claude 세션이 src/lib.rs의 add를 고치는 중입니다.";

fn fx(name: &str) -> PathBuf {
    fixture_path("gemini", name)
}

fn settings_path(home: &Path) -> PathBuf {
    home.join(".gemini/settings.json")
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

/// 사용자 설정: 다른 키, `hooksConfig`, 다른 hook, `hooks` 안의 옛 설정 키(`enabled`).
fn foreign_settings() -> Value {
    json!({
        "theme": "GitHub",
        "general": { "vimMode": true },
        "hooksConfig": { "enabled": true, "disabled": ["slow-hook"] },
        "hooks": {
            "enabled": true,
            "BeforeTool": [
                {
                    "matcher": "write_file|replace",
                    "hooks": [{ "name": "security-check", "type": "command", "command": "~/bin/guard.sh", "timeout": 5000 }]
                }
            ],
            "AfterAgent": [
                { "hooks": [{ "name": "notify", "type": "command", "command": "say done" }] }
            ],
            "BeforeModel": [
                { "hooks": [{ "type": "command", "command": "echo model" }] }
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
    GeminiConnector
        .parse(&fixture_request(&fx(name)), NOW)
        .map(|e| e.kind)
}

// ---- 공통 테스트 13개 ----

#[test]
fn parses_all_fixtures() {
    let files = all_fixtures("gemini");
    assert_eq!(files.len(), 14);
    let mut events: Vec<String> = files.iter().map(|p| event_of(p)).collect();
    events.dedup();
    let mut want: Vec<&str> = EVENTS.iter().map(|(e, _)| *e).collect();
    want.sort();
    assert_eq!(events, want, "이벤트마다 fixture가 있다");
    for path in files {
        let rec = read_record(&path);
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        assert_eq!(rec["_note"], "문서 기준, 실측 대기", "{name}");
        let req = fixture_request(&path);
        let ev = GeminiConnector
            .parse(&req, NOW)
            .unwrap_or_else(|| panic!("{name}: None"));
        let p = &req.payload;
        assert_eq!(p["hook_event_name"], event_of(&path), "{name}");
        assert_eq!(ev.key.agent, AgentId::Gemini, "{name}");
        assert_eq!(ev.key.id, p["session_id"].as_str().unwrap(), "{name}");
        assert_eq!(ev.at_ms, NOW, "{name}");
        assert_eq!(ev.ppid, req.ppid, "{name}");
        assert_eq!(ev.interactive, None, "{name}");
        assert!(!ev.from_subagent, "{name}");
        assert!(ev.creates_session, "{name}");
        assert_eq!(ev.cwd, PathBuf::from(p["cwd"].as_str().unwrap()), "{name}");
        let agent_tool = p["tool_name"] == "invoke_agent";
        let ok = match (event_of(&path).as_str(), &ev.kind) {
            ("SessionStart", EventKind::SessionStart { source }) => {
                source.as_deref() == p["source"].as_str()
            }
            ("SessionEnd", EventKind::SessionEnd { reason }) => {
                reason.as_deref() == p["reason"].as_str()
            }
            ("BeforeAgent", EventKind::PromptSubmit) => true,
            ("BeforeTool", EventKind::SubagentStart { id: None }) => agent_tool,
            ("BeforeTool", EventKind::ToolStart(t)) => !agent_tool && t.name == p["tool_name"],
            ("AfterTool", EventKind::SubagentStop { id: None }) => agent_tool,
            ("AfterTool", EventKind::ToolEnd { tool: Some(t), ok }) => {
                !agent_tool && *ok && t.name == p["tool_name"]
            }
            ("Notification", EventKind::PermissionWait) => true,
            ("AfterAgent", EventKind::Stop) => true,
            ("PreCompress", EventKind::Compact) => true,
            _ => false,
        };
        assert!(ok, "{name}: {:?}", ev.kind);
    }
}

#[test]
fn edit_fixture_yields_file_and_detail() {
    let Some(EventKind::ToolStart(t)) = kind_of("BeforeTool.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.name, "replace");
    assert_eq!(t.kind, ToolKind::Edit);
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("src/lib.rs")]);
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: Some("pub fn add(a: i32, b: i32) -> i32 {".into()),
            new_text: Some("/// 두 수를 더한다\npub fn add(a: i32, b: i32) -> i32 {".into()),
            whole_file: false,
        })
    );
    assert_eq!(t.command, None);

    // write_file은 파일 전체
    let Some(EventKind::ToolStart(t)) = kind_of("BeforeTool.write_file.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Edit);
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("notes.md")]);
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: None,
            new_text: Some("# 메모\n".into()),
            whole_file: true,
        })
    );

    // 상대 경로는 cwd와 합친다
    let mut req = fixture_request(&fx("BeforeTool.json"));
    req.payload["tool_input"]["file_path"] = json!("src/main.rs");
    let Some(EventKind::ToolStart(t)) = GeminiConnector.parse(&req, NOW).map(|e| e.kind) else {
        panic!("not ToolStart");
    };
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("src/main.rs")]);
}

#[test]
fn bash_fixture_yields_command() {
    let Some(EventKind::ToolStart(t)) = kind_of("BeforeTool.run_shell_command.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.name, "run_shell_command");
    assert_eq!(t.kind, ToolKind::Exec);
    assert_eq!(t.command.as_deref(), Some("cargo test"));
    assert!(t.files.is_empty());
    assert_eq!(t.edit, None);

    let Some(EventKind::ToolStart(t)) = kind_of("BeforeTool.read_file.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Read);
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("src/lib.rs")]);

    let mut req = fixture_request(&fx("BeforeTool.read_file.json"));
    req.payload["tool_name"] = json!("read_many_files");
    req.payload["tool_input"] = json!({ "include": ["src/**/*.rs"] });
    let Some(EventKind::ToolStart(t)) = GeminiConnector.parse(&req, NOW).map(|e| e.kind) else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Read);

    req.payload["tool_name"] = json!("google_web_search");
    req.payload["tool_input"] = json!({ "query": "rust" });
    let Some(EventKind::ToolStart(t)) = GeminiConnector.parse(&req, NOW).map(|e| e.kind) else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Other);
}

#[test]
fn pre_edit_detection() {
    let c = GeminiConnector;
    assert!(c.is_pre_edit(&fixture_request(&fx("BeforeTool.json"))));
    assert!(c.is_pre_edit(&fixture_request(&fx("BeforeTool.write_file.json"))));
    for name in [
        "BeforeTool.read_file.json",
        "BeforeTool.run_shell_command.json",
        "BeforeTool.invoke_agent.json",
        // 수정 도구지만 수정 직전이 아님
        "AfterTool.json",
        "Notification.json",
    ] {
        assert!(!c.is_pre_edit(&fixture_request(&fx(name))), "{name}");
    }
}

/// 문서 기준: BeforeTool에 막지 않고 컨텍스트를 넣는 필드가 없다. 늘 빈 문자열.
#[test]
fn warning_stdout_format() {
    let c = GeminiConnector;
    assert_eq!(c.capability(), Capability::NoWarning);
    for name in ["BeforeTool.json", "AfterTool.json", "BeforeAgent.json"] {
        let req = fixture_request(&fx(name));
        assert_eq!(c.warning_stdout(WARNING, &req), "", "{name}");
        assert_eq!(c.warning_stdout("", &req), "", "{name}");
    }
}

#[test]
fn install_into_empty_home() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let c = GeminiConnector;
    assert!(!c.is_installed(home.path(), exe));
    c.install(home.path(), exe).unwrap();
    assert_eq!(
        c.config_files(home.path()),
        vec![settings_path(home.path())]
    );
    let s = read_settings(home.path());
    assert_eq!(s.as_object().unwrap().len(), 1, "hooks만 넣는다: {s}");
    let hooks = s["hooks"].as_object().unwrap();
    assert_eq!(hooks.len(), 8);
    let expected = hook_cmd(exe, AgentId::Gemini, None);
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
            json!([{ "name": "busypets", "type": "command", "command": expected }]),
            "{event}"
        );
    }
    for event in ["BeforeModel", "AfterModel", "BeforeToolSelection"] {
        assert!(hooks.get(event).is_none(), "{event}");
    }
    assert!(s.get("hooksConfig").is_none());
    assert!(c.is_installed(home.path(), exe));
    assert!(c.has_entries(home.path()));
}

#[test]
fn install_preserves_foreign_entries() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let original = write_settings(home.path(), &foreign_settings());
    GeminiConnector.install(home.path(), exe).unwrap();

    let backup = home.path().join(".gemini/settings.json.busypets.bak");
    assert_eq!(fs::read_to_string(backup).unwrap(), original);

    let s = read_settings(home.path());
    let foreign = foreign_settings();
    for key in ["theme", "general", "hooksConfig"] {
        assert_eq!(s[key], foreign[key], "{key}");
    }
    assert_eq!(s["hooks"]["enabled"], true);
    assert_eq!(s["hooks"]["BeforeModel"], foreign["hooks"]["BeforeModel"]);
    assert_eq!(
        s["hooks"]["BeforeTool"][0],
        foreign["hooks"]["BeforeTool"][0]
    );
    assert_eq!(
        s["hooks"]["AfterAgent"][0],
        foreign["hooks"]["AfterAgent"][0]
    );
    assert_eq!(commands(&s, "BeforeTool").len(), 2);
    assert_eq!(ours(&s, "BeforeTool").len(), 1);
    assert_eq!(ours(&s, "AfterAgent").len(), 1);
    assert!(ours(&s, "BeforeModel").is_empty());
}

#[test]
fn install_is_idempotent() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/opt/busypets/busypets");
    write_settings(home.path(), &foreign_settings());
    let c = GeminiConnector;
    c.install(home.path(), exe).unwrap();
    let path = settings_path(home.path());
    let first = fs::read(&path).unwrap();
    let first_mtime = fs::metadata(&path).unwrap().modified().unwrap();
    let backup = home.path().join(".gemini/settings.json.busypets.bak");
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
fn uninstall_removes_only_ours() {
    let home = tempfile::tempdir().unwrap();
    write_settings(home.path(), &foreign_settings());
    let c = GeminiConnector;
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    c.install(home.path(), Path::new("/New/busypets")).unwrap();
    c.uninstall(home.path()).unwrap();

    assert_eq!(read_settings(home.path()), foreign_settings());
    assert!(!c.has_entries(home.path()));
    c.uninstall(home.path()).unwrap();
    assert_eq!(read_settings(home.path()), foreign_settings());

    let empty = tempfile::tempdir().unwrap();
    c.uninstall(empty.path()).unwrap();
    assert!(!settings_path(empty.path()).exists());
}

#[test]
fn has_entries_ignores_path() {
    let home = tempfile::tempdir().unwrap();
    let c = GeminiConnector;
    write_settings(home.path(), &foreign_settings());
    assert!(!c.has_entries(home.path()));

    let old = hook_cmd(Path::new("/Old/busypets"), AgentId::Gemini, None);
    let mut s = foreign_settings();
    s["hooks"]["SessionStart"] =
        json!([{ "hooks": [{ "name": "busypets", "type": "command", "command": old }] }]);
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
    let c = GeminiConnector;
    write_settings(home.path(), &foreign_settings());
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    let new = Path::new("/New/busypets");
    c.install(home.path(), new).unwrap();

    let s = read_settings(home.path());
    let expected = hook_cmd(new, AgentId::Gemini, None);
    for (event, _) in EVENTS {
        assert_eq!(ours(&s, event), vec![expected.clone()], "{event}");
    }
    assert!(!serde_json::to_string(&s).unwrap().contains("/Old/busypets"));
    assert_eq!(commands(&s, "BeforeTool").len(), 2);
    assert!(c.is_installed(home.path(), new));
}

#[test]
fn hook_cmd_survives_missing_binary() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no such dir/busypets");
    let cmd = hook_cmd(&missing, AgentId::Gemini, None);
    assert_eq!(
        cmd,
        format!(
            "\"{}\" hook --agent gemini 2>/dev/null || true # busypets-hook",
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

/// 문서에 헤드리스 신호가 없다. 늘 None(Tracker의 10초 대안).
#[test]
fn headless_flag() {
    let c = GeminiConnector;
    for path in all_fixtures("gemini") {
        let req = fixture_request(&path);
        assert_eq!(c.interactive(&req, None), None);
        assert_eq!(c.interactive(&req, parent_cmd(&path).as_deref()), None);
    }
    let req = fixture_request(&fx("BeforeAgent.json"));
    for args in [
        "/opt/homebrew/bin/gemini -p \"hi\"",
        "/opt/homebrew/bin/gemini --prompt hi",
        "/opt/homebrew/bin/gemini",
        "node /usr/local/lib/node_modules/@google/gemini-cli/dist/index.js -i",
    ] {
        assert_eq!(c.interactive(&req, Some(args)), None, "{args}");
    }
}

// ---- Gemini 전용 ----

#[test]
fn before_tool_outputs_nothing() {
    let c = GeminiConnector;
    for name in ["BeforeTool.json", "BeforeTool.write_file.json"] {
        let req = fixture_request(&fx(name));
        assert!(c.is_pre_edit(&req), "{name}");
        assert_eq!(c.warning_stdout(WARNING, &req), "", "{name}");
    }
}

#[test]
fn invoke_agent_counts_subagents() {
    assert_eq!(
        kind_of("BeforeTool.invoke_agent.json"),
        Some(EventKind::SubagentStart { id: None })
    );
    assert_eq!(
        kind_of("AfterTool.invoke_agent.json"),
        Some(EventKind::SubagentStop { id: None })
    );
    // 서브에이전트 시작·끝도 부모 세션의 이벤트다
    let ev = GeminiConnector
        .parse(&fixture_request(&fx("BeforeTool.invoke_agent.json")), NOW)
        .unwrap();
    assert!(!ev.from_subagent);
    assert!(!GeminiConnector.is_pre_edit(&fixture_request(&fx("BeforeTool.invoke_agent.json"))));
}

// ---- 추가 ----

#[test]
fn notification_only_tool_permission_waits() {
    assert_eq!(
        kind_of("Notification.json"),
        Some(EventKind::PermissionWait)
    );
    let mut req = fixture_request(&fx("Notification.json"));
    for other in [json!("Other"), Value::Null] {
        req.payload["notification_type"] = other.clone();
        assert_eq!(GeminiConnector.parse(&req, NOW), None, "{other}");
    }
}

#[test]
fn after_tool_is_never_failure() {
    // 문서: 실패 전용 이벤트가 없다. tool_response.error가 있어도 ok:true(계획).
    let rec = read_record(&fx("AfterTool.run_shell_command.json"));
    assert!(rec["input"]["tool_response"]["error"].is_string());
    let Some(EventKind::ToolEnd { tool: Some(t), ok }) =
        kind_of("AfterTool.run_shell_command.json")
    else {
        panic!("not ToolEnd");
    };
    assert!(ok);
    assert_eq!(t.kind, ToolKind::Exec);
}

#[test]
fn ignored_events_return_none() {
    let mut req = fixture_request(&fx("SessionStart.json"));
    for event in [
        "BeforeModel",
        "AfterModel",
        "BeforeToolSelection",
        "Unknown",
    ] {
        req.payload["hook_event_name"] = json!(event);
        assert_eq!(GeminiConnector.parse(&req, NOW), None, "{event}");
    }
    let mut req = fixture_request(&fx("SessionStart.json"));
    req.payload.as_object_mut().unwrap().remove("session_id");
    assert_eq!(GeminiConnector.parse(&req, NOW), None);
}

#[test]
fn connector_identity() {
    let c = GeminiConnector;
    assert_eq!(c.id(), AgentId::Gemini);
    assert_eq!(c.display_name(), "Gemini CLI");
    assert_eq!(c.post_install_note(), None);
    let ids: Vec<AgentId> = pet_agents::all_connectors()
        .iter()
        .map(|c| c.id())
        .collect();
    assert_eq!(
        ids,
        vec![
            AgentId::Claude,
            AgentId::Codex,
            AgentId::Gemini,
            AgentId::Copilot
        ]
    );
}
