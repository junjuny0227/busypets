//! Antigravity CLI 연결부. 공통 테스트 13개와 Antigravity 전용.
//!
//! fixture는 agy 1.5.31 실측(2026-12-16, `agy -p`, 워크스페이스 `.agents/hooks.json`의 기록 hook)이다.
//! `Stop.user_canceled.json`·`Stop.error.json`만 측정한 `Stop.json`에서 `terminationReason`을 문서 값으로
//! 고쳤다(`_note`). `parent_cmd`는 hook 부모 셸(`shell_cmd`)의 부모인 `agy` 명령줄이다.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{all_fixtures, event_of, fixture_path, fixture_request, parent_cmd, read_record};
use pet_agents::antigravity::{ANTIGRAVITY_EVENTS, AntigravityConnector, HOOK_NAME};
use pet_agents::{AgentError, Capability, Connector, HOOK_MARKER, hook_cmd};
use pet_core::event::{AgentId, EditDetail, EventKind, ToolKind};
use serde_json::{Value, json};

const NOW: u64 = 1_765_000_000_000;

const CWD: &str = "/Users/dev/Developer/junjuny0227/busypets/target/e2e/agy-conn-lab";

/// 루트 대화(실행 a1·a2)와 그 서브에이전트 대화.
const ROOT: &str = "8d0645b1-4721-4e8f-a627-ed02a744801d";
const CHILD: &str = "f3cbcc2c-d732-4151-b221-6a7bc685cccc";

const WARNING: &str = "⚠ busypets: claude 세션이 src/lib.rs의 add를 고치는 중입니다.";

fn fx(name: &str) -> PathBuf {
    fixture_path("antigravity", name)
}

fn hooks_path(home: &Path) -> PathBuf {
    home.join(".gemini/config/hooks.json")
}

fn read_hooks(home: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(hooks_path(home)).unwrap()).unwrap()
}

/// `busypets` 키 아래 이벤트의 모든 command 문자열(도구 이벤트는 `hooks` 목록 안).
fn commands(doc: &Value, event: &str) -> Vec<String> {
    doc[HOOK_NAME][event]
        .as_array()
        .map(|items| {
            items
                .iter()
                .flat_map(|h| match h["hooks"].as_array() {
                    Some(inner) => inner.clone(),
                    None => vec![h.clone()],
                })
                .filter_map(|h| h["command"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// 사용자 hook 파일: 다른 hook 이름 두 개(하나는 꺼짐).
fn foreign_hooks() -> Value {
    json!({
        "lint-on-edit": {
            "PostToolUse": [
                {
                    "matcher": "run_command",
                    "hooks": [{ "type": "command", "command": "./scripts/lint.sh", "timeout": 10 }]
                }
            ]
        },
        "safety-gate": {
            "enabled": false,
            "PreToolUse": [
                { "matcher": "run_command", "hooks": [{ "command": "./scripts/safety-check.sh" }] }
            ]
        },
        "reminder": {
            "PreInvocation": [{ "type": "command", "command": "echo remember" }]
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
    AntigravityConnector
        .parse(&fixture_request(&fx(name)), NOW)
        .map(|e| e.kind)
}

// ---- 공통 테스트 13개 ----

#[test]
fn parses_all_fixtures() {
    let files = all_fixtures("antigravity");
    assert_eq!(files.len(), 28);
    let mut events: Vec<String> = files.iter().map(|p| event_of(p)).collect();
    events.dedup();
    let mut want: Vec<&str> = ANTIGRAVITY_EVENTS.iter().map(|(e, _)| *e).collect();
    want.push("PostInvocation");
    want.sort();
    assert_eq!(events, want, "이벤트마다 fixture가 있다");
    for path in files {
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let rec = read_record(&path);
        assert!(
            rec["_note"].as_str().unwrap().contains("agy 1.5.31 실측"),
            "{name}"
        );
        let req = fixture_request(&path);
        let p = &req.payload;
        assert_eq!(p["hookEventName"], event_of(&path), "{name}");
        let Some(ev) = AntigravityConnector.parse(&req, NOW) else {
            // 무시하는 이벤트
            let skip = event_of(&path) == "PostInvocation"
                || (event_of(&path) == "PreInvocation" && p["invocationNum"] != 0)
                || name == "PreInvocation.subagent.json"
                || name == "Stop.not-idle.json"
                || name.contains("scratch");
            assert!(skip, "{name}: None");
            continue;
        };
        let subagent = p["conversationId"] != p["rootConversationId"];
        assert_eq!(ev.key.agent, AgentId::Antigravity, "{name}");
        assert_eq!(
            ev.key.id,
            p["rootConversationId"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(ev.at_ms, NOW, "{name}");
        assert_eq!(ev.ppid, req.ppid, "{name}");
        assert_eq!(ev.interactive, None, "{name}");
        assert_eq!(ev.from_subagent, subagent, "{name}");
        assert!(ev.creates_session, "{name}");
        assert_eq!(ev.cwd, PathBuf::from(p["cwd"].as_str().unwrap()), "{name}");
        let tool = p["toolCall"]["name"].as_str();
        let ok = match (event_of(&path).as_str(), &ev.kind) {
            ("SessionStart", EventKind::SessionStart { source: None }) => !subagent,
            ("SessionStart", EventKind::SubagentStart { id: Some(id) }) => {
                subagent && id == p["conversationId"].as_str().unwrap()
            }
            ("PreInvocation", EventKind::PromptSubmit) => !subagent && p["invocationNum"] == 0,
            ("PreToolUse", EventKind::ToolStart(t)) => Some(t.name.as_str()) == tool,
            ("PostToolUse", EventKind::ToolEnd { tool: Some(t), .. }) => {
                Some(t.name.as_str()) == tool
            }
            ("Stop", EventKind::SubagentStop { id: Some(id) }) => {
                subagent && id == p["conversationId"].as_str().unwrap()
            }
            ("Stop", EventKind::Stop) => p["terminationReason"] == "NO_TOOL_CALL",
            ("Stop", EventKind::Interrupt) => p["terminationReason"] == "USER_CANCELED",
            ("Stop", EventKind::ToolEnd { tool: None, ok }) => {
                !ok && p["terminationReason"] == "ERROR"
            }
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
    assert_eq!(t.name, "edit_file");
    assert_eq!(t.kind, ToolKind::Edit);
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("src/lib.rs")]);
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: Some("pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}".into()),
            new_text: Some("pub fn add(a: i32, b: i32) -> i32 {\n    a.wrapping_add(b)\n}".into()),
            whole_file: false,
        })
    );
    assert_eq!(t.command, None);

    // write_file은 파일 전체
    let Some(EventKind::ToolStart(t)) = kind_of("PreToolUse.write_file.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Edit);
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("notes.md")]);
    assert_eq!(
        t.edit,
        Some(EditDetail {
            old_text: None,
            new_text: Some("hello notes\n".into()),
            whole_file: true,
        })
    );

    // 상대 경로는 payload cwd와 합친다(hook 프로세스의 cwd는 `.agents`다)
    let mut req = fixture_request(&fx("PreToolUse.json"));
    req.payload["toolCall"]["args"]["Path"] = json!("src/main.rs");
    let Some(EventKind::ToolStart(t)) = AntigravityConnector.parse(&req, NOW).map(|e| e.kind)
    else {
        panic!("not ToolStart");
    };
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("src/main.rs")]);
}

#[test]
fn bash_fixture_yields_command() {
    let Some(EventKind::ToolStart(t)) = kind_of("PreToolUse.run_command.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.name, "run_command");
    assert_eq!(t.kind, ToolKind::Exec);
    assert_eq!(t.command.as_deref(), Some("echo build-ok"));
    assert!(t.files.is_empty());
    assert_eq!(t.edit, None);

    let Some(EventKind::ToolStart(t)) = kind_of("PreToolUse.read_file.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Read);
    assert_eq!(t.files, vec![PathBuf::from(CWD).join("missing.txt")]);

    let Some(EventKind::ToolStart(t)) = kind_of("PreToolUse.invoke_subagent.json") else {
        panic!("not ToolStart");
    };
    assert_eq!(t.kind, ToolKind::Other);
    assert!(t.files.is_empty());
}

#[test]
fn pre_edit_detection() {
    let c = AntigravityConnector;
    assert!(c.is_pre_edit(&fixture_request(&fx("PreToolUse.json"))));
    assert!(c.is_pre_edit(&fixture_request(&fx("PreToolUse.write_file.json"))));
    for name in [
        "PreToolUse.read_file.json",
        "PreToolUse.run_command.json",
        "PreToolUse.invoke_subagent.json",
        // 수정 도구지만 수정 직전이 아님
        "PostToolUse.json",
        "PostToolUse.write_file.json",
        "PreInvocation.json",
    ] {
        assert!(!c.is_pre_edit(&fixture_request(&fx(name))), "{name}");
    }
}

/// 수정 도구의 PostToolUse에만 `overwriteResult`(원래 결과 + 빈 줄 + 경고).
#[test]
fn warning_stdout_format() {
    let c = AntigravityConnector;
    assert_eq!(c.capability(), Capability::PostEditWarning);
    for name in ["PostToolUse.json", "PostToolUse.write_file.json"] {
        let req = fixture_request(&fx(name));
        let out: Value = serde_json::from_str(&c.warning_stdout(WARNING, &req)).unwrap();
        let result = req.payload["result"].as_str().unwrap();
        assert!(!result.is_empty(), "{name}");
        assert_eq!(
            out,
            json!({ "overwriteResult": format!("{result}\n\n{WARNING}") }),
            "{name}"
        );
        assert_eq!(c.warning_stdout("", &req), "", "{name}");
    }
    for name in [
        "PreToolUse.json",
        "PreToolUse.write_file.json",
        "PostToolUse.run_command.json",
        "PostToolUse.read_file-error.json",
        "PreInvocation.json",
        "Stop.json",
    ] {
        let req = fixture_request(&fx(name));
        assert_eq!(c.warning_stdout(WARNING, &req), "", "{name}");
    }
}

#[test]
fn install_into_empty_home() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let c = AntigravityConnector;
    assert!(!c.is_installed(home.path(), exe));
    c.install(home.path(), exe).unwrap();
    assert_eq!(c.config_files(home.path()), vec![hooks_path(home.path())]);
    let doc = read_hooks(home.path());
    assert_eq!(
        doc.as_object().unwrap().len(),
        1,
        "busypets 키만 넣는다: {doc}"
    );
    let ours = doc[HOOK_NAME].as_object().unwrap();
    assert_eq!(ours.len(), 5);
    let handler = json!({
        "type": "command",
        "command": hook_cmd(exe, AgentId::Antigravity, None),
        "timeout": 5,
    });
    for (event, tool) in ANTIGRAVITY_EVENTS {
        let want = if tool {
            json!([{ "matcher": "*", "hooks": [handler.clone()] }])
        } else {
            json!([handler.clone()])
        };
        assert_eq!(ours[event], want, "{event}");
    }
    assert!(ours.get("PostInvocation").is_none());
    assert!(c.is_installed(home.path(), exe));
    assert!(c.has_entries(home.path()));
    assert!(
        !home
            .path()
            .join(".gemini/config/hooks.json.busypets.bak")
            .exists()
    );
}

#[test]
fn install_preserves_foreign_entries() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/Applications/busypets.app/Contents/MacOS/busypets");
    let original = write_hooks(home.path(), &foreign_hooks());
    AntigravityConnector.install(home.path(), exe).unwrap();

    let backup = home.path().join(".gemini/config/hooks.json.busypets.bak");
    assert_eq!(fs::read_to_string(backup).unwrap(), original);

    let doc = read_hooks(home.path());
    let foreign = foreign_hooks();
    for (key, v) in foreign.as_object().unwrap() {
        assert_eq!(&doc[key], v, "{key}");
    }
    // 다른 키는 순서도 그대로, 우리 키는 끝에 붙는다.
    let keys: Vec<&String> = doc.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["lint-on-edit", "safety-gate", "reminder", HOOK_NAME]);
    assert_eq!(commands(&doc, "PreToolUse").len(), 1);
}

#[test]
fn install_is_idempotent() {
    let home = tempfile::tempdir().unwrap();
    let exe = Path::new("/opt/busypets/busypets");
    write_hooks(home.path(), &foreign_hooks());
    let c = AntigravityConnector;
    c.install(home.path(), exe).unwrap();
    let path = hooks_path(home.path());
    let first = fs::read(&path).unwrap();
    let first_mtime = fs::metadata(&path).unwrap().modified().unwrap();
    let backup = home.path().join(".gemini/config/hooks.json.busypets.bak");
    let first_backup = fs::read(&backup).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));

    c.install(home.path(), exe).unwrap();
    assert_eq!(fs::read(&path).unwrap(), first);
    assert_eq!(
        fs::metadata(&path).unwrap().modified().unwrap(),
        first_mtime
    );
    assert_eq!(fs::read(&backup).unwrap(), first_backup);
    let doc = read_hooks(home.path());
    for (event, _) in ANTIGRAVITY_EVENTS {
        assert_eq!(commands(&doc, event).len(), 1, "{event}");
    }
}

#[test]
fn uninstall_removes_only_ours() {
    let home = tempfile::tempdir().unwrap();
    write_hooks(home.path(), &foreign_hooks());
    let c = AntigravityConnector;
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    c.install(home.path(), Path::new("/New/busypets")).unwrap();
    c.uninstall(home.path()).unwrap();

    assert_eq!(read_hooks(home.path()), foreign_hooks());
    assert!(!c.has_entries(home.path()));
    c.uninstall(home.path()).unwrap();
    assert_eq!(read_hooks(home.path()), foreign_hooks());

    // 표식 없는 같은 이름 키는 남긴다
    let mut doc = foreign_hooks();
    doc[HOOK_NAME] = json!({ "Stop": [{ "type": "command", "command": "say done" }] });
    write_hooks(home.path(), &doc);
    c.uninstall(home.path()).unwrap();
    assert_eq!(read_hooks(home.path()), doc);

    let empty = tempfile::tempdir().unwrap();
    c.uninstall(empty.path()).unwrap();
    assert!(!hooks_path(empty.path()).exists());
}

#[test]
fn has_entries_ignores_path() {
    let home = tempfile::tempdir().unwrap();
    let c = AntigravityConnector;
    write_hooks(home.path(), &foreign_hooks());
    assert!(!c.has_entries(home.path()));

    let old = hook_cmd(Path::new("/Old/busypets"), AgentId::Antigravity, None);
    let mut doc = foreign_hooks();
    doc[HOOK_NAME] =
        json!({ "SessionStart": [{ "type": "command", "command": old, "timeout": 5 }] });
    write_hooks(home.path(), &doc);
    assert!(c.has_entries(home.path()));
    assert!(!c.is_installed(home.path(), Path::new("/New/busypets")));
    assert!(!c.is_installed(home.path(), Path::new("/Old/busypets")));

    let empty = tempfile::tempdir().unwrap();
    assert!(!c.has_entries(empty.path()));
}

#[test]
fn install_replaces_stale_path_entries() {
    let home = tempfile::tempdir().unwrap();
    let c = AntigravityConnector;
    write_hooks(home.path(), &foreign_hooks());
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    let new = Path::new("/New/busypets");
    c.install(home.path(), new).unwrap();

    let doc = read_hooks(home.path());
    let expected = hook_cmd(new, AgentId::Antigravity, None);
    for (event, _) in ANTIGRAVITY_EVENTS {
        assert_eq!(commands(&doc, event), vec![expected.clone()], "{event}");
    }
    assert!(
        !serde_json::to_string(&doc)
            .unwrap()
            .contains("/Old/busypets")
    );
    assert!(
        serde_json::to_string(&doc)
            .unwrap()
            .matches(HOOK_MARKER)
            .count()
            == 5
    );
    assert!(c.is_installed(home.path(), new));
}

#[test]
fn hook_cmd_survives_missing_binary() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no such dir/busypets");
    let cmd = hook_cmd(&missing, AgentId::Antigravity, None);
    assert_eq!(
        cmd,
        format!(
            "\"{}\" hook --agent antigravity 2>/dev/null || true # busypets-hook",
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

/// 에이전트(`agy`) 명령줄에 `-p`·`--print`·`--prompt`가 있으면 헤드리스, 그 밖은 모른다.
#[test]
fn headless_flag() {
    let c = AntigravityConnector;
    for path in all_fixtures("antigravity") {
        let req = fixture_request(&path);
        assert_eq!(c.interactive(&req, None), None);
        // 신뢰 전 작업 폴더 fixture는 payload만 있다(무시하는 이벤트)
        let Some(args) = parent_cmd(&path) else {
            assert!(path.to_str().unwrap().contains("scratch"), "{path:?}");
            continue;
        };
        // 그 밖의 실측 fixture는 모두 `agy … -p <prompt>`(두 번째 턴은 `-c -p`)
        assert!(args.starts_with("agy "), "{args}");
        assert_eq!(c.interactive(&req, Some(&args)), Some(false), "{args}");
    }
    let req = fixture_request(&fx("PreInvocation.json"));
    for args in [
        "agy --print hi",
        "agy --prompt hi",
        "agy -p=hi",
        "/Users/dev/.local/bin/agy --model x --print=hi",
    ] {
        assert_eq!(c.interactive(&req, Some(args)), Some(false), "{args}");
    }
    for args in [
        "agy",
        "/Users/dev/.local/bin/agy -c",
        "agy -i \"fix the bug\"",
        "agy --prompt-interactive \"fix the bug\"",
        "agy --conversation 8d0645b1",
    ] {
        assert_eq!(c.interactive(&req, Some(args)), None, "{args}");
    }
}

// ---- Antigravity 전용 ----

/// 서브에이전트 대화는 새 세션을 만들지 않고 루트 세션에 붙는다. 개수는 서브에이전트 대화의
/// SessionStart·Stop으로 센다(`invoke_subagent`는 바로 끝난다).
#[test]
fn subagent_conversations_attach_to_root() {
    let c = AntigravityConnector;
    let start = c
        .parse(&fixture_request(&fx("SessionStart.subagent.json")), NOW)
        .unwrap();
    assert_eq!(start.key.id, ROOT);
    assert!(start.from_subagent);
    assert_eq!(
        start.kind,
        EventKind::SubagentStart {
            id: Some(CHILD.into())
        }
    );
    let stop = c
        .parse(&fixture_request(&fx("Stop.subagent.json")), NOW)
        .unwrap();
    assert_eq!(stop.key.id, ROOT);
    assert!(stop.from_subagent);
    assert_eq!(
        stop.kind,
        EventKind::SubagentStop {
            id: Some(CHILD.into())
        }
    );
    for name in ["PreToolUse.subagent.json", "PostToolUse.subagent.json"] {
        let ev = c.parse(&fixture_request(&fx(name)), NOW).unwrap();
        assert_eq!(ev.key.id, ROOT, "{name}");
        assert!(ev.from_subagent, "{name}");
    }
    // 서브에이전트의 모델 호출은 루트 턴을 다시 시작하지 않는다
    assert_eq!(kind_of("PreInvocation.subagent.json"), None);
    // invoke_subagent 자체는 다른 도구다(시작·끝이 거의 같은 시각)
    let rec = read_record(&fx("PostToolUse.invoke_subagent.json"));
    assert!(rec["input"]["result"].as_str().unwrap().contains(CHILD));
    assert!(matches!(
        kind_of("PostToolUse.invoke_subagent.json"),
        Some(EventKind::ToolEnd { tool: Some(t), ok: true }) if t.kind == ToolKind::Other
    ));
}

/// `invocationNum` 0인 루트 PreInvocation만 턴 시작이다(새 턴, `-c` 이은 턴, 서브에이전트 답 뒤).
#[test]
fn prompt_submit_on_first_invocation() {
    for name in [
        "PreInvocation.json",
        "PreInvocation.continue.json",
        "PreInvocation.resume.json",
    ] {
        assert_eq!(kind_of(name), Some(EventKind::PromptSubmit), "{name}");
    }
    assert_eq!(kind_of("PreInvocation.later.json"), None);
    assert_eq!(kind_of("PostInvocation.json"), None);
}

#[test]
fn stop_reasons() {
    assert_eq!(kind_of("Stop.json"), Some(EventKind::Stop));
    // 서브에이전트가 돌고 있어 루트가 기다리는 Stop은 턴 끝이 아니다
    assert_eq!(kind_of("Stop.not-idle.json"), None);
    assert_eq!(
        kind_of("Stop.user_canceled.json"),
        Some(EventKind::Interrupt)
    );
    assert_eq!(
        kind_of("Stop.error.json"),
        Some(EventKind::ToolEnd {
            tool: None,
            ok: false
        })
    );
    // 백그라운드 작업이 남아 있어도(fullyIdle false) 취소·에러는 버리지 않는다
    let mut req = fixture_request(&fx("Stop.not-idle.json"));
    req.payload["terminationReason"] = json!("USER_CANCELED");
    assert_eq!(
        AntigravityConnector.parse(&req, NOW).map(|e| e.kind),
        Some(EventKind::Interrupt)
    );
    req.payload["terminationReason"] = json!("ERROR");
    assert_eq!(
        AntigravityConnector.parse(&req, NOW).map(|e| e.kind),
        Some(EventKind::ToolEnd {
            tool: None,
            ok: false
        })
    );
    let mut req = fixture_request(&fx("Stop.json"));
    for reason in ["MAX_INVOCATIONS", "TERMINAL_STEP_TYPE", "INJECTED_RESPONSE"] {
        req.payload["terminationReason"] = json!(reason);
        assert_eq!(
            AntigravityConnector.parse(&req, NOW).map(|e| e.kind),
            Some(EventKind::Stop),
            "{reason}"
        );
    }
}

#[test]
fn failed_tools_end_not_ok() {
    let ok_of = |name: &str| match kind_of(name) {
        Some(EventKind::ToolEnd { ok, .. }) => ok,
        other => panic!("{name}: {other:?}"),
    };
    assert!(!ok_of("PostToolUse.read_file-error.json"));
    assert!(!ok_of("PostToolUse.run_command-exit3.json"));
    assert!(ok_of("PostToolUse.run_command.json"));
    assert!(ok_of("PostToolUse.json"));
    // 앞에 `Duration:` 줄이 오는 결과(계획 1 뒤 실측 샘플 모양)도 읽는다
    let mut req = fixture_request(&fx("PostToolUse.run_command.json"));
    req.payload["result"] =
        json!("Duration: 7s\nCommand exited with code 101.\n\nCommand output:\nerror");
    assert!(matches!(
        AntigravityConnector.parse(&req, NOW).map(|e| e.kind),
        Some(EventKind::ToolEnd { ok: false, .. })
    ));
}

/// 표식 없는 `busypets` 키는 사용자 것이므로 덮어쓰지 않고 거절한다.
#[test]
fn install_refuses_foreign_busypets_key() {
    let home = tempfile::tempdir().unwrap();
    let c = AntigravityConnector;
    let mut doc = foreign_hooks();
    doc[HOOK_NAME] = json!({ "Stop": [{ "type": "command", "command": "say done" }] });
    let text = write_hooks(home.path(), &doc);
    assert!(matches!(
        c.install(home.path(), Path::new("/New/busypets")),
        Err(AgentError::InvalidConfig { .. })
    ));
    assert_eq!(fs::read_to_string(hooks_path(home.path())).unwrap(), text);
    assert!(
        !home
            .path()
            .join(".gemini/config/hooks.json.busypets.bak")
            .exists()
    );
}

/// 사용자가 끈 우리 hook(`"enabled": false`)은 다시 설치해도 꺼진 채 둔다.
#[test]
fn install_keeps_enabled_flag() {
    let home = tempfile::tempdir().unwrap();
    let c = AntigravityConnector;
    write_hooks(home.path(), &foreign_hooks());
    c.install(home.path(), Path::new("/Old/busypets")).unwrap();
    let mut doc = read_hooks(home.path());
    doc[HOOK_NAME]["enabled"] = json!(false);
    write_hooks(home.path(), &doc);
    let new = Path::new("/New/busypets");
    assert!(!c.is_installed(home.path(), new));

    c.install(home.path(), new).unwrap();
    let doc = read_hooks(home.path());
    assert_eq!(doc[HOOK_NAME]["enabled"], json!(false));
    assert_eq!(
        commands(&doc, "Stop"),
        vec![hook_cmd(new, AgentId::Antigravity, None)]
    );
    assert!(c.is_installed(home.path(), new));
    assert!(c.has_entries(home.path()));

    // 다시 설치해도 바뀌지 않는다
    let before = fs::read(hooks_path(home.path())).unwrap();
    c.install(home.path(), new).unwrap();
    assert_eq!(fs::read(hooks_path(home.path())).unwrap(), before);

    c.uninstall(home.path()).unwrap();
    assert_eq!(read_hooks(home.path()), foreign_hooks());
}

#[test]
fn install_rejects_invalid_json() {
    let home = tempfile::tempdir().unwrap();
    let c = AntigravityConnector;
    let path = hooks_path(home.path());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for bad in ["{ not json", "[1, 2]"] {
        fs::write(&path, bad).unwrap();
        let exe = Path::new("/New/busypets");
        assert!(matches!(
            c.install(home.path(), exe),
            Err(AgentError::InvalidConfig { .. })
        ));
        if bad.starts_with('{') {
            assert!(matches!(
                c.uninstall(home.path()),
                Err(AgentError::InvalidConfig { .. })
            ));
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), bad);
    }
}

#[test]
fn ignored_events_return_none() {
    let mut req = fixture_request(&fx("SessionStart.json"));
    for event in ["PostInvocation", "SessionEnd", "Unknown"] {
        req.payload["hookEventName"] = json!(event);
        assert_eq!(AntigravityConnector.parse(&req, NOW), None, "{event}");
    }
    let mut req = fixture_request(&fx("SessionStart.json"));
    req.payload
        .as_object_mut()
        .unwrap()
        .remove("conversationId");
    assert_eq!(AntigravityConnector.parse(&req, NOW), None);
}

/// agy는 신뢰하지 않은 폴더에서 신뢰 창에 답하기 전에 `~/.gemini/antigravity-cli/brain/<id>/scratch`를
/// cwd로 hook을 보낸다(실측). 이 payload는 펫을 만들지 않게 무시한다.
#[test]
fn pre_trust_scratch_cwd_is_ignored() {
    for name in [
        "SessionStart.scratch.json",
        "PreToolUse.run_command-scratch.json",
    ] {
        let mut req = fixture_request(&fx(name));
        let cwd = req.payload["cwd"].as_str().unwrap().to_owned();
        assert!(
            cwd.contains("/.gemini/antigravity-cli/brain/") && cwd.ends_with("/scratch"),
            "{cwd}"
        );
        assert_eq!(AntigravityConnector.parse(&req, NOW), None, "{name}");
        // cwd만 작업 폴더로 바꾸면 이벤트가 된다
        req.payload["cwd"] = json!(CWD);
        assert!(AntigravityConnector.parse(&req, NOW).is_some(), "{name}");
    }
    // 이름만 비슷한 작업 폴더는 무시하지 않는다
    let mut req = fixture_request(&fx("SessionStart.json"));
    req.payload["cwd"] = json!("/Users/dev/src/gemini/antigravity-cli/brain-notes");
    assert!(AntigravityConnector.parse(&req, NOW).is_some());
}

#[test]
fn connector_identity() {
    let c = AntigravityConnector;
    assert_eq!(c.id(), AgentId::Antigravity);
    assert_eq!(c.display_name(), "Antigravity CLI");
    let note = c.post_install_note().unwrap();
    assert!(note.contains("~/.gemini/config/hooks.json"), "{note}");
    assert!(note.contains("trust"), "{note}");
    let ids: Vec<AgentId> = pet_agents::all_connectors()
        .iter()
        .map(|c| c.id())
        .collect();
    assert_eq!(
        ids,
        vec![
            AgentId::Claude,
            AgentId::Codex,
            AgentId::Antigravity,
            AgentId::Copilot
        ]
    );
}
