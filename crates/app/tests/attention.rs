//! 소리 알림과 "기다리는 에이전트로 가기"의 판단 규칙(2026-12-22 설계).

use std::path::PathBuf;

use busypets::attention::{Chime, ChimeWatch, jump_target};
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{GuiApp, PetState, SessionInfo, WindowHint};
use pet_core::view::{SessionView, Snapshot};
use pet_engine::ActiveApp;

/// 앱을 켠 시각.
const T0: u64 = 1_000_000;

fn session(id: &str, waiting: Option<u64>, done: Option<u64>) -> SessionView {
    SessionView {
        info: SessionInfo {
            key: SessionKey {
                agent: AgentId::Claude,
                id: id.to_string(),
            },
            cwd: PathBuf::from("/Users/dev/api-server"),
            state: PetState::Idle,
            color: 0,
            subagents: 0,
            last_command: None,
            last_tool: None,
            waiting_since_ms: waiting,
            visible: true,
            last_event_ms: T0,
            window: Some(WindowHint {
                gui_app: Some(GuiApp {
                    pid: 77,
                    bundle_id: "com.googlecode.iterm2".into(),
                }),
                ..WindowHint::default()
            }),
            done_since_ms: done,
        },
        tag: id.to_string(),
        repo: None,
        branch: None,
    }
}

fn snap(sessions: Vec<SessionView>) -> Snapshot {
    Snapshot {
        sessions,
        conflicts: vec![],
    }
}

fn iterm() -> Option<ActiveApp> {
    Some(ActiveApp {
        pid: 77,
        bundle_id: Some("com.googlecode.iterm2".into()),
    })
}

/// 다른 앱을 보고 있고 방해 금지가 아닐 때.
fn heard(w: &mut ChimeWatch, sessions: Vec<SessionView>) -> Option<Chime> {
    w.on_snapshot(&snap(sessions), false, || None)
}

#[test]
fn each_new_wait_or_done_chimes_once() {
    let mut w = ChimeWatch::new(T0);
    assert_eq!(heard(&mut w, vec![session("a", None, None)]), None);
    let waiting = || vec![session("a", Some(T0 + 10), None)];
    assert_eq!(heard(&mut w, waiting()), Some(Chime::Waiting));
    assert_eq!(heard(&mut w, waiting()), None);
    let done = || vec![session("a", None, Some(T0 + 20))];
    assert_eq!(heard(&mut w, done()), Some(Chime::Done));
    assert_eq!(heard(&mut w, done()), None);
    // 확인한 뒤의 다음 대기는 새로 울린다.
    assert_eq!(heard(&mut w, vec![session("a", None, None)]), None);
    let again = vec![session("a", Some(T0 + 30), None)];
    assert_eq!(heard(&mut w, again), Some(Chime::Waiting));
}

#[test]
fn waiting_wins_when_both_start_together() {
    let mut w = ChimeWatch::new(T0);
    let both = vec![
        session("a", None, Some(T0 + 5)),
        session("b", Some(T0 + 6), None),
    ];
    assert_eq!(heard(&mut w, both), Some(Chime::Waiting));
}

#[test]
fn conflict_does_not_mask_the_wait() {
    let mut w = ChimeWatch::new(T0);
    let mut s = session("a", Some(T0 + 1), None);
    s.info.state = PetState::Conflict { level: 2 };
    assert_eq!(heard(&mut w, vec![s]), Some(Chime::Waiting));
}

/// 앱을 다시 켜 되살린 세션의 대기·완료는 앱을 켜기 전에 시작됐다.
#[test]
fn restored_sessions_are_silent() {
    let mut w = ChimeWatch::new(T0);
    let old = vec![
        session("a", Some(T0 - 500), None),
        session("b", None, Some(T0 - 1)),
    ];
    assert_eq!(heard(&mut w, old), None);
}

/// 방해 금지나 소리 끔 동안 시작된 것은 풀린 뒤에도 울리지 않는다.
#[test]
fn silent_period_is_not_replayed() {
    let mut w = ChimeWatch::new(T0);
    let s = || snap(vec![session("a", Some(T0 + 1), None)]);
    assert_eq!(w.on_snapshot(&s(), true, || None), None);
    assert_eq!(w.on_snapshot(&s(), false, || None), None);
}

/// `/clear`는 같은 세션을 새 키로 옮긴다.
#[test]
fn rekeyed_session_does_not_chime_again() {
    let mut w = ChimeWatch::new(T0);
    assert!(heard(&mut w, vec![session("old", None, Some(T0 + 1))]).is_some());
    assert_eq!(
        heard(&mut w, vec![session("new", None, Some(T0 + 1))]),
        None
    );
}

#[test]
fn front_app_silences_only_its_single_session() {
    let mut w = ChimeWatch::new(T0);
    let one = snap(vec![session("a", Some(T0 + 1), None)]);
    assert_eq!(w.on_snapshot(&one, false, iterm), None);
    // 같은 앱에 둘이면 어느 탭을 보는지 모르므로 울린다.
    let two = snap(vec![
        session("a", Some(T0 + 1), None),
        session("b", Some(T0 + 2), None),
    ]);
    assert_eq!(w.on_snapshot(&two, false, iterm), Some(Chime::Waiting));
    // 창을 모르는 세션은 울린다.
    let mut w = ChimeWatch::new(T0);
    let mut s = session("c", Some(T0 + 1), None);
    s.info.window = None;
    assert_eq!(
        w.on_snapshot(&snap(vec![s]), false, iterm),
        Some(Chime::Waiting)
    );
}

#[test]
fn hidden_sessions_are_ignored() {
    let mut w = ChimeWatch::new(T0);
    let mut s = session("a", Some(T0 + 1), Some(T0 + 1));
    s.info.visible = false;
    let snap = snap(vec![s]);
    assert_eq!(w.on_snapshot(&snap, false, || None), None);
    assert!(jump_target(&snap).is_none());
}

#[test]
fn jump_goes_to_the_oldest_wait_then_the_oldest_done() {
    let id = |s: &Snapshot| jump_target(s).map(|v| v.info.key.id.clone());
    let mut all = vec![
        session("done-old", None, Some(1)),
        session("wait-new", Some(9), None),
        session("wait-old", Some(5), None),
        session("done-new", None, Some(2)),
        session("idle", None, None),
    ];
    assert_eq!(id(&snap(all.clone())).as_deref(), Some("wait-old"));
    all.retain(|s| s.info.waiting_since_ms.is_none());
    assert_eq!(id(&snap(all.clone())).as_deref(), Some("done-old"));
    all.retain(|s| s.info.done_since_ms.is_none());
    assert_eq!(id(&snap(all)), None);
}
