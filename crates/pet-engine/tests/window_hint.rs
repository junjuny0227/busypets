//! 세션별 창 식별값(`WindowHint`, 계획 4 Task 7a). 프로세스 조회와 GUI 앱 판정은 가짜로 바꿔 끼운다.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pet_agents::all_connectors;
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{GuiApp, PetState, SessionInfo, WindowHint};
use pet_engine::{ActiveApp, AppConfig, Engine, EngineConfig, ProcInfo, app_ack_target};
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

// ---- 완료 확인(스펙 6.3 "완료 확인") ----

fn info(id: &str, done: bool, gui: Option<(u32, &str)>, env_bundle: Option<&str>) -> SessionInfo {
    SessionInfo {
        key: SessionKey {
            agent: AgentId::Claude,
            id: id.into(),
        },
        cwd: PathBuf::from(CWD),
        state: if done { PetState::Done } else { PetState::Idle },
        color: 0,
        subagents: 0,
        last_command: None,
        last_tool: None,
        waiting_since_ms: None,
        visible: true,
        last_event_ms: T0,
        window: Some(WindowHint {
            env: env_bundle
                .map(|b| BTreeMap::from([("__CFBundleIdentifier".to_string(), b.to_string())]))
                .unwrap_or_default(),
            agent_pid: None,
            tty: None,
            gui_app: gui.map(|(pid, b)| GuiApp {
                pid,
                bundle_id: b.into(),
            }),
        }),
        done_since_ms: done.then_some(T0),
    }
}

fn active(pid: u32, bundle: Option<&str>) -> ActiveApp {
    ActiveApp {
        pid,
        bundle_id: bundle.map(str::to_string),
    }
}

#[test]
fn app_activation_acks_only_single_done_session() {
    let term = Some((TERMINAL, "com.apple.Terminal"));
    let iterm = Some((300, "com.googlecode.iterm2"));
    let terminal = active(TERMINAL, Some("com.apple.Terminal"));

    // 그 앱에 확인 안 된 완료가 하나: 그 세션. 완료가 아닌 세션은 세지 않는다.
    let one = [info("a", true, term, None), info("b", false, term, None)];
    assert_eq!(
        app_ack_target(&one, &terminal).map(|k| k.id),
        Some("a".to_string())
    );
    // 같은 앱에 둘: 어느 탭을 봤는지 모른다.
    let two = [info("a", true, term, None), info("b", true, term, None)];
    assert_eq!(app_ack_target(&two, &terminal), None);
    // 다른 앱의 완료는 세지 않는다.
    let other = [info("a", true, term, None), info("b", true, iterm, None)];
    assert_eq!(
        app_ack_target(&other, &terminal).map(|k| k.id),
        Some("a".to_string())
    );
    assert_eq!(
        app_ack_target(&other, &active(999, Some("com.example.Editor"))),
        None
    );
    // 모르는 앱(번들 ID 없음, pid도 다름).
    assert_eq!(app_ack_target(&one, &active(999, None)), None);
    // 번들 ID가 같은 다른 pid도 같은 앱이다. 부모 사슬이 GUI에 닿지 않는 세션(Orca)은 hook 환경의
    // `__CFBundleIdentifier`로 본다.
    assert_eq!(
        app_ack_target(&one, &active(TERMINAL + 7, Some("com.apple.Terminal"))).map(|k| k.id),
        Some("a".to_string())
    );
    let orca = [info("o", true, None, Some("com.stablyai.orca"))];
    assert_eq!(
        app_ack_target(&orca, &active(77, Some("com.stablyai.orca"))).map(|k| k.id),
        Some("o".to_string())
    );
    // 창 식별값이 없는 세션은 세지 않는다.
    let mut bare = info("x", true, None, None);
    bare.window = None;
    assert_eq!(app_ack_target(&[bare], &terminal), None);
}

fn state_of(e: &Engine, session: &str) -> PetState {
    e.snapshot()
        .sessions
        .iter()
        .find(|s| s.info.key.id == session)
        .expect("session exists")
        .info
        .state
}

/// 엔진 입력: 펫 클릭 확인과 앱 활성화 확인이 이벤트 큐를 거쳐 Tracker에 닿는다.
#[test]
fn engine_acknowledges_click_and_app_activation() {
    let e = engine().with_gui_app(|pid| {
        (pid == TERMINAL).then(|| GuiApp {
            pid,
            bundle_id: "com.apple.Terminal".into(),
        })
    });
    for s in ["s1", "s2"] {
        e.handle(claude("SessionStart.json", s, &[]), T0);
        e.handle(claude("Stop.json", s, &[]), T0 + 1);
        assert_eq!(state_of(&e, s), PetState::Done);
    }
    let terminal = active(TERMINAL, Some("com.apple.Terminal"));
    // 둘이면 앱 활성화로는 확인하지 않는다.
    e.acknowledge_app(terminal.clone());
    e.flush();
    assert_eq!(state_of(&e, "s1"), PetState::Done);
    assert_eq!(state_of(&e, "s2"), PetState::Done);
    // 클릭으로 하나를 확인하면 남은 하나는 앱 활성화로 확인된다.
    let s1 = SessionKey {
        agent: AgentId::Claude,
        id: "s1".into(),
    };
    e.acknowledge(&s1);
    e.flush();
    assert_eq!(state_of(&e, "s1"), PetState::Idle);
    e.acknowledge_app(terminal);
    e.flush();
    assert_eq!(state_of(&e, "s2"), PetState::Idle);
}
