use std::collections::HashMap;
use std::path::PathBuf;

use pet_core::classify::BuildPatterns;
use pet_core::event::{AgentId, CommonEvent, EventKind, SessionKey, ToolInfo, ToolKind};
use pet_core::session::{ENDED_COLOR_MEMORY, PetState, SessionInfo, Tracker, TrackerConfig};

fn key(agent: AgentId, id: &str) -> SessionKey {
    SessionKey {
        agent,
        id: id.to_string(),
    }
}

fn ev(agent: AgentId, id: &str, at_ms: u64, kind: EventKind) -> CommonEvent {
    CommonEvent {
        key: key(agent, id),
        at_ms,
        cwd: PathBuf::from("/r"),
        ppid: None,
        interactive: Some(true),
        from_subagent: false,
        creates_session: true,
        kind,
    }
}

fn c(id: &str, at_ms: u64, kind: EventKind) -> CommonEvent {
    ev(AgentId::Claude, id, at_ms, kind)
}

fn tool(name: &str, kind: ToolKind, command: Option<&str>) -> ToolInfo {
    ToolInfo {
        name: name.to_string(),
        kind,
        files: vec![],
        command: command.map(str::to_string),
        edit: None,
    }
}

fn start(name: &str, kind: ToolKind, command: Option<&str>) -> EventKind {
    EventKind::ToolStart(tool(name, kind, command))
}

fn exec(command: &str) -> EventKind {
    start("Bash", ToolKind::Exec, Some(command))
}

fn edit() -> EventKind {
    start("Edit", ToolKind::Edit, None)
}

fn end(ok: bool) -> EventKind {
    EventKind::ToolEnd { tool: None, ok }
}

fn session_start(source: &str) -> EventKind {
    EventKind::SessionStart {
        source: Some(source.to_string()),
    }
}

fn sub_start(id: Option<&str>) -> EventKind {
    EventKind::SubagentStart {
        id: id.map(str::to_string),
    }
}

fn sub_stop(id: Option<&str>) -> EventKind {
    EventKind::SubagentStop {
        id: id.map(str::to_string),
    }
}

fn tracker() -> Tracker {
    Tracker::new(TrackerConfig::default())
}

fn run(events: &[CommonEvent]) -> Tracker {
    let mut t = tracker();
    for e in events {
        t.apply(e);
    }
    t
}

fn alive(_: u32) -> bool {
    true
}

fn only(t: &Tracker) -> SessionInfo {
    let s = t.sessions();
    assert_eq!(s.len(), 1, "{s:?}");
    s.into_iter().next().unwrap()
}

fn state(t: &Tracker) -> PetState {
    only(t).state
}

#[test]
fn prompt_then_read_is_thinking() {
    let t = run(&[
        c("A", 0, session_start("startup")),
        c("A", 1, EventKind::PromptSubmit),
        c("A", 2, start("Read", ToolKind::Read, None)),
    ]);
    assert_eq!(state(&t), PetState::Thinking);
}

#[test]
fn edit_is_typing() {
    let t = run(&[c("A", 0, edit())]);
    assert_eq!(state(&t), PetState::Typing);
}

#[test]
fn build_command_is_building() {
    let t = run(&[c("A", 0, exec("cargo test"))]);
    let s = only(&t);
    assert_eq!(s.state, PetState::Building);
    assert_eq!(s.last_command.as_deref(), Some("cargo test"));
}

#[test]
fn set_build_patterns_changes_next_classification() {
    let mut t = run(&[c("A", 0, exec("nox -s tests"))]);
    assert_eq!(state(&t), PetState::Thinking);
    t.set_build_patterns(BuildPatterns::from_strings(&["nox".to_string()]).unwrap());
    assert_eq!(state(&t), PetState::Thinking, "only the next event changes");
    t.apply(&c("A", 1, exec("nox -s tests")));
    assert_eq!(state(&t), PetState::Building);
    t.apply(&c("A", 2, exec("cargo test")));
    assert_eq!(state(&t), PetState::Thinking, "defaults replaced");
}

#[test]
fn last_tool_tracks_latest_tool() {
    let t = run(&[c("A", 0, exec("cargo test")), c("A", 1, edit())]);
    let s = only(&t);
    assert_eq!(s.last_tool.as_deref(), Some("Edit"));
    assert_eq!(s.last_command.as_deref(), Some("cargo test"));
}

#[test]
fn other_exec_is_thinking() {
    let t = run(&[c("A", 0, exec("ls"))]);
    assert_eq!(state(&t), PetState::Thinking);
}

#[test]
fn tool_end_returns_to_thinking() {
    let t = run(&[c("A", 0, edit()), c("A", 1, end(true))]);
    assert_eq!(state(&t), PetState::Thinking);
}

#[test]
fn one_subagent_is_juggling() {
    let t = run(&[c("A", 0, sub_start(Some("a1")))]);
    assert_eq!(state(&t), PetState::Juggling);
}

#[test]
fn two_are_conducting() {
    let t = run(&[
        c("A", 0, sub_start(Some("a1"))),
        c("A", 1, sub_start(Some("a2"))),
    ]);
    assert_eq!(state(&t), PetState::Conducting { n: 2 });
}

#[test]
fn subagent_beats_typing() {
    let t = run(&[c("A", 0, sub_start(Some("a1"))), c("A", 1, edit())]);
    assert_eq!(state(&t), PetState::Juggling);
}

#[test]
fn permission_is_waiting_with_since() {
    let t = run(&[
        c("A", 1000, EventKind::PermissionWait),
        c("A", 7000, EventKind::PermissionWait),
    ]);
    let s = only(&t);
    assert_eq!(s.state, PetState::Waiting);
    assert_eq!(s.waiting_since_ms, Some(1000));
}

#[test]
fn tool_end_clears_waiting() {
    let t = run(&[c("A", 0, EventKind::PermissionWait), c("A", 1, end(true))]);
    let s = only(&t);
    assert_eq!(s.state, PetState::Thinking);
    assert_eq!(s.waiting_since_ms, None);
}

#[test]
fn subagent_event_does_not_clear_waiting() {
    let mut sub_end = c("A", 1, end(true));
    sub_end.from_subagent = true;
    let t = run(&[c("A", 0, EventKind::PermissionWait), sub_end]);
    assert_eq!(state(&t), PetState::Waiting);
}

/// 완료는 확인할 때까지 남는다(스펙 6.3 "완료 확인"). 조용한 시간 규칙(120초)에도 내려가지 않는다.
#[test]
fn done_stays_until_ack() {
    let mut t = run(&[c("A", 0, EventKind::Stop)]);
    let s = only(&t);
    assert_eq!(s.state, PetState::Done);
    assert_eq!(s.done_since_ms, Some(0));
    t.tick(3_000, &alive);
    t.tick(600_000, &alive);
    assert_eq!(state(&t), PetState::Done);
    assert!(t.acknowledge(&key(AgentId::Claude, "A")));
    let s = only(&t);
    assert_eq!(s.state, PetState::Idle);
    assert_eq!(s.done_since_ms, None);
    // 확인할 완료가 없으면 false.
    assert!(!t.acknowledge(&key(AgentId::Claude, "A")));
    assert!(!t.acknowledge(&key(AgentId::Claude, "nope")));
}

#[test]
fn prompt_acks_done() {
    let t = run(&[
        c("A", 0, EventKind::Stop),
        c("A", 1, EventKind::PromptSubmit),
    ]);
    let s = only(&t);
    assert_eq!(s.state, PetState::Thinking);
    assert_eq!(s.done_since_ms, None);
}

/// 다시 일을 시작한 이벤트(도구 시작, 서브에이전트 시작, 승인 대기)는 완료를 끝낸다.
#[test]
fn tool_start_ends_done() {
    let t = run(&[c("A", 0, EventKind::Stop), c("A", 1, exec("ls"))]);
    assert_eq!(state(&t), PetState::Thinking);
    assert_eq!(only(&t).done_since_ms, None);

    let t = run(&[c("A", 0, EventKind::Stop), c("A", 1, sub_start(Some("a1")))]);
    assert_eq!(state(&t), PetState::Juggling);
    assert_eq!(only(&t).done_since_ms, None);

    let mut t = run(&[
        c("A", 0, EventKind::Stop),
        c("A", 1, EventKind::PermissionWait),
    ]);
    assert_eq!(state(&t), PetState::Waiting);
    t.apply(&c("A", 2, end(true)));
    assert_eq!(
        state(&t),
        PetState::Thinking,
        "승인 뒤 완료가 다시 보이지 않는다"
    );

    // 늦게 온 도구 끝(Post)은 완료를 끝내지 않는다.
    let t = run(&[c("A", 0, EventKind::Stop), c("A", 1, end(true))]);
    assert_eq!(state(&t), PetState::Done);
}

#[test]
fn done_times_out_after_30_min() {
    assert_eq!(TrackerConfig::default().done_ack_timeout_ms, 1_800_000);
    let mut t = run(&[c("A", 0, EventKind::Stop)]);
    t.tick(1_799_999, &alive);
    assert_eq!(state(&t), PetState::Done);
    t.tick(1_800_000, &alive);
    let s = only(&t);
    assert_eq!(s.state, PetState::Idle);
    assert_eq!(s.done_since_ms, None);
}

#[test]
fn error_still_transient() {
    let mut t = run(&[c("A", 0, EventKind::Stop), c("A", 10, end(false))]);
    assert_eq!(state(&t), PetState::Error);
    t.tick(3_009, &alive);
    assert_eq!(state(&t), PetState::Error);
    t.tick(3_010, &alive);
    assert_eq!(
        state(&t),
        PetState::Done,
        "에러가 끝나면 확인 안 된 완료가 다시 보인다"
    );
}

#[test]
fn failure_is_error_for_3s() {
    let mut t = run(&[c("A", 0, end(false))]);
    assert_eq!(state(&t), PetState::Error);
    t.tick(3000, &alive);
    assert_eq!(state(&t), PetState::Thinking);
}

#[test]
fn interrupt_ends_turn_without_done() {
    let mut t = run(&[
        c("A", 0, exec("cargo test")),
        c("A", 1, EventKind::Interrupt),
    ]);
    assert_eq!(state(&t), PetState::Idle);
    t.tick(1, &alive);
    assert_eq!(state(&t), PetState::Idle);
    // 열린 도구를 건드리지 않는 SubagentStart로 조용한 시간을 다시 잰다. Interrupt가 도구를
    // 닫았다면 idle_ms(120초) 뒤 서브에이전트 수가 지워지고, 열려 있었다면 open_tool_ms(30분)가
    // 적용되어 1로 남는다.
    t.apply(&c("A", 2, sub_start(Some("a1"))));
    t.tick(120_001, &alive);
    assert_eq!(only(&t).subagents, 1);
    t.tick(120_002, &alive);
    let s = only(&t);
    assert_eq!(s.subagents, 0);
    assert_eq!(s.state, PetState::Idle);
}

#[test]
fn interrupt_clears_waiting() {
    let t = run(&[
        c("A", 0, EventKind::PermissionWait),
        c("A", 1, EventKind::Interrupt),
    ]);
    let s = only(&t);
    assert_eq!(s.state, PetState::Idle);
    assert_eq!(s.waiting_since_ms, None);
}

#[test]
fn stop_keeps_open_subagents() {
    let mut t = run(&[
        c("A", 0, sub_start(Some("a1"))),
        c("A", 10, EventKind::Stop),
    ]);
    assert_eq!(state(&t), PetState::Done);
    t.tick(3010, &alive);
    assert_eq!(state(&t), PetState::Done);
    t.acknowledge(&key(AgentId::Claude, "A"));
    let s = only(&t);
    assert_eq!(s.state, PetState::Juggling);
    assert_eq!(s.subagents, 1);
}

/// Antigravity의 루트 Stop은 모든 비동기 작업이 끝난 뒤(`fullyIdle` true)에만 온다. 그래서 Stop 없이
/// 끝난 서브에이전트(kill, 취소)의 수를 지운다. 다른 에이전트는 그대로 둔다.
#[test]
fn antigravity_stop_clears_subagents() {
    let a = |at, kind| ev(AgentId::Antigravity, "R", at, kind);
    let mut t = run(&[
        a(0, sub_start(Some("c1"))),
        a(1, sub_start(Some("c2"))),
        a(2, sub_stop(Some("c1"))),
        a(10, EventKind::Stop),
    ]);
    assert_eq!(only(&t).subagents, 0);
    assert_eq!(state(&t), PetState::Done);
    t.acknowledge(&key(AgentId::Antigravity, "R"));
    assert_eq!(state(&t), PetState::Idle);

    let t = run(&[
        ev(AgentId::Copilot, "C", 0, sub_start(Some("x"))),
        ev(AgentId::Copilot, "C", 10, EventKind::Stop),
    ]);
    assert_eq!(only(&t).subagents, 1);
}

#[test]
fn unknown_subagent_stop_ignored() {
    let t = run(&[
        c("A", 0, sub_start(Some("a1"))),
        c("A", 1, sub_stop(Some("zz"))),
    ]);
    assert_eq!(only(&t).subagents, 1);
}

#[test]
fn anonymous_subagents_floor_at_zero() {
    let t = run(&[
        c("A", 0, sub_start(None)),
        c("A", 1, sub_stop(None)),
        c("A", 2, sub_stop(None)),
        c("A", 3, sub_start(None)),
    ]);
    assert_eq!(only(&t).subagents, 1);
}

/// 같은 열을 넣고 경계 직전과 경계에서 상태를 본다.
fn quiet_case(agent: AgentId, kind: EventKind, before: PetState, boundary: u64) {
    let mut t = run(&[ev(agent, "S", 0, kind)]);
    t.tick(boundary - 1, &alive);
    assert_eq!(state(&t), before, "{agent} before {boundary}");
    t.tick(boundary, &alive);
    assert_eq!(state(&t), PetState::Idle, "{agent} at {boundary}");
}

#[test]
fn quiet_period_per_agent() {
    quiet_case(AgentId::Claude, end(true), PetState::Thinking, 120_000);
    quiet_case(AgentId::Codex, end(true), PetState::Thinking, 120_000);
    quiet_case(AgentId::Copilot, end(true), PetState::Thinking, 60_000);
    quiet_case(AgentId::Antigravity, end(true), PetState::Thinking, 60_000);
    quiet_case(
        AgentId::Claude,
        exec("cargo test"),
        PetState::Building,
        1_800_000,
    );
    quiet_case(
        AgentId::Codex,
        exec("cargo test"),
        PetState::Building,
        1_800_000,
    );
    quiet_case(
        AgentId::Copilot,
        exec("cargo test"),
        PetState::Building,
        600_000,
    );
    quiet_case(
        AgentId::Antigravity,
        exec("cargo test"),
        PetState::Building,
        600_000,
    );
}

#[test]
fn quiet_period_clears_subagents() {
    let mut t = run(&[c("A", 0, sub_start(Some("a1")))]);
    t.tick(120_000, &alive);
    let s = only(&t);
    assert_eq!(s.subagents, 0);
    assert_eq!(s.state, PetState::Idle);
}

#[test]
fn waiting_capped_per_agent() {
    quiet_case(
        AgentId::Copilot,
        EventKind::PermissionWait,
        PetState::Waiting,
        600_000,
    );
    quiet_case(
        AgentId::Antigravity,
        EventKind::PermissionWait,
        PetState::Waiting,
        600_000,
    );
    quiet_case(
        AgentId::Claude,
        EventKind::PermissionWait,
        PetState::Waiting,
        1_800_000,
    );
    quiet_case(
        AgentId::Codex,
        EventKind::PermissionWait,
        PetState::Waiting,
        1_800_000,
    );
    // 상한 뒤에는 승인 대기 시각도 지운다.
    let mut t = run(&[ev(AgentId::Copilot, "S", 0, EventKind::PermissionWait)]);
    t.tick(600_000, &alive);
    assert_eq!(only(&t).waiting_since_ms, None);
}

#[test]
fn conflict_beats_everything() {
    let mut t = run(&[c("A", 0, EventKind::PermissionWait)]);
    t.set_conflict_levels(&HashMap::from([(key(AgentId::Claude, "A"), 2)]));
    assert_eq!(state(&t), PetState::Conflict { level: 2 });
    t.set_conflict_levels(&HashMap::new());
    assert_eq!(state(&t), PetState::Waiting);
}

#[test]
fn session_end_removes() {
    let t = run(&[
        c("A", 0, session_start("startup")),
        c("A", 1, EventKind::SessionEnd { reason: None }),
    ]);
    assert!(t.sessions().is_empty());
}

#[test]
fn resume_reuses_existing_pet() {
    let t = run(&[
        c("B", 0, session_start("startup")),
        c("A", 1, session_start("startup")),
        c("A", 2, session_start("resume")),
    ]);
    let s = t.sessions();
    assert_eq!(s.len(), 2);
    let a = s.iter().find(|s| s.key.id == "A").unwrap();
    assert_eq!(a.color, 1);
}

#[test]
fn claude_clear_keeps_pet_under_old_key() {
    let with_ppid = |id: &str, at: u64, kind: EventKind| {
        let mut e = c(id, at, kind);
        e.ppid = Some(7);
        e
    };
    let clear_end = || EventKind::SessionEnd {
        reason: Some("clear".to_string()),
    };

    // 다른 세션 하나를 먼저 띄워 A의 색이 0이 아니게 한다.
    let mut t = run(&[
        c("Z", 0, session_start("startup")),
        with_ppid("A", 0, session_start("startup")),
    ]);
    let color = t.sessions()[0].color;
    assert_eq!(color, 1);
    t.apply(&with_ppid("A", 0, clear_end()));
    t.apply(&with_ppid("B", 50, session_start("clear")));
    t.apply(&with_ppid("B", 60, EventKind::PromptSubmit));
    let s: Vec<_> = t
        .sessions()
        .into_iter()
        .filter(|s| s.key.id != "Z")
        .collect();
    assert_eq!(s.len(), 1, "{s:?}");
    assert_eq!(s[0].key, key(AgentId::Claude, "A"));
    assert_eq!(s[0].color, color);
    assert_eq!(s[0].state, PetState::Thinking);

    // clear_rekey_ms(5000)가 지난 뒤에 온 B는 새 펫이다.
    let mut t = run(&[
        c("Z", 0, session_start("startup")),
        with_ppid("A", 0, session_start("startup")),
        with_ppid("A", 0, clear_end()),
    ]);
    t.apply(&with_ppid("B", 6000, session_start("clear")));
    let ids: Vec<_> = t.sessions().into_iter().map(|s| s.key.id).collect();
    assert_eq!(ids, ["B", "Z"]);

    // 다른 pid의 SessionStart(clear)는 이어 붙이지 않는다.
    let mut t = run(&[
        with_ppid("A", 0, session_start("startup")),
        with_ppid("A", 0, clear_end()),
    ]);
    let mut other = c("B", 50, session_start("clear"));
    other.ppid = Some(8);
    t.apply(&other);
    t.tick(5000, &alive);
    let ids: Vec<_> = t.sessions().into_iter().map(|s| s.key.id).collect();
    assert_eq!(ids, ["B"]);
}

fn copilot(id: &str, at: u64, kind: EventKind) -> CommonEvent {
    let mut e = ev(AgentId::Copilot, id, at, kind);
    e.creates_session = matches!(
        e.kind,
        EventKind::SessionStart { .. } | EventKind::PromptSubmit
    );
    e
}

fn call(at: u64, kind: EventKind) -> CommonEvent {
    let mut e = copilot("call_1", at, kind);
    e.from_subagent = true;
    e
}

#[test]
fn non_creating_event_attaches_to_open_task_session() {
    let t = run(&[
        copilot("P", 0, session_start("new")),
        copilot("P", 1, sub_start(None)),
        call(2, exec("cargo test")),
    ]);
    let s = only(&t);
    assert_eq!(s.key, key(AgentId::Copilot, "P"));
    assert_eq!(s.last_command.as_deref(), Some("cargo test"));
}

#[test]
fn non_creating_event_picks_latest_task_session() {
    let mut t = run(&[
        copilot("P", 0, session_start("new")),
        copilot("Q", 0, session_start("new")),
        copilot("P", 1, sub_start(None)),
        copilot("Q", 2, sub_start(None)),
        call(3, exec("cargo test")),
        copilot("P", 4, sub_start(None)),
        call(5, start("edit", ToolKind::Edit, None)),
    ]);
    let get = |t: &Tracker, id: &str| t.sessions().into_iter().find(|s| s.key.id == id).unwrap();
    let q = get(&t, "Q");
    assert_eq!(q.last_command.as_deref(), Some("cargo test"));
    assert_eq!(q.last_tool.as_deref(), Some("edit"));
    let p = get(&t, "P");
    assert_eq!(p.last_tool, None);
    assert_eq!(t.sessions().len(), 2);

    // Q의 task가 모두 끝나면 별칭을 지우고, 다음 call_1은 열린 task가 있는 P로 간다.
    t.apply(&copilot("Q", 6, sub_stop(None)));
    t.apply(&call(7, exec("make")));
    assert_eq!(get(&t, "P").last_command.as_deref(), Some("make"));
}

#[test]
fn non_creating_event_without_parent_is_dropped() {
    let mut t = run(&[copilot("P", 0, session_start("new"))]);
    let before = t.sessions();
    t.apply(&call(1, exec("cargo test")));
    assert_eq!(t.sessions(), before);
    // 다른 cwd의 열린 task에는 붙이지 않는다.
    let mut other = copilot("Q", 2, sub_start(None));
    other.cwd = PathBuf::from("/other");
    other.creates_session = true;
    t.apply(&other);
    let before = t.sessions();
    t.apply(&call(3, exec("cargo test")));
    assert_eq!(t.sessions(), before);
}

#[test]
fn stale_dead_session_removed() {
    let mut e = c("A", 0, EventKind::PromptSubmit);
    e.ppid = Some(42);
    let mut t = run(std::slice::from_ref(&e));
    t.tick(1_799_999, &|_| false);
    assert_eq!(t.sessions().len(), 1);
    t.tick(1_800_000, &|_| true);
    assert_eq!(t.sessions().len(), 1);
    t.tick(1_800_000, &|pid| pid != 42);
    assert!(t.sessions().is_empty());
}

#[test]
fn colors_lowest_free_and_stable() {
    let colors = |t: &Tracker| -> Vec<(String, u8)> {
        t.sessions()
            .into_iter()
            .map(|s| (s.key.id, s.color))
            .collect()
    };
    let mut t = run(&[
        c("A", 0, session_start("startup")),
        c("B", 1, session_start("startup")),
        c("C", 2, session_start("startup")),
    ]);
    assert_eq!(
        colors(&t),
        [("A".into(), 0), ("B".into(), 1), ("C".into(), 2)]
    );
    t.apply(&c("B", 3, EventKind::SessionEnd { reason: None }));
    t.apply(&c("D", 4, session_start("startup")));
    assert_eq!(
        colors(&t),
        [("A".into(), 0), ("C".into(), 2), ("D".into(), 1)]
    );
    t.apply(&c("A", 5, EventKind::SessionEnd { reason: None }));
    t.apply(&c("A", 6, session_start("startup")));
    assert_eq!(colors(&t)[0], ("A".into(), 0));
}

#[test]
fn headless_hidden() {
    let mut e = c("A", 0, session_start("startup"));
    e.interactive = Some(false);
    let mut t = run(&[e]);
    assert!(!only(&t).visible);
    // 나중 이벤트의 None이 정해진 값을 덮지 않는다.
    let mut later = c("A", 1, EventKind::PromptSubmit);
    later.interactive = None;
    t.apply(&later);
    t.tick(20_000, &alive);
    assert!(!only(&t).visible);
}

#[test]
fn unknown_interactivity_waits_grace() {
    let mut e = c("A", 0, session_start("startup"));
    e.interactive = None;
    let mut t = run(std::slice::from_ref(&e));
    t.tick(9999, &alive);
    assert!(!only(&t).visible);
    t.tick(10_000, &alive);
    assert!(only(&t).visible);

    // 유예 안에 끝나면 한 번도 보이지 않는다.
    let mut t = run(&[e]);
    let mut seen = false;
    for now in [1000, 5000, 9999] {
        t.tick(now, &alive);
        seen |= t.sessions().iter().any(|s| s.visible);
    }
    let mut fin = c("A", 9999, EventKind::SessionEnd { reason: None });
    fin.interactive = None;
    t.apply(&fin);
    t.tick(10_000, &alive);
    seen |= t.sessions().iter().any(|s| s.visible);
    assert!(!seen);
    assert!(t.sessions().is_empty());
}

#[test]
fn session_info_serializes() {
    let t = run(&[c("A", 0, sub_start(Some("a1"))), c("A", 1, sub_start(None))]);
    let json = serde_json::to_string(&t.sessions()).unwrap();
    let back: Vec<SessionInfo> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, t.sessions());
}

#[test]
fn apply_returns_key_for_normal_event() {
    let mut t = tracker();
    let a = key(AgentId::Claude, "A");
    assert_eq!(
        t.apply(&c("A", 0, session_start("startup"))),
        Some(a.clone())
    );
    assert_eq!(
        t.apply(&c("A", 1, EventKind::PromptSubmit)),
        Some(a.clone())
    );
    // 펫을 지우는 SessionEnd도 받은 세션의 키를 돌려준다.
    assert_eq!(
        t.apply(&c("A", 2, EventKind::SessionEnd { reason: None })),
        Some(a)
    );
    assert!(t.sessions().is_empty());
}

#[test]
fn apply_returns_parent_for_attached_call() {
    let mut t = run(&[
        copilot("P", 0, session_start("new")),
        copilot("P", 1, sub_start(None)),
    ]);
    let p = key(AgentId::Copilot, "P");
    // 처음 붙일 때와 별칭으로 다시 찾을 때 모두 부모 키.
    assert_eq!(t.apply(&call(2, exec("cargo test"))), Some(p.clone()));
    // 같은 시각에 아무것도 바꾸지 않는 이벤트도 보낸 곳을 알려 준다.
    assert_eq!(t.apply(&call(2, end(true))), Some(p));
}

#[test]
fn apply_returns_old_key_after_clear_rekey() {
    let with_ppid = |id: &str, at: u64, kind: EventKind| {
        let mut e = c(id, at, kind);
        e.ppid = Some(7);
        e
    };
    let mut t = run(&[
        with_ppid("A", 0, session_start("startup")),
        with_ppid(
            "A",
            0,
            EventKind::SessionEnd {
                reason: Some("clear".to_string()),
            },
        ),
    ]);
    let a = key(AgentId::Claude, "A");
    assert_eq!(
        t.apply(&with_ppid("B", 50, session_start("clear"))),
        Some(a.clone())
    );
    assert_eq!(
        t.apply(&with_ppid("B", 60, EventKind::PromptSubmit)),
        Some(a)
    );
}

#[test]
fn apply_returns_none_when_dropped() {
    let mut t = run(&[copilot("P", 0, session_start("new"))]);
    // 붙일 부모가 없는 call_….
    assert_eq!(t.apply(&call(1, exec("cargo test"))), None);
    // 모르는 키의 SessionEnd.
    assert_eq!(
        t.apply(&c("X", 2, EventKind::SessionEnd { reason: None })),
        None
    );
    assert_eq!(t.sessions().len(), 1);
}

/// A, B, C(0, 1, 2) 뒤에 X(3)를 띄우고 끝낸 뒤 C를 끝낸다. 그 뒤 키 `newer`개를 띄웠다
/// 끝내고 X를 다시 띄워 X의 색을 돌려준다. 기억하면 3, 잊으면 가장 작은 빈 번호 2.
fn color_after_endings(newer: usize) -> u8 {
    let mut t = run(&[
        c("A", 0, session_start("startup")),
        c("B", 0, session_start("startup")),
        c("C", 0, session_start("startup")),
        c("X", 0, session_start("startup")),
        c("X", 1, EventKind::SessionEnd { reason: None }),
        c("C", 2, EventKind::SessionEnd { reason: None }),
    ]);
    // C가 끝난 것도 X 뒤에 끝난 키로 센다.
    for i in 0..newer - 1 {
        let id = format!("K{i}");
        t.apply(&c(&id, 3, session_start("startup")));
        t.apply(&c(&id, 4, EventKind::SessionEnd { reason: None }));
    }
    t.apply(&c("X", 5, session_start("startup")));
    t.sessions()
        .into_iter()
        .find(|s| s.key.id == "X")
        .unwrap()
        .color
}

#[test]
fn color_memory_bounded() {
    assert_eq!(color_after_endings(ENDED_COLOR_MEMORY - 1), 3);
    assert_eq!(color_after_endings(ENDED_COLOR_MEMORY), 2);
}

fn agy_start(id: &str, at_ms: u64, pid: u32) -> CommonEvent {
    let mut e = ev(
        AgentId::Antigravity,
        id,
        at_ms,
        EventKind::SessionStart { source: None },
    );
    e.ppid = Some(pid);
    e
}

#[test]
fn agy_new_conversation_same_pid_reuses_pet() {
    // agy `/clear`는 이벤트가 없고, 다음 프롬프트에 새 conversationId의 SessionStart가 같은 pid로 온다.
    let mut t = tracker();
    t.apply(&agy_start("conv-1", 0, 42));
    let routed = t.apply(&agy_start("conv-2", 1_000, 42));
    assert_eq!(routed, Some(key(AgentId::Antigravity, "conv-1")));
    let mut prompt = ev(
        AgentId::Antigravity,
        "conv-2",
        1_100,
        EventKind::PromptSubmit,
    );
    prompt.ppid = Some(42);
    t.apply(&prompt);
    let s = only(&t);
    assert_eq!(s.key, key(AgentId::Antigravity, "conv-1"));
    assert_eq!(s.state, PetState::Thinking);
}

#[test]
fn agy_other_pid_gets_own_pet() {
    let mut t = tracker();
    t.apply(&agy_start("conv-1", 0, 42));
    t.apply(&agy_start("conv-2", 1_000, 43));
    assert_eq!(t.sessions().len(), 2);
}

#[test]
fn codex_same_pid_new_session_gets_own_pet() {
    // 대화형 Codex hook의 pid는 여러 TUI가 함께 쓰는 데몬이라 pid로 이어 붙이지 않는다.
    let mut t = tracker();
    for (id, at) in [("A", 0), ("B", 1_000)] {
        let mut e = ev(AgentId::Codex, id, at, session_start("startup"));
        e.ppid = Some(42);
        t.apply(&e);
    }
    assert_eq!(t.sessions().len(), 2);
}

#[test]
fn end_session_removes_pet() {
    let mut t = run(&[c("A", 0, session_start("startup"))]);
    assert!(t.end_session(&key(AgentId::Claude, "A")));
    assert!(t.sessions().is_empty());
    assert!(!t.end_session(&key(AgentId::Claude, "A")));
}

#[test]
fn rekey_sends_new_key_to_live_session() {
    // 같은 프로세스에서 이어지는 새 대화(Codex `/new`): 엔진이 새 키를 지금 펫에 이어 붙인다.
    let mut t = run(&[c("A", 0, session_start("startup"))]);
    assert!(t.rekey(&key(AgentId::Claude, "B"), &key(AgentId::Claude, "A")));
    assert_eq!(
        t.apply(&c("B", 10, exec("ls"))),
        Some(key(AgentId::Claude, "A"))
    );
    assert_eq!(t.sessions().len(), 1);
    assert_eq!(state(&t), PetState::Thinking);
    // 없는 세션이나 이미 있는 세션 키로는 붙이지 않는다.
    assert!(!t.rekey(&key(AgentId::Claude, "C"), &key(AgentId::Claude, "X")));
    assert!(!t.rekey(&key(AgentId::Claude, "A"), &key(AgentId::Claude, "A")));
    // 펫이 끝나면 별칭도 지워진다.
    t.end_session(&key(AgentId::Claude, "A"));
    assert_eq!(
        t.apply(&c("B", 20, exec("ls"))),
        Some(key(AgentId::Claude, "B"))
    );
}
