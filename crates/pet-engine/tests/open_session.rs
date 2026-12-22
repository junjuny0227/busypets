//! 세션 열림(`open_session`)과 에이전트 프로세스 생존 확인(`with_alive`) 엔진 테스트.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use pet_agents::all_connectors;
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::PetState;
use pet_engine::opened::{OPEN_GRACE_MS, OpenProcs, OpenSource, OpenWatcher, Opened, POLL_MS};
use pet_engine::{AppConfig, Engine, EngineConfig, ProcInfo};
use pet_ipc::HookRequest;
use serde_json::json;

const T0: u64 = 1_000_000;
const CODEX_ID: &str = "01a27d90-ce7e-7b42-8c50-19ded702155b";

/// pid → (시작 시각, 명령줄). 테스트가 바꾼다.
type Table = Arc<Mutex<HashMap<u32, (u64, String)>>>;

fn table(rows: &[(u32, u64, &str)]) -> Table {
    Arc::new(Mutex::new(
        rows.iter()
            .map(|(p, s, a)| (*p, (*s, a.to_string())))
            .collect(),
    ))
}

fn base() -> Engine {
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
}

/// 표를 `ps`(부모는 1)와 생존 확인 양쪽에 쓰는 엔진.
fn engine(t: &Table) -> Engine {
    let ps = t.clone();
    let alive = t.clone();
    base()
        .with_proc_info(move |pid| {
            ps.lock().unwrap().get(&pid).map(|(_, args)| ProcInfo {
                ppid: 1,
                tty: None,
                args: args.clone(),
            })
        })
        .with_alive(move |pid| alive.lock().unwrap().get(&pid).map(|(s, _)| *s))
}

fn claude_start(cwd: &Path, session: &str, pid: u32) -> HookRequest {
    HookRequest {
        agent: "claude".into(),
        event: None,
        ppid: Some(pid + 1000),
        env: BTreeMap::from([
            ("CLAUDE_PID".to_string(), pid.to_string()),
            ("CLAUDE_CODE_ENTRYPOINT".to_string(), "cli".to_string()),
        ]),
        payload: json!({
            "hook_event_name": "SessionStart",
            "session_id": session,
            "cwd": cwd,
            "source": "startup",
        }),
    }
}

fn codex_prompt(cwd: &Path, session: &str, ppid: u32) -> HookRequest {
    HookRequest {
        agent: "codex".into(),
        event: None,
        ppid: Some(ppid),
        env: BTreeMap::new(),
        payload: json!({
            "hook_event_name": "UserPromptSubmit",
            "session_id": session,
            "cwd": cwd,
            "prompt": "hi",
            "transcript_path": "/nonexistent/rollout.jsonl",
        }),
    }
}

fn agy_start(cwd: &Path, conv: &str, shell: u32) -> HookRequest {
    HookRequest {
        agent: "antigravity".into(),
        event: None,
        ppid: Some(shell),
        env: BTreeMap::new(),
        payload: json!({
            "hookEventName": "SessionStart",
            "conversationId": conv,
            "rootConversationId": conv,
            "cwd": cwd,
            "workspacePaths": [cwd],
        }),
    }
}

fn key(agent: AgentId, id: &str) -> SessionKey {
    SessionKey {
        agent,
        id: id.into(),
    }
}

fn keys(e: &Engine) -> Vec<SessionKey> {
    e.snapshot()
        .sessions
        .into_iter()
        .map(|s| s.info.key)
        .collect()
}

fn ticks(e: &Engine, from: u64, n: u64) {
    for i in 1..=n {
        e.tick(from + i * 1_000);
    }
}

#[test]
fn session_removed_soon_after_agent_exits() {
    let t = table(&[(42, 7, "claude")]);
    let e = engine(&t);
    e.handle(claude_start(Path::new("/r"), "A", 42), T0);
    ticks(&e, T0, 2);
    assert_eq!(keys(&e).len(), 1);
    t.lock().unwrap().remove(&42);
    // 한 번 못 찾으면 남기고, 두 번 이어서 못 찾으면 지운다.
    e.tick(T0 + 3_000);
    assert_eq!(keys(&e).len(), 1);
    e.tick(T0 + 4_000);
    assert!(keys(&e).is_empty());
}

#[test]
fn one_missed_check_is_forgiven() {
    let t = table(&[(42, 7, "claude")]);
    let e = engine(&t);
    e.handle(claude_start(Path::new("/r"), "A", 42), T0);
    e.tick(T0 + 1_000);
    t.lock().unwrap().remove(&42);
    e.tick(T0 + 2_000);
    t.lock().unwrap().insert(42, (7, "claude".into()));
    ticks(&e, T0 + 2_000, 3);
    assert_eq!(keys(&e).len(), 1);
}

#[test]
fn pid_reuse_counts_as_dead() {
    let t = table(&[(42, 7, "claude")]);
    let e = engine(&t);
    e.handle(claude_start(Path::new("/r"), "A", 42), T0);
    e.tick(T0 + 1_000);
    // 같은 pid를 다른 프로세스가 받았다(시작 시각이 다르다).
    t.lock().unwrap().insert(42, (99, "vim".into()));
    ticks(&e, T0 + 1_000, 2);
    assert!(keys(&e).is_empty());
}

#[test]
fn alive_check_not_called_without_injection() {
    // `serve`처럼 `with_alive`가 없으면 오늘과 같다: 조용한 시간(30분) 전에는 프로세스를 보지 않는다.
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let e = base().with_proc_info(move |_| {
        c.fetch_add(1, Ordering::SeqCst);
        None
    });
    e.handle(claude_start(Path::new("/r"), "A", 42), T0);
    let before = calls.load(Ordering::SeqCst);
    ticks(&e, T0, 10);
    assert_eq!(calls.load(Ordering::SeqCst), before);
    assert_eq!(keys(&e).len(), 1);
}

#[test]
fn shared_codex_daemon_pid_is_not_checked() {
    // 대화형 Codex hook의 pid는 TUI보다 오래 사는 공유 데몬이고, 데몬은 스스로 바뀌기도 한다.
    let t = table(&[(
        7000,
        5,
        "/Users/dev/.codex/packages/app-server-daemon/bin/codex app-server --listen unix://",
    )]);
    let e = engine(&t);
    e.handle(codex_prompt(Path::new("/r"), CODEX_ID, 7000), T0);
    t.lock().unwrap().clear();
    ticks(&e, T0, 5);
    assert_eq!(keys(&e).len(), 1);
}

#[test]
fn hook_shell_pid_is_not_checked() {
    // 에이전트 pid를 못 정해 hook 셸 pid가 남은 세션(셸은 곧 끝난다)은 확인하지 않는다.
    let t = table(&[]);
    let e = engine(&t);
    e.handle(agy_start(Path::new("/r"), "conv-1", 555), T0);
    ticks(&e, T0, 5);
    assert_eq!(keys(&e).len(), 1);
}

fn opened(agent: AgentId, id: &str, cwd: &Path, pid: u32, start_us: u64) -> Opened {
    Opened {
        key: key(agent, id),
        cwd: cwd.to_path_buf(),
        pid,
        start_us,
    }
}

#[test]
fn opened_session_shows_pet_and_hook_keeps_it() {
    let t = table(&[(200, 11, "codex"), (7000, 5, "codex app-server --listen")]);
    let e = engine(&t);
    e.open_session(
        opened(AgentId::Codex, CODEX_ID, Path::new("/r"), 200, 11),
        T0,
    );
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1);
    let s = &snap.sessions[0].info;
    assert_eq!(s.key, key(AgentId::Codex, CODEX_ID));
    assert!(s.visible);
    assert_eq!(s.state, PetState::Idle);
    assert_eq!(s.window.as_ref().and_then(|w| w.agent_pid), Some(200));

    // 첫 프롬프트의 hook(부모는 공유 데몬)도 같은 펫으로 간다. 창 식별값은 TUI pid 그대로다.
    e.handle(codex_prompt(Path::new("/r"), CODEX_ID, 7000), T0 + 5_000);
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1);
    let s = &snap.sessions[0].info;
    assert_eq!(s.state, PetState::Thinking);
    assert_eq!(s.window.as_ref().and_then(|w| w.agent_pid), Some(200));

    // 프롬프트 뒤에도 TUI가 끝나면 펫이 나간다(데몬은 살아 있다).
    t.lock().unwrap().remove(&200);
    ticks(&e, T0 + 5_000, 2);
    assert!(keys(&e).is_empty());
}

#[test]
fn opened_only_session_leaves_when_process_gone() {
    let t = table(&[(300, 11, "copilot")]);
    let e = engine(&t);
    e.open_session(
        opened(AgentId::Copilot, "c-1", Path::new("/r"), 300, 11),
        T0,
    );
    ticks(&e, T0, 3);
    assert_eq!(keys(&e).len(), 1);
    t.lock().unwrap().remove(&300);
    ticks(&e, T0 + 3_000, 2);
    assert!(keys(&e).is_empty());
}

#[test]
fn opened_session_with_reused_pid_leaves() {
    // 열린 때 받은 시작 시각과 다르면 다른 프로세스다.
    let t = table(&[(300, 12, "copilot")]);
    let e = engine(&t);
    e.open_session(
        opened(AgentId::Copilot, "c-1", Path::new("/r"), 300, 11),
        T0,
    );
    ticks(&e, T0, 2);
    assert!(keys(&e).is_empty());
}

#[test]
fn agy_opened_then_hook_from_same_pid_keeps_pet() {
    // hook은 `sh -c`로 돈다: 부모(셸 401)의 부모가 agy(400)다.
    let t = table(&[(400, 11, "agy")]);
    let ps = t.clone();
    let alive = t.clone();
    let e = base()
        .with_proc_info(move |pid| match pid {
            401 => Some(ProcInfo {
                ppid: 400,
                tty: None,
                args: "sh -c busypets hook".into(),
            }),
            _ => ps.lock().unwrap().get(&pid).map(|(_, a)| ProcInfo {
                ppid: 1,
                tty: None,
                args: a.clone(),
            }),
        })
        .with_alive(move |pid| alive.lock().unwrap().get(&pid).map(|(s, _)| *s));
    e.open_session(
        opened(AgentId::Antigravity, "pid-400", Path::new("/r"), 400, 11),
        T0,
    );
    e.handle(agy_start(Path::new("/r"), "conv-1", 401), T0 + 3_000);
    assert_eq!(keys(&e), vec![key(AgentId::Antigravity, "pid-400")]);
    // 같은 agy에서 `/clear` 뒤 새 대화도 같은 펫.
    e.handle(agy_start(Path::new("/r"), "conv-2", 401), T0 + 9_000);
    assert_eq!(keys(&e), vec![key(AgentId::Antigravity, "pid-400")]);
    // agy는 SessionEnd가 없다: 프로세스가 끝나면 나간다.
    t.lock().unwrap().clear();
    ticks(&e, T0 + 9_000, 2);
    assert!(keys(&e).is_empty());
}

#[test]
fn open_after_hook_session_does_not_duplicate() {
    let t = table(&[(300, 11, "copilot")]);
    let e = engine(&t);
    e.open_session(
        opened(AgentId::Copilot, "c-1", Path::new("/r"), 300, 11),
        T0,
    );
    e.open_session(
        opened(AgentId::Copilot, "c-1", Path::new("/r"), 300, 11),
        T0 + 1,
    );
    assert_eq!(keys(&e).len(), 1);
}

/// 감시용 가짜 프로세스(codex TUI 하나).
struct OneTui {
    pid: u32,
    cwd: PathBuf,
}

impl OpenProcs for OneTui {
    fn start_us(&self, pid: u32) -> Option<u64> {
        (pid == self.pid).then_some(1)
    }
    fn cwd(&self, pid: u32) -> Option<PathBuf> {
        (pid == self.pid).then(|| self.cwd.clone())
    }
    fn args(&self, pid: u32) -> Option<String> {
        (pid == self.pid).then(|| "codex".to_string())
    }
    fn codex_tuis(&self) -> Vec<u32> {
        vec![self.pid]
    }
}

#[test]
fn tick_polls_open_watcher() {
    let tmp = tempfile::tempdir().unwrap();
    let refs = tmp.path().join("refs");
    std::fs::create_dir_all(&refs).unwrap();
    let w = OpenWatcher::new(
        vec![OpenSource {
            agent: AgentId::Codex,
            dir: refs.clone(),
        }],
        Box::new(OneTui {
            pid: 200,
            cwd: PathBuf::from("/r"),
        }),
    );
    let t = table(&[(200, 1, "codex")]);
    let e = engine(&t).with_open_watcher(w);
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(refs.join(CODEX_ID), "").unwrap();
    e.tick(POLL_MS);
    assert!(keys(&e).is_empty(), "waits for the grace");
    e.tick(POLL_MS + OPEN_GRACE_MS);
    assert_eq!(keys(&e), vec![key(AgentId::Codex, CODEX_ID)]);
}

/// Orca가 사용량을 읽으려고 agy를 띄우는 폴더(2026-12-17 실측).
const ORCA_PROBE: &str = "/Users/dev/Library/Application Support/orca/rate-limit-pty-cwd";

/// hook 셸 401의 부모가 agy 400인 엔진(표의 pid는 `ps`와 생존 확인에 쓴다).
fn agy_engine(t: &Table) -> Engine {
    let ps = t.clone();
    let alive = t.clone();
    base()
        .with_proc_info(move |pid| match pid {
            401 => Some(ProcInfo {
                ppid: 400,
                tty: None,
                args: "sh -c busypets hook".into(),
            }),
            _ => ps.lock().unwrap().get(&pid).map(|(_, a)| ProcInfo {
                ppid: 1,
                tty: None,
                args: a.clone(),
            }),
        })
        .with_alive(move |pid| alive.lock().unwrap().get(&pid).map(|(s, _)| *s))
}

fn visible(e: &Engine) -> Vec<SessionKey> {
    e.snapshot()
        .sessions
        .into_iter()
        .filter(|s| s.info.visible)
        .map(|s| s.info.key)
        .collect()
}

#[test]
fn hooks_from_app_data_cwd_never_show() {
    let t = table(&[(400, 11, "agy"), (42, 7, "claude")]);
    let e = agy_engine(&t);
    let probe = Path::new(ORCA_PROBE);
    e.handle(agy_start(probe, "conv-1", 401), T0);
    // 대화형이라고 알려 주는 연결부(Claude `cli`)도 앱 데이터 폴더면 숨긴다.
    e.handle(claude_start(probe, "A", 42), T0);
    ticks(&e, T0, 15);
    assert_eq!(keys(&e).len(), 2);
    assert!(visible(&e).is_empty());
}

#[test]
fn hooks_from_project_cwd_still_show() {
    let t = table(&[(400, 11, "agy"), (42, 7, "claude")]);
    let e = agy_engine(&t);
    e.handle(agy_start(Path::new("/r"), "conv-1", 401), T0);
    e.handle(claude_start(Path::new("/r"), "A", 42), T0);
    assert_eq!(visible(&e), vec![key(AgentId::Claude, "A")]);
    // 대화형 여부를 모르는 agy는 전처럼 10초 뒤에 보인다.
    ticks(&e, T0, 15);
    assert_eq!(visible(&e).len(), 2);
}

/// 감시용 가짜 agy 프로세스 하나.
struct OneAgy {
    pid: u32,
    cwd: PathBuf,
}

impl OpenProcs for OneAgy {
    fn start_us(&self, pid: u32) -> Option<u64> {
        (pid == self.pid).then_some(11)
    }
    fn cwd(&self, pid: u32) -> Option<PathBuf> {
        (pid == self.pid).then(|| self.cwd.clone())
    }
    fn args(&self, pid: u32) -> Option<String> {
        (pid == self.pid).then(|| "agy".to_string())
    }
    fn codex_tuis(&self) -> Vec<u32> {
        Vec::new()
    }
}

fn agy_watch(cwd: &str) -> (tempfile::TempDir, Engine) {
    let tmp = tempfile::tempdir().unwrap();
    let crashes = tmp.path().join("crashes");
    std::fs::create_dir_all(&crashes).unwrap();
    let w = OpenWatcher::new(
        vec![OpenSource {
            agent: AgentId::Antigravity,
            dir: crashes.clone(),
        }],
        Box::new(OneAgy {
            pid: 400,
            cwd: PathBuf::from(cwd),
        }),
    );
    let t = table(&[(400, 11, "agy")]);
    let e = agy_engine(&t).with_open_watcher(w);
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(crashes.join("crash_400_x.log"), "").unwrap();
    (tmp, e)
}

#[test]
fn hook_during_grace_shows_pet_at_once() {
    let (_tmp, e) = agy_watch("/r");
    e.tick(POLL_MS);
    assert!(keys(&e).is_empty(), "held for the grace");
    // 첫 프롬프트의 hook이 기다리는 사이에 왔다: 10초 기다리지 않고 감시가 찾은 펫으로 뜬다.
    e.handle(agy_start(Path::new("/r"), "conv-1", 401), POLL_MS + 500);
    assert_eq!(visible(&e), vec![key(AgentId::Antigravity, "pid-400")]);
    e.tick(POLL_MS + OPEN_GRACE_MS);
    e.tick(POLL_MS + 2 * OPEN_GRACE_MS);
    assert_eq!(keys(&e), vec![key(AgentId::Antigravity, "pid-400")]);
}

#[test]
fn watcher_skips_app_data_cwd() {
    let (_tmp, e) = agy_watch(ORCA_PROBE);
    for i in 1..=10 {
        e.tick(i * POLL_MS);
    }
    assert!(keys(&e).is_empty());
}

#[test]
fn codex_new_in_same_tui_keeps_one_pet_that_leaves_with_tui() {
    // `/new`·`/resume`: 감시가 같은 TUI pid로 새 키를 낸다. 펫은 하나로 이어지고 TUI가 끝나면 나간다.
    let t = table(&[(200, 11, "codex"), (7000, 5, "codex app-server --listen")]);
    let e = engine(&t);
    let new_id = "5aefb692-18ca-49fe-bd66-d4e62fcd62c5";
    e.open_session(
        opened(AgentId::Codex, CODEX_ID, Path::new("/r"), 200, 11),
        T0,
    );
    e.open_session(
        opened(AgentId::Codex, new_id, Path::new("/r"), 200, 11),
        T0 + 10_000,
    );
    assert_eq!(keys(&e), vec![key(AgentId::Codex, CODEX_ID)]);
    // 새 대화의 첫 hook(부모는 공유 데몬)도 같은 펫으로 간다.
    e.handle(codex_prompt(Path::new("/r"), new_id, 7000), T0 + 12_000);
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1);
    assert_eq!(snap.sessions[0].info.state, PetState::Thinking);
    t.lock().unwrap().remove(&200);
    ticks(&e, T0 + 12_000, 2);
    assert!(keys(&e).is_empty());
}

#[test]
fn codex_hook_before_open_still_tracks_tui() {
    // 첫 프롬프트 hook(데몬 pid)이 감시보다 먼저 왔다. 감시가 찾은 TUI pid로 생존을 본다.
    let t = table(&[(200, 11, "codex"), (7000, 5, "codex app-server --listen")]);
    let e = engine(&t);
    e.handle(codex_prompt(Path::new("/r"), CODEX_ID, 7000), T0);
    e.tick(T0 + 1_000);
    e.open_session(
        opened(AgentId::Codex, CODEX_ID, Path::new("/r"), 200, 11),
        T0 + 2_000,
    );
    assert_eq!(keys(&e).len(), 1);
    t.lock().unwrap().remove(&200);
    ticks(&e, T0 + 2_000, 2);
    assert!(keys(&e).is_empty());
}

// 앱을 다시 켜도(업데이트, 종료 뒤 실행) 열려 있는 세션의 펫은 남는다.

fn started(t: &Table, data: &Path) -> pet_engine::EngineHandle {
    let ps = t.clone();
    let alive = t.clone();
    let e = Engine::new(
        EngineConfig::new(data.to_path_buf(), "busypets".into(), AppConfig::default()),
        all_connectors(),
    )
    .with_repo_info(|_| None)
    .with_proc_info(move |pid| {
        ps.lock().unwrap().get(&pid).map(|(_, args)| ProcInfo {
            ppid: 1,
            tty: None,
            args: args.clone(),
        })
    })
    .with_alive(move |pid| alive.lock().unwrap().get(&pid).map(|(s, _)| *s));
    pet_engine::start_with(e).unwrap()
}

/// 세션이 `n`개가 될 때까지(최대 3초) 기다린다. 큐에 넣은 일은 다른 스레드가 한다.
fn wait_sessions(h: &pet_engine::EngineHandle, n: usize) -> Vec<pet_core::view::SessionView> {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        let s = h.engine().snapshot().sessions;
        if s.len() == n || std::time::Instant::now() > until {
            return s;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn claude_event(cwd: &Path, session: &str, pid: u32, mut extra: serde_json::Value) -> HookRequest {
    let mut req = claude_start(cwd, session, pid);
    let p = req.payload.as_object_mut().unwrap();
    p.remove("source");
    p.append(extra.as_object_mut().unwrap());
    req
}

#[test]
fn open_sessions_survive_an_app_restart() {
    let data = tempfile::tempdir().unwrap();
    let cwd = Path::new("/work/api");
    let t = table(&[(500, 7, "claude"), (600, 8, "claude"), (700, 9, "claude")]);
    let now = pet_engine::now_ms();
    let h = started(&t, data.path());
    for (id, pid) in [("a", 500), ("b", 600), ("c", 700)] {
        h.engine().handle(claude_start(cwd, id, pid), now);
    }
    h.engine().handle(
        claude_event(cwd, "b", 600, json!({"hook_event_name": "Stop"})),
        now + 1,
    );
    h.engine().flush();
    let before = h.engine().snapshot().sessions;
    assert_eq!(before.len(), 3);
    h.shutdown();

    // 앱이 꺼진 사이 a는 끝났고, c의 pid는 다른 프로세스가 다시 쓴다.
    t.lock().unwrap().remove(&500);
    t.lock().unwrap().insert(700, (99, "vim".into()));
    let h = started(&t, data.path());
    let after = wait_sessions(&h, 1);
    assert_eq!(after.len(), 1, "{after:?}");
    let old = before.iter().find(|s| s.info.key.id == "b").unwrap();
    assert_eq!(after[0].info.key, old.info.key);
    assert_eq!(after[0].info.color, old.info.color, "same color");
    assert_eq!(after[0].info.state, PetState::Done, "not confirmed yet");
    assert!(after[0].info.visible);

    // 되살린 펫도 프로세스가 끝나면 나간다.
    t.lock().unwrap().remove(&600);
    assert_eq!(wait_sessions(&h, 0).len(), 0);
    h.shutdown();
}

#[test]
fn cleared_session_stays_one_pet_after_restart() {
    let data = tempfile::tempdir().unwrap();
    let cwd = Path::new("/work/api");
    let t = table(&[(500, 7, "claude")]);
    let now = pet_engine::now_ms();
    let h = started(&t, data.path());
    let e = h.engine();
    e.handle(claude_start(cwd, "old", 500), now);
    e.handle(
        claude_event(
            cwd,
            "old",
            500,
            json!({"hook_event_name": "SessionEnd", "reason": "clear"}),
        ),
        now + 1,
    );
    let clear = json!({"source": "clear"});
    e.handle(claude_event(cwd, "new", 500, clear), now + 2);
    e.flush();
    assert_eq!(e.snapshot().sessions.len(), 1);
    drop(e);
    h.shutdown();

    let h = started(&t, data.path());
    let prompt = json!({"hook_event_name": "UserPromptSubmit", "prompt": "hi"});
    h.engine()
        .handle(claude_event(cwd, "new", 500, prompt), now + 10);
    h.engine().flush();
    let s = h.engine().snapshot().sessions;
    assert_eq!(s.len(), 1, "{s:?}");
    assert_eq!(s[0].info.key.id, "old");
    assert_eq!(s[0].info.state, PetState::Thinking);
    h.shutdown();
}

#[test]
fn saved_sessions_are_private_and_used_once() {
    use std::os::unix::fs::PermissionsExt;
    let data = tempfile::tempdir().unwrap();
    let file = data.path().join("sessions.json");
    let cwd = Path::new("/work/api");
    let t = table(&[(500, 7, "claude")]);
    let now = pet_engine::now_ms();
    let h = started(&t, data.path());
    h.engine().handle(claude_start(cwd, "a", 500), now);
    let bash = json!({
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": "deploy --token s3cret"},
    });
    h.engine()
        .handle(claude_event(cwd, "a", 500, bash), now + 1);
    h.engine().flush();
    h.shutdown();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("s3cret"), "{text}");
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);

    let h = started(&t, data.path());
    assert_eq!(wait_sessions(&h, 1).len(), 1);
    assert!(!file.exists());
    h.shutdown();

    // 깨진 파일은 무시하고 뜬다.
    std::fs::write(&file, "{ broken").unwrap();
    let h = started(&t, data.path());
    h.engine().flush();
    assert!(h.engine().snapshot().sessions.is_empty());
    h.shutdown();
}
