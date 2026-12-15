//! Copilot CLI 연결부. 공통 테스트 13개와 Copilot 전용 9개.
//! Step 0(사용자 범위 hook 실측)은 하지 않았다. 설치 규칙은 계획의 가정(p2, 임시 `COPILOT_HOME`) 그대로다.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{
    all_fixtures, event_of, fixture_path, fixture_request, parent_cmd, read_record,
    request_from_record,
};
use pet_agents::copilot::CopilotConnector;
use pet_agents::{Capability, Connector, HOOK_MARKER, hook_cmd};
use pet_core::event::{AgentId, CommonEvent, EditDetail, EventKind, ToolKind};
use pet_ipc::HookRequest;
use serde_json::{Value, json};

const NOW: u64 = 1_765_000_000_000;

const LIB_RS: &str = "/Users/dev/agent-pet/spikes/out/hook-lab/src/lib.rs";

/// 설치하는 이벤트 8개.
const EVENTS: [&str; 8] = [
    "sessionStart",
    "sessionEnd",
    "userPromptSubmitted",
    "preToolUse",
    "postToolUse",
    "postToolUseFailure",
    "agentStop",
    "notification",
];

fn fx(name: &str) -> PathBuf {
    fixture_path("copilot", name)
}

fn hooks_dir(home: &Path) -> PathBuf {
    home.join(".copilot/hooks")
}

fn our_file(home: &Path) -> PathBuf {
    hooks_dir(home).join("busypets.json")
}

fn read_ours(home: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(our_file(home)).unwrap()).unwrap()
}

/// 이벤트의 모든 `bash` 문자열.
fn commands(v: &Value, event: &str) -> Vec<String> {
    v["hooks"][event]
        .as_array()
        .map(|hs| {
            hs.iter()
                .filter_map(|h| h["bash"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn parse(req: &HookRequest) -> Option<CommonEvent> {
    CopilotConnector.parse(req, NOW)
}

fn kind_of(name: &str) -> Option<EventKind> {
    parse(&fixture_request(&fx(name))).map(|e| e.kind)
}

/// 기록의 `toolName`(필요하면 `toolArgs`도)을 바꾼 요청.
fn with_tool(name: &str, tool: &str, args: Option<Value>) -> HookRequest {
    let mut rec = read_record(&fx(name));
    rec["input"]["toolName"] = json!(tool);
    if let Some(a) = args {
        rec["input"]["toolArgs"] = json!(a.to_string());
    }
    request_from_record(&rec)
}

/// 다른 파일과 설정(설치·제거가 건드리면 안 된다).
fn write_foreign(home: &Path) -> (String, String) {
    let dir = hooks_dir(home);
    fs::create_dir_all(&dir).unwrap();
    let other = serde_json::to_string_pretty(&json!({
        "version": 1,
        "hooks": { "preToolUse": [{ "type": "command", "bash": "~/bin/guard.sh" }] }
    }))
    .unwrap();
    fs::write(dir.join("mine.json"), &other).unwrap();
    let config =
        "{\n  \"trustedFolders\": [\"/Users/dev/src\"],\n  \"model\": \"gpt-5\"\n}\n".to_owned();
    fs::write(home.join(".copilot/config.json"), &config).unwrap();
    (other, config)
}

fn assert_foreign(home: &Path, (other, config): &(String, String)) {
    assert_eq!(
        &fs::read_to_string(hooks_dir(home).join("mine.json")).unwrap(),
        other
    );
    assert_eq!(
        &fs::read_to_string(home.join(".copilot/config.json")).unwrap(),
        config
    );
}

// ---- 공통 테스트 13개 ----

#[test]
fn parses_all_fixtures() {
    let files = all_fixtures("copilot");
    assert_eq!(files.len(), 22);
    for path in files {
        let req = fixture_request(&path);
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let event = event_of(&path);
        assert_eq!(req.event.as_deref(), Some(event.as_str()), "{name}");
        let ev = parse(&req);
        // 상태에 쓰지 않는 이벤트
        if matches!(
            event.as_str(),
            "permissionRequest" | "subagentStart" | "subagentStop" | "errorOccurred" | "preCompact"
        ) || name == "notification.json"
        {
            assert_eq!(ev, None, "{name}");
            continue;
        }
        let ev = ev.unwrap_or_else(|| panic!("{name}: None"));
        let p = &req.payload;
        assert_eq!(ev.key.agent, AgentId::Copilot, "{name}");
        assert_eq!(ev.key.id, p["sessionId"].as_str().unwrap(), "{name}");
        assert_eq!(ev.at_ms, NOW, "{name}");
        assert_eq!(ev.ppid, req.ppid, "{name}");
        assert_eq!(ev.interactive, None, "{name}");
        assert_eq!(ev.cwd, PathBuf::from(p["cwd"].as_str().unwrap()), "{name}");
        let ok = match (event.as_str(), &ev.kind) {
            ("sessionStart", EventKind::SessionStart { source }) => {
                source.as_deref() == p["source"].as_str()
            }
            ("sessionEnd", EventKind::SessionEnd { reason }) => {
                reason.as_deref() == p["reason"].as_str()
            }
            ("userPromptSubmitted", EventKind::PromptSubmit) => true,
            ("preToolUse", EventKind::ToolStart(t)) => t.name == p["toolName"],
            ("postToolUse", EventKind::ToolEnd { tool: Some(t), .. }) => t.name == p["toolName"],
            ("postToolUseFailure", EventKind::ToolEnd { tool: Some(t), ok }) => {
                !*ok && t.name == p["toolName"]
            }
            ("notification", EventKind::PermissionWait) => true,
            ("agentStop", EventKind::Stop) => true,
            _ => false,
        };
        assert!(ok, "{name}: {:?}", ev.kind);
    }
}

#[test]
fn edit_fixture_yields_file_and_detail() {
    let Some(EventKind::ToolStart(t)) = kind_of("preToolUse.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.name, "edit");
    assert_eq!(t.kind, ToolKind::Edit);
    assert_eq!(t.files, vec![PathBuf::from(LIB_RS)]);
    assert!(t.files[0].is_absolute());
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: Some("fn add(a: i32, b: i32) -> i32 {".into()),
            new_text: Some("/// 두 수를 더한다\nfn add(a: i32, b: i32) -> i32 {".into()),
            whole_file: false,
        })
    );

    // create는 파일 전체
    let req = with_tool(
        "preToolUse.json",
        "create",
        Some(json!({ "path": "/tmp/new.rs", "file_text": "fn main() {}\n" })),
    );
    let Some(EventKind::ToolStart(t)) = parse(&req).map(|e| e.kind) else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Edit);
    assert_eq!(t.files, vec![PathBuf::from("/tmp/new.rs")]);
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: None,
            new_text: Some("fn main() {}\n".into()),
            whole_file: true,
        })
    );
}

#[test]
fn bash_fixture_yields_command() {
    let Some(EventKind::ToolStart(t)) = kind_of("preToolUse.subagent.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.name, "bash");
    assert_eq!(t.kind, ToolKind::Exec);
    assert_eq!(t.command.as_deref(), Some("wc -l < src/lib.rs"));
    assert!(t.files.is_empty());
    assert_eq!(t.edit, None);

    // view는 읽기
    let req = with_tool("preToolUse.json", "view", Some(json!({ "path": LIB_RS })));
    let Some(EventKind::ToolStart(t)) = parse(&req).map(|e| e.kind) else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Read);
    assert_eq!(t.files, vec![PathBuf::from(LIB_RS)]);
    // 그 밖은 Other
    let req = with_tool("preToolUse.json", "read_agent", Some(json!({})));
    let Some(EventKind::ToolStart(t)) = parse(&req).map(|e| e.kind) else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Other);
}

#[test]
fn pre_edit_detection() {
    let c = CopilotConnector;
    assert!(c.is_pre_edit(&fixture_request(&fx("preToolUse.json"))));
    assert!(c.is_pre_edit(&with_tool("preToolUse.json", "create", None)));
    assert!(!c.is_pre_edit(&with_tool("preToolUse.json", "view", None)));
    assert!(!c.is_pre_edit(&fixture_request(&fx("preToolUse.subagent.json"))));
    // edit이지만 수정 직전이 아님
    assert!(!c.is_pre_edit(&fixture_request(&fx("postToolUse.json"))));
    // 이벤트 이름은 인자로만 안다
    let mut req = fixture_request(&fx("preToolUse.json"));
    req.event = None;
    assert!(!c.is_pre_edit(&req));
}

#[test]
fn warning_stdout_format() {
    let c = CopilotConnector;
    assert_eq!(c.capability(), Capability::Full);
    let text = "⚠ busypets: claude 세션이 src/lib.rs의 add를 고치는 중입니다. \"따옴표\"\n둘째 줄";
    let out = c.warning_stdout(text, &fixture_request(&fx("preToolUse.json")));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v, json!({ "additionalContext": text }));
    for key in [
        "permissionDecision",
        "decision",
        "continue",
        "hookSpecificOutput",
    ] {
        assert!(!out.contains(key), "{key}");
    }
}

#[test]
fn install_into_empty_home() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let c = CopilotConnector;
    assert!(!c.is_installed(home.path(), exe));
    assert!(!c.has_entries(home.path()));
    c.install(home.path(), exe).unwrap();
    assert_eq!(c.config_files(home.path()), vec![our_file(home.path())]);
    let v = read_ours(home.path());
    assert_eq!(v["version"], 1);
    let hooks = v["hooks"].as_object().unwrap();
    assert_eq!(hooks.len(), 8);
    for event in EVENTS {
        let expected = hook_cmd(exe, AgentId::Copilot, Some(event));
        assert_eq!(
            v["hooks"][event],
            json!([{ "type": "command", "bash": expected }]),
            "{event}"
        );
    }
    assert!(c.is_installed(home.path(), exe));
    assert!(c.has_entries(home.path()));
    assert!(!c.is_installed(home.path(), Path::new("/Other/busypets")));
    // 우리 파일 하나만 생긴다
    let entries: Vec<String> = fs::read_dir(hooks_dir(home.path()))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(entries, vec!["busypets.json".to_owned()]);
    assert_eq!(c.post_install_note(), None);
}

#[test]
fn install_preserves_foreign_entries() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let foreign = write_foreign(home.path());
    let c = CopilotConnector;
    c.install(home.path(), exe).unwrap();
    assert_foreign(home.path(), &foreign);
    assert!(c.is_installed(home.path(), exe));
    // 다른 파일에는 표식이 없으니 그 파일의 hook은 우리 것이 아니다
    let v = read_ours(home.path());
    assert!(!serde_json::to_string(&v).unwrap().contains("guard.sh"));

    // 우리 파일이 이미 있었으면 원본을 백업한다
    let stale = hook_cmd(
        Path::new("/Old/busypets"),
        AgentId::Copilot,
        Some("agentStop"),
    );
    let original = serde_json::to_string_pretty(
        &json!({ "version": 1, "hooks": { "agentStop": [{ "type": "command", "bash": stale }] } }),
    )
    .unwrap();
    fs::write(our_file(home.path()), &original).unwrap();
    c.install(home.path(), exe).unwrap();
    let backup = hooks_dir(home.path()).join("busypets.json.busypets.bak");
    assert_eq!(fs::read_to_string(backup).unwrap(), original);
    assert_foreign(home.path(), &foreign);
}

#[test]
fn install_is_idempotent() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/opt/busypets/busypets");
    let c = CopilotConnector;
    c.install(home.path(), exe).unwrap();
    let path = our_file(home.path());
    let first = fs::read(&path).unwrap();
    let first_mtime = fs::metadata(&path).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));

    c.install(home.path(), exe).unwrap();
    assert_eq!(fs::read(&path).unwrap(), first);
    assert_eq!(
        fs::metadata(&path).unwrap().modified().unwrap(),
        first_mtime
    );
    let v = read_ours(home.path());
    for event in EVENTS {
        assert_eq!(commands(&v, event).len(), 1, "{event}");
    }
    // 처음부터 없던 파일이라 백업도 없다
    assert!(
        !hooks_dir(home.path())
            .join("busypets.json.busypets.bak")
            .exists()
    );
}

#[test]
fn uninstall_removes_only_ours() {
    let home = tempfile::tempdir().unwrap();
    let foreign = write_foreign(home.path());
    let c = CopilotConnector;
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    c.install(home.path(), Path::new("/New/busypets")).unwrap();
    c.uninstall(home.path()).unwrap();

    assert!(!our_file(home.path()).exists());
    assert!(!c.has_entries(home.path()));
    assert_foreign(home.path(), &foreign);
    c.uninstall(home.path()).unwrap();
    assert_foreign(home.path(), &foreign);

    // 같은 이름이라도 표식이 없는 파일은 지우지 않는다
    let theirs =
        "{\"version\":1,\"hooks\":{\"agentStop\":[{\"type\":\"command\",\"bash\":\"say hi\"}]}}";
    fs::write(our_file(home.path()), theirs).unwrap();
    c.uninstall(home.path()).unwrap();
    assert_eq!(fs::read_to_string(our_file(home.path())).unwrap(), theirs);

    let empty = tempfile::tempdir().unwrap();
    c.uninstall(empty.path()).unwrap();
    assert!(!hooks_dir(empty.path()).exists());
}

#[test]
fn uninstall_errors_on_unreadable_file() {
    let home = tempfile::tempdir().unwrap();
    let c = CopilotConnector;
    // 표식이 들었지만 JSON이 깨진 파일: 지웠다고 보고하지 않고 오류를 돌려주며 파일은 남긴다
    let broken = format!("{{\"version\":1,\"hooks\":{{\"agentStop\":[\"{HOOK_MARKER}\"");
    fs::create_dir_all(hooks_dir(home.path())).unwrap();
    fs::write(our_file(home.path()), &broken).unwrap();
    assert!(c.uninstall(home.path()).is_err());
    assert_eq!(fs::read_to_string(our_file(home.path())).unwrap(), broken);

    // 경로가 디렉터리라 읽을 수 없는 경우도 오류다
    fs::remove_file(our_file(home.path())).unwrap();
    fs::create_dir(our_file(home.path())).unwrap();
    assert!(c.uninstall(home.path()).is_err());
    assert!(our_file(home.path()).is_dir());
}

#[test]
fn reinstall_keeps_first_backup() {
    let home = tempfile::tempdir().unwrap();
    let c = CopilotConnector;
    let original =
        "{\"version\":1,\"hooks\":{\"agentStop\":[{\"type\":\"command\",\"bash\":\"say hi\"}]}}";
    fs::create_dir_all(hooks_dir(home.path())).unwrap();
    fs::write(our_file(home.path()), original).unwrap();
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    c.install(home.path(), Path::new("/New/busypets")).unwrap();
    let backup = hooks_dir(home.path()).join("busypets.json.busypets.bak");
    assert_eq!(fs::read_to_string(backup).unwrap(), original);
}

#[test]
fn has_entries_ignores_path() {
    let home = tempfile::tempdir().unwrap();
    let c = CopilotConnector;
    write_foreign(home.path());
    assert!(!c.has_entries(home.path()));

    let old = hook_cmd(
        Path::new("/Old/busypets"),
        AgentId::Copilot,
        Some("sessionStart"),
    );
    fs::write(
        our_file(home.path()),
        json!({ "version": 1, "hooks": { "sessionStart": [{ "type": "command", "bash": old }] } })
            .to_string(),
    )
    .unwrap();
    assert!(c.has_entries(home.path()));
    assert!(!c.is_installed(home.path(), Path::new("/New/busypets")));
    assert!(!c.is_installed(home.path(), Path::new("/Old/busypets")));

    let empty = tempfile::tempdir().unwrap();
    assert!(!c.has_entries(empty.path()));
}

#[test]
fn install_replaces_stale_path_entries() {
    let home = tempfile::tempdir().unwrap();
    let c = CopilotConnector;
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    let new = Path::new("/New/busypets");
    c.install(home.path(), new).unwrap();

    let v = read_ours(home.path());
    for event in EVENTS {
        assert_eq!(
            commands(&v, event),
            vec![hook_cmd(new, AgentId::Copilot, Some(event))],
            "{event}"
        );
    }
    assert!(!serde_json::to_string(&v).unwrap().contains("/Old/busypets"));
    assert!(c.is_installed(home.path(), new));
}

#[test]
fn hook_cmd_survives_missing_binary() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no such dir/busypets");
    let cmd = hook_cmd(&missing, AgentId::Copilot, Some("preToolUse"));
    assert_eq!(
        cmd,
        format!(
            "\"{}\" hook --agent copilot --event preToolUse 2>/dev/null || true # busypets-hook",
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
    let c = CopilotConnector;
    // `copilot -p …` → 헤드리스
    let head = fx("preToolUse.json");
    assert!(parent_cmd(&head).unwrap().contains(" -p "));
    assert_eq!(
        c.interactive(&fixture_request(&head), parent_cmd(&head).as_deref()),
        Some(false)
    );
    // `--resume=… -p` → 헤드리스
    let resume = fx("sessionStart.resume.json");
    assert_eq!(
        c.interactive(&fixture_request(&resume), parent_cmd(&resume).as_deref()),
        Some(false)
    );
    // `--prompt`도 같다. COPILOT_RUN_APP이 있어도 -p가 먼저다
    let inter = fx("sessionStart.interactive.json");
    let inter_req = fixture_request(&inter);
    assert!(inter_req.env.contains_key("COPILOT_RUN_APP"));
    assert_eq!(
        c.interactive(&inter_req, Some("/opt/homebrew/bin/copilot --prompt hi")),
        Some(false)
    );
    // -p 없음 + COPILOT_RUN_APP → 대화형
    assert!(!parent_cmd(&inter).unwrap().contains("-p"));
    assert_eq!(
        c.interactive(&inter_req, parent_cmd(&inter).as_deref()),
        Some(true)
    );
    assert_eq!(c.interactive(&inter_req, None), Some(true));
    // 둘 다 없음 → None (`-p`가 든 다른 낱말은 헤드리스 표시가 아니다)
    let none_req = fixture_request(&fx("sessionStart.json"));
    assert!(!none_req.env.contains_key("COPILOT_RUN_APP"));
    assert_eq!(c.interactive(&none_req, None), None);
    assert_eq!(
        c.interactive(
            &none_req,
            Some("/opt/homebrew/bin/copilot --no-auto-update -pfoo")
        ),
        None
    );
}

// ---- Copilot 전용 ----

#[test]
fn event_name_comes_from_argument() {
    let mut req = fixture_request(&fx("preToolUse.json"));
    assert!(matches!(
        parse(&req).map(|e| e.kind),
        Some(EventKind::ToolStart(_))
    ));
    req.event = None;
    assert_eq!(parse(&req), None);
    // payload의 `hook_event_name`은 보지 않는다
    let mut req = fixture_request(&fx("notification.permission_prompt.json"));
    assert_eq!(req.payload["hook_event_name"], "Notification");
    req.event = None;
    assert_eq!(parse(&req), None);
    // 같은 payload라도 인자가 다르면 다르게 본다
    let mut req = fixture_request(&fx("preToolUse.json"));
    req.event = Some("postToolUse".into());
    assert!(matches!(
        parse(&req).map(|e| e.kind),
        Some(EventKind::ToolEnd { ok: true, .. })
    ));
}

#[test]
fn call_session_never_creates() {
    let rec = read_record(&fx("preToolUse.subagent.json"));
    let id = rec["input"]["sessionId"].as_str().unwrap();
    assert!(id.starts_with("call_"));
    let ev = parse(&fixture_request(&fx("preToolUse.subagent.json"))).unwrap();
    assert!(ev.from_subagent);
    assert!(!ev.creates_session);
    assert_eq!(ev.key.id, id);

    for name in ["sessionStart.json", "userPromptSubmitted.json"] {
        let ev = parse(&fixture_request(&fx(name))).unwrap();
        assert!(ev.creates_session, "{name}");
        assert!(!ev.from_subagent, "{name}");
    }
    // 그 밖의 이벤트는 세션을 만들지 않는다
    for name in [
        "preToolUse.json",
        "postToolUse.json",
        "postToolUseFailure.json",
        "agentStop.json",
        "sessionEnd.json",
        "notification.permission_prompt.json",
    ] {
        let ev = parse(&fixture_request(&fx(name))).unwrap();
        assert!(!ev.creates_session, "{name}");
        assert!(!ev.from_subagent, "{name}");
    }
}

#[test]
fn permission_request_is_not_waiting() {
    for name in [
        "permissionRequest.json",
        "permissionRequest.no-dialog.json",
        "permissionRequest.dialog.json",
    ] {
        assert_eq!(kind_of(name), None, "{name}");
    }
}

#[test]
fn permission_prompt_notification_is_waiting() {
    assert_eq!(
        kind_of("notification.permission_prompt.json"),
        Some(EventKind::PermissionWait)
    );
    let rec = read_record(&fx("notification.json"));
    assert_eq!(rec["input"]["notification_type"], "agent_completed");
    assert_eq!(kind_of("notification.json"), None);
}

#[test]
fn bash_nonzero_exit_is_failure() {
    let rec = read_record(&fx("postToolUse.bash-exit101.json"));
    assert_eq!(rec["input"]["toolResult"]["resultType"], "success");
    let Some(EventKind::ToolEnd { tool: Some(t), ok }) = kind_of("postToolUse.bash-exit101.json")
    else {
        panic!("not ToolEnd");
    };
    assert!(!ok);
    assert_eq!(t.kind, ToolKind::Exec);
    assert_eq!(t.command.as_deref(), Some("cargo test"));

    assert!(matches!(
        kind_of("postToolUse.json"),
        Some(EventKind::ToolEnd { ok: true, .. })
    ));
    assert!(matches!(
        kind_of("postToolUseFailure.json"),
        Some(EventKind::ToolEnd { ok: false, .. })
    ));

    // 종료 코드 0, 끝이 아닌 곳의 표시, bash가 아닌 도구는 성공
    let mut rec = read_record(&fx("postToolUse.bash-exit101.json"));
    for (tool, text, ok) in [
        ("bash", "ok\n<exited with exit code 0>", true),
        ("bash", "ok\n<exited with exit code 1>\n", false),
        ("bash", "<exited with exit code 2> 그리고 더", true),
        ("bash", "no marker", true),
        ("view", "<exited with exit code 3>", true),
    ] {
        rec["input"]["toolName"] = json!(tool);
        rec["input"]["toolResult"]["textResultForLlm"] = json!(text);
        let kind = parse(&request_from_record(&rec)).map(|e| e.kind);
        assert!(
            matches!(kind, Some(EventKind::ToolEnd { ok: o, .. }) if o == ok),
            "{tool} {text:?}: {kind:?}"
        );
    }
}

#[test]
fn task_tool_counts_subagents() {
    let args = json!({ "name": "count-lines", "agent_type": "general-purpose", "mode": "sync" });
    let pre = with_tool("preToolUse.json", "task", Some(args.clone()));
    assert_eq!(
        parse(&pre).map(|e| e.kind),
        Some(EventKind::SubagentStart { id: None })
    );
    let post = with_tool("postToolUse.json", "task", Some(args));
    assert_eq!(
        parse(&post).map(|e| e.kind),
        Some(EventKind::SubagentStop { id: None })
    );
    // task 자체는 부모 세션 이벤트다
    assert!(!parse(&pre).unwrap().from_subagent);
}

#[test]
fn toolargs_string_is_parsed() {
    let rec = read_record(&fx("preToolUse.json"));
    let args_str = rec["input"]["toolArgs"]
        .as_str()
        .expect("toolArgs is a string");
    let args: Value = serde_json::from_str(args_str).unwrap();
    let Some(EventKind::ToolStart(t)) = kind_of("preToolUse.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.files, vec![PathBuf::from(args["path"].as_str().unwrap())]);
    let edit = t.edit.unwrap();
    assert_eq!(edit.old_text.as_deref(), args["old_str"].as_str());
    assert_eq!(edit.new_text.as_deref(), args["new_str"].as_str());
    assert!(!edit.whole_file);

    // 객체로 온 toolArgs(postToolUseFailure)도 읽는다
    let Some(EventKind::ToolEnd { tool: Some(t), .. }) = kind_of("postToolUseFailure.json") else {
        panic!("not ToolEnd");
    };
    assert_eq!(t.kind, ToolKind::Read);
    assert_eq!(
        t.files,
        vec![PathBuf::from(
            "/Users/dev/agent-pet/spikes/out/hook-lab/src/nope.rs"
        )]
    );
}

#[test]
fn ignored_events_return_none() {
    let intent = json!({ "intent": "Editing lib.rs" });
    assert_eq!(
        parse(&with_tool(
            "preToolUse.json",
            "report_intent",
            Some(intent.clone())
        )),
        None
    );
    assert_eq!(
        parse(&with_tool(
            "postToolUse.json",
            "report_intent",
            Some(intent)
        )),
        None
    );
    for name in [
        "errorOccurred.json",
        "subagentStart.json",
        "subagentStop.json",
        "preCompact.json",
    ] {
        assert_eq!(kind_of(name), None, "{name}");
    }
    // 모르는 이벤트 이름
    let mut req = fixture_request(&fx("agentStop.json"));
    req.event = Some("somethingNew".into());
    assert_eq!(parse(&req), None);
}

#[test]
fn install_writes_event_argument() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    CopilotConnector.install(home.path(), exe).unwrap();
    let v = read_ours(home.path());
    for event in EVENTS {
        let cmds = commands(&v, event);
        assert_eq!(cmds.len(), 1, "{event}");
        let cmd = &cmds[0];
        assert!(
            cmd.contains(&format!(" --agent copilot --event {event} ")),
            "{cmd}"
        );
        assert!(cmd.ends_with(HOOK_MARKER), "{cmd}");
    }
}

#[test]
fn connector_identity() {
    let c = CopilotConnector;
    assert_eq!(c.id(), AgentId::Copilot);
    assert_eq!(c.display_name(), "Copilot CLI");
    let ids: Vec<AgentId> = pet_agents::all_connectors()
        .iter()
        .map(|c| c.id())
        .collect();
    assert_eq!(&ids[..2], &[AgentId::Claude, AgentId::Codex]);
    assert_eq!(ids.last(), Some(&AgentId::Copilot));
}
