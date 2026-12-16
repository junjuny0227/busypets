//! 세션별 창 식별값(`WindowHint`, 계획 4 Task 7a). 프로세스 조회와 GUI 앱 판정은 가짜로 바꿔 끼운다.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pet_agents::all_connectors;
use pet_core::session::{GuiApp, WindowHint};
use pet_engine::{AppConfig, Engine, EngineConfig, ProcInfo};
use pet_ipc::HookRequest;
use serde_json::Value;

const T0: u64 = 1_000_000;
const CWD: &str = "/Users/dev/repo";
const AGENT: u32 = 500;
const TERMINAL: u32 = 200;

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pet-agents/tests/fixtures/claude")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 대화형 claude 요청. 에이전트 pid는 `CLAUDE_PID`, hook의 부모는 셸(`AGENT + 1`).
fn claude(name: &str, session: &str, terminal_env: &[(&str, &str)]) -> HookRequest {
    let mut payload = fixture(name)["input"].clone();
    payload["session_id"] = Value::from(session);
    payload["cwd"] = Value::from(CWD);
    let mut env: BTreeMap<String, String> = BTreeMap::from([
        ("CLAUDE_CODE_ENTRYPOINT".to_string(), "cli".to_string()),
        ("CLAUDE_PID".to_string(), AGENT.to_string()),
    ]);
    for (k, v) in terminal_env {
        env.insert(k.to_string(), v.to_string());
    }
    HookRequest {
        agent: "claude".into(),
        event: None,
        ppid: Some(AGENT + 1),
        env,
        payload,
    }
}

/// 에이전트 → zsh → login → 터미널 앱 → launchd.
fn procs(pid: u32) -> Option<ProcInfo> {
    let (ppid, tty, args) = match pid {
        AGENT => (400, Some("ttys003"), "claude"),
        400 => (300, Some("ttys003"), "-zsh"),
        300 => (TERMINAL, Some("ttys003"), "login -pf dev"),
        TERMINAL => (
            1,
            None,
            "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal",
        ),
        _ => return None,
    };
    Some(ProcInfo {
        ppid,
        tty: tty.map(str::to_string),
        args: args.into(),
    })
}

fn engine() -> Engine {
    Engine::new(
        EngineConfig::new(
            PathBuf::from("/nonexistent-data"),
            "busypets".into(),
            AppConfig::default(),
        ),
        all_connectors(),
    )
    .with_repo_info(|_| None)
    .with_merge_check(|_, _| Ok(vec![]))
    .with_proc_info(procs)
}

fn window(e: &Engine, session: &str) -> WindowHint {
    let snap = e.snapshot();
    let s = snap
        .sessions
        .iter()
        .find(|s| s.info.key.id == session)
        .expect("session exists");
    s.info.window.clone().expect("window hint recorded")
}

#[test]
fn window_hint_keeps_first_seen_env() {
    let e = engine();
    let first = [
        ("TERM_PROGRAM", "iTerm.app"),
        (
            "ITERM_SESSION_ID",
            "w0t0p0:6F1C0000-0000-0000-0000-000000000001",
        ),
    ];
    let later = [
        ("TERM_PROGRAM", "iTerm.app"),
        (
            "ITERM_SESSION_ID",
            "w1t2p0:6F1C0000-0000-0000-0000-000000000002",
        ),
    ];
    e.handle(claude("SessionStart.json", "s1", &first), T0);
    e.handle(claude("UserPromptSubmit.json", "s1", &later), T0 + 1);
    let hint = window(&e, "s1");
    assert_eq!(
        hint.env.get("ITERM_SESSION_ID").map(String::as_str),
        Some("w0t0p0:6F1C0000-0000-0000-0000-000000000001")
    );
    // 터미널 식별 키만 담는다(헤드리스 판별 키는 담지 않는다).
    assert!(!hint.env.contains_key("CLAUDE_PID"));
    assert!(!hint.env.contains_key("CLAUDE_CODE_ENTRYPOINT"));

    // 첫 이벤트에 식별 키가 없으면 처음으로 키가 있던 이벤트의 값을 쓴다.
    e.handle(claude("SessionStart.json", "s2", &[]), T0 + 2);
    assert!(window(&e, "s2").env.is_empty());
    e.handle(claude("UserPromptSubmit.json", "s2", &later), T0 + 3);
    e.handle(claude("Stop.json", "s2", &first), T0 + 4);
    assert_eq!(
        window(&e, "s2")
            .env
            .get("ITERM_SESSION_ID")
            .map(String::as_str),
        Some("w1t2p0:6F1C0000-0000-0000-0000-000000000002")
    );
}

#[test]
fn window_hint_walks_to_gui_ancestor() {
    let e = engine().with_gui_app(|pid| {
        (pid == TERMINAL).then(|| GuiApp {
            pid,
            bundle_id: "com.apple.Terminal".into(),
        })
    });
    e.handle(
        claude(
            "SessionStart.json",
            "s1",
            &[("TERM_PROGRAM", "Apple_Terminal")],
        ),
        T0,
    );
    let hint = window(&e, "s1");
    assert_eq!(
        hint.gui_app,
        Some(GuiApp {
            pid: TERMINAL,
            bundle_id: "com.apple.Terminal".into(),
        })
    );
    assert_eq!(hint.tty.as_deref(), Some("ttys003"));
    assert_eq!(hint.agent_pid, Some(AGENT));
}

#[test]
fn window_hint_without_gui_fn_has_no_app() {
    let e = engine();
    e.handle(
        claude(
            "SessionStart.json",
            "s1",
            &[("TERM_PROGRAM", "Apple_Terminal")],
        ),
        T0,
    );
    let hint = window(&e, "s1");
    assert_eq!(hint.gui_app, None);
    assert_eq!(hint.tty.as_deref(), Some("ttys003"));
    assert_eq!(hint.agent_pid, Some(AGENT));
    assert_eq!(
        hint.env.get("TERM_PROGRAM").map(String::as_str),
        Some("Apple_Terminal")
    );
}
