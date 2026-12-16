//! 펫 클릭으로 에이전트 창 가져오기(계획 4 Task 7a). 가짜 방법과 가짜 프로세스 목록으로, 창 없이 본다.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use busypets::focus::codex::{ProcScan, TuiProc, codex_target};
use busypets::focus::ids::{TermIds, dev_tty, iterm_uuid, term_ids, valid_id};
use busypets::focus::{
    FocusError, FocusOutcome, FocusTarget, FocusWorker, Focuser, Method, focus_chain,
};
use busypets::ui::overlay_view::{
    HOVER_DELAY_MS, HoverChange, NOTHING_KNOWN_BUBBLE_MS, Pointer, click_ack, focus_request,
    on_focus_done, on_pet_click,
};
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{GuiApp, PetState, SessionInfo, WindowHint};
use pet_core::view::SessionView;
use pet_render::{BodyMask, Placed, Rect, SheetMeta};

const ITERM_BUNDLE: &str = "com.googlecode.iterm2";
const TERMINAL_BUNDLE: &str = "com.apple.Terminal";
const UUID: &str = "A462EB9B-60C9-4514-B1EF-41AE5DCA6DC3";

fn hint(env: &[(&str, &str)]) -> WindowHint {
    WindowHint {
        env: env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>(),
        ..WindowHint::default()
    }
}

fn app(pid: u32, bundle: &str) -> GuiApp {
    GuiApp {
        pid,
        bundle_id: bundle.to_string(),
    }
}

fn target(agent: AgentId, hint: WindowHint) -> FocusTarget {
    FocusTarget {
        agent,
        cwd: PathBuf::from("/Users/dev/work/a"),
        worktree_root: None,
        hint,
    }
}

fn applicable(t: &FocusTarget) -> Vec<Method> {
    Method::ALL.into_iter().filter(|m| m.applies(t)).collect()
}

/// 부른 차례를 적고, 정해 둔 결과를 돌려주는 가짜 방법.
struct Fake<'a> {
    method: Method,
    fail: bool,
    calls: &'a RefCell<Vec<Method>>,
}

impl Focuser for Fake<'_> {
    fn method(&self) -> Method {
        self.method
    }

    fn applies(&self, _t: &FocusTarget) -> bool {
        true
    }

    fn focus(&self, _t: &FocusTarget) -> Result<(), FocusError> {
        self.calls.borrow_mut().push(self.method);
        if self.fail {
            Err(FocusError::Failed("automation denied (-1743)".into()))
        } else {
            Ok(())
        }
    }
}

#[test]
fn iterm_session_id_uuid_after_colon() {
    assert_eq!(iterm_uuid(&format!("w0t1p0:{UUID}")), Some(UUID));
    assert_eq!(iterm_uuid(UUID), None);
    assert_eq!(iterm_uuid("w0t1p0:"), None);
    assert_eq!(iterm_uuid(""), None);
}

#[test]
fn terminal_tty_gets_dev_prefix() {
    assert_eq!(dev_tty("ttys003").as_deref(), Some("/dev/ttys003"));
    // 이미 /dev가 붙었거나 형식이 다르면 쓰지 않는다.
    assert_eq!(dev_tty("/dev/ttys003"), None);
    assert_eq!(dev_tty("ttys003\" & quit"), None);
    assert_eq!(dev_tty(""), None);
}

#[test]
fn focus_ids_are_validated() {
    assert!(valid_id(UUID));
    assert!(valid_id("w1t0p0:A462EB9B-60C9-4514-B1EF-41AE5DCA6DC3"));
    assert!(valid_id("term_d5463d9d-6a0d-4ffb-b7a8-e4aa9821e4ee"));
    for bad in [
        "",
        "abc\"def",
        "abc\ndef",
        "$(touch /tmp/x)",
        "a b",
        "a\\b",
        "a'b",
        "a;b",
    ] {
        assert!(!valid_id(bad), "{bad:?}");
    }

    // 버린 값은 없는 것으로 본다: iTerm2는 UUID 없이(tty로 찾을 수 있을 때만) 남는다.
    for bad in [
        "w0t0p0:ABC\"; do shell script \"touch /tmp/x",
        "w0t0p0:ABC\ntell application \"Finder\" to quit",
        "w0t0p0:$(touch /tmp/x)",
    ] {
        let h = hint(&[
            ("TERM_PROGRAM", "iTerm.app"),
            ("__CFBundleIdentifier", ITERM_BUNDLE),
            ("ITERM_SESSION_ID", bad),
        ]);
        assert_eq!(term_ids(&h), vec![TermIds::Iterm { uuid: None }], "{bad:?}");
        let t = target(AgentId::Claude, h);
        assert!(!Method::Iterm.applies(&t), "{bad:?}");
    }

    // cmux·Orca id도 같다.
    let h = hint(&[
        ("__CFBundleIdentifier", "com.cmuxterm.app"),
        ("CMUX_WORKSPACE_ID", "3A7CAB12-0D80-470E-9435-B06132D60BD5"),
        ("CMUX_SURFACE_ID", "159780A8\" & quit"),
    ]);
    assert!(term_ids(&h).is_empty());
    let h = hint(&[
        ("__CFBundleIdentifier", "com.stablyai.orca"),
        ("ORCA_TERMINAL_HANDLE", "term_$(id)"),
    ]);
    assert!(term_ids(&h).is_empty());
    // 번들 ID와 tty도 형식을 본다.
    let mut h = hint(&[("__CFBundleIdentifier", "com.apple.Terminal\" & quit")]);
    h.tty = Some("ttys003".into());
    assert!(applicable(&target(AgentId::Claude, h)).is_empty());
    let mut h = hint(&[("TERM_PROGRAM", "Apple_Terminal")]);
    h.tty = Some("ttys003; rm".into());
    assert!(!Method::TerminalApp.applies(&target(AgentId::Claude, h)));
}

#[test]
fn leaked_keys_from_other_terminal_are_ignored() {
    // Orca에서 띄운 Terminal.app 셸에는 ORCA_* 값이 그대로 샌다(Step 0). 터미널은 번들 ID로 정한다.
    let mut h = hint(&[
        ("TERM_PROGRAM", "Apple_Terminal"),
        ("__CFBundleIdentifier", TERMINAL_BUNDLE),
        (
            "ORCA_TERMINAL_HANDLE",
            "term_d5463d9d-6a0d-4ffb-b7a8-e4aa9821e4ee",
        ),
        (
            "ITERM_SESSION_ID",
            "w0t0p0:8BFA1ECE-0000-4000-8000-000000000000",
        ),
    ]);
    h.tty = Some("ttys019".into());
    assert_eq!(term_ids(&h), vec![TermIds::TerminalApp]);
    let t = target(AgentId::Claude, h);
    assert_eq!(applicable(&t), vec![Method::TerminalApp, Method::Activate]);

    // 프로세스 사슬의 GUI 앱과 환경 변수의 터미널이 다르면 환경 변수 식별값은 믿지 않는다.
    let mut h = hint(&[
        ("TERM_PROGRAM", "iTerm.app"),
        ("__CFBundleIdentifier", ITERM_BUNDLE),
        ("ITERM_SESSION_ID", &format!("w0t0p0:{UUID}")),
    ]);
    h.tty = Some("ttys019".into());
    h.gui_app = Some(app(42, TERMINAL_BUNDLE));
    assert_eq!(term_ids(&h), vec![TermIds::TerminalApp]);
}

#[test]
fn missing_keys_skip_terminal_focusers() {
    let h = WindowHint {
        gui_app: Some(app(42, ITERM_BUNDLE)),
        ..WindowHint::default()
    };
    let t = target(AgentId::Claude, h);
    // iTerm2 앱인 줄은 알지만 UUID도 tty도 없다.
    assert_eq!(applicable(&t), vec![Method::Activate]);

    let h = WindowHint {
        gui_app: Some(app(42, "com.example.Other")),
        tty: Some("ttys003".into()),
        ..WindowHint::default()
    };
    assert_eq!(
        applicable(&target(AgentId::Claude, h)),
        vec![Method::Activate]
    );
}

#[test]
fn cmux_needs_both_ids() {
    let ws = ("CMUX_WORKSPACE_ID", "3A7CAB12-0D80-470E-9435-B06132D60BD5");
    let sf = ("CMUX_SURFACE_ID", "159780A8-1111-4222-8333-444444444444");
    let bundle = ("__CFBundleIdentifier", "com.cmuxterm.app");
    let ghostty = ("TERM_PROGRAM", "ghostty");
    for env in [vec![bundle, ghostty, ws], vec![bundle, ghostty, sf]] {
        let t = target(AgentId::Claude, hint(&env));
        assert!(!Method::Cmux.applies(&t), "{env:?}");
        // 앱 활성화(번들 ID)는 남는다.
        assert_eq!(applicable(&t), vec![Method::Activate]);
    }
    let t = target(AgentId::Claude, hint(&[bundle, ghostty, ws, sf]));
    assert!(Method::Cmux.applies(&t));
    assert_eq!(
        term_ids(&t.hint),
        vec![TermIds::Cmux {
            workspace: ws.1.into(),
            surface: sf.1.into()
        }]
    );
    // 번들 ID가 없어도 ghostty + cmux 키면 cmux다.
    let t = target(AgentId::Claude, hint(&[ghostty, ws, sf]));
    assert!(Method::Cmux.applies(&t));
}

#[test]
fn chain_order_is_cmux_iterm_terminal_orca_editor_activate() {
    let calls = RefCell::new(Vec::new());
    let mk = |method| Fake {
        method,
        fail: false,
        calls: &calls,
    };
    let fakes: Vec<Fake> = [
        Method::Activate,
        Method::Editor,
        Method::Orca,
        Method::TerminalApp,
        Method::Iterm,
        Method::Cmux,
    ]
    .into_iter()
    .map(mk)
    .collect();
    let refs: Vec<&dyn Focuser> = fakes.iter().map(|f| f as &dyn Focuser).collect();
    let t = target(AgentId::Claude, WindowHint::default());
    assert_eq!(focus_chain(&refs, &t), FocusOutcome::Focused("cmux"));
    assert_eq!(*calls.borrow(), vec![Method::Cmux]);

    // 모두 실패하면 정해진 차례 그대로 부르고, 결과는 NothingKnown이다.
    calls.borrow_mut().clear();
    let fakes: Vec<Fake> = Method::ALL
        .into_iter()
        .rev()
        .map(|method| Fake {
            method,
            fail: true,
            calls: &calls,
        })
        .collect();
    let refs: Vec<&dyn Focuser> = fakes.iter().map(|f| f as &dyn Focuser).collect();
    assert_eq!(focus_chain(&refs, &t), FocusOutcome::NothingKnown);
    assert_eq!(*calls.borrow(), Method::ALL.to_vec());
    assert_eq!(
        Method::ALL.map(|m| m.name()),
        ["cmux", "iterm2", "terminal", "orca", "editor", "activate"]
    );
}

#[test]
fn failed_focuser_falls_through_to_next() {
    let calls = RefCell::new(Vec::new());
    let iterm = Fake {
        method: Method::Iterm,
        fail: true,
        calls: &calls,
    };
    let activate = Fake {
        method: Method::Activate,
        fail: false,
        calls: &calls,
    };
    let t = target(AgentId::Claude, WindowHint::default());
    let out = focus_chain(&[&activate, &iterm], &t);
    assert_eq!(out, FocusOutcome::Focused("activate"));
    assert_eq!(*calls.borrow(), vec![Method::Iterm, Method::Activate]);
}

/// `Method::applies`를 그대로 쓰는 가짜(부르면 성공).
struct ByRule<'a> {
    method: Method,
    calls: &'a RefCell<Vec<Method>>,
}

impl Focuser for ByRule<'_> {
    fn method(&self) -> Method {
        self.method
    }

    fn focus(&self, _t: &FocusTarget) -> Result<(), FocusError> {
        self.calls.borrow_mut().push(self.method);
        Ok(())
    }
}

fn key(id: &str) -> SessionKey {
    SessionKey {
        agent: AgentId::Claude,
        id: id.to_string(),
    }
}

#[test]
fn nothing_known_shows_bubble() {
    let calls = RefCell::new(Vec::new());
    let all: Vec<ByRule> = Method::ALL
        .into_iter()
        .map(|method| ByRule {
            method,
            calls: &calls,
        })
        .collect();
    let refs: Vec<&dyn Focuser> = all.iter().map(|f| f as &dyn Focuser).collect();
    // 식별값도 gui_app도 없다(터미널 밖에서 보낸 hook).
    let t = target(AgentId::Claude, WindowHint::default());
    assert_eq!(focus_chain(&refs, &t), FocusOutcome::NothingKnown);
    assert!(calls.borrow().is_empty());

    // OverlayView::tick은 결과마다 on_focus_done을 부른다: 그려진 펫이면 그 펫 말풍선을 3초 띄운다(커서가 펫 밖이어도).
    let k = key("a");
    let t0 = 10_000;
    let mut p = Pointer::new();
    // 창을 가져왔으면 말풍선이 없다.
    assert_eq!(
        on_focus_done(&mut p, &k, &FocusOutcome::Focused("iterm"), true, t0),
        HoverChange::None
    );
    assert!(p.bubble().is_none());
    assert_eq!(
        on_focus_done(&mut p, &k, &FocusOutcome::NothingKnown, false, t0),
        HoverChange::None,
        "사라진 펫"
    );
    assert!(p.bubble().is_none());
    assert_eq!(
        on_focus_done(&mut p, &k, &FocusOutcome::NothingKnown, true, t0),
        HoverChange::Show(k.clone())
    );
    assert_eq!(p.bubble().map(|b| &b.key), Some(&k));
    assert_eq!(
        p.hover_deadline(),
        Some(t0 + NOTHING_KNOWN_BUBBLE_MS),
        "닫을 시각에 깨운다"
    );
    let out = p.on_cursor(&[], None, 2.0, t0 + NOTHING_KNOWN_BUBBLE_MS - 1);
    assert_eq!(out.hover, HoverChange::None);
    let out = p.on_cursor(&[], None, 2.0, t0 + NOTHING_KNOWN_BUBBLE_MS);
    assert_eq!(out.hover, HoverChange::Hide);
    assert!(p.bubble().is_none());
    assert_eq!(NOTHING_KNOWN_BUBBLE_MS, 3_000);
}

fn meta() -> SheetMeta {
    SheetMeta {
        size: (8, 8),
        frames: vec![Rect {
            x: 0,
            y: 0,
            w: 8,
            h: 8,
        }],
        frame_w: 8,
        frame_h: 8,
        pivot: (4, 8),
        fps: 12,
        looped: true,
        ..SheetMeta::default()
    }
}

fn full_mask() -> BodyMask {
    let mut m = BodyMask::new(8, 8);
    for i in 0..64usize {
        m.bits[i / 64] |= 1 << (i % 64);
    }
    m
}

fn view(k: &SessionKey, state: PetState, window: Option<WindowHint>) -> SessionView {
    SessionView {
        info: SessionInfo {
            key: k.clone(),
            cwd: PathBuf::from("/Users/dev/work/a"),
            state,
            color: 0,
            subagents: 0,
            last_command: None,
            last_tool: None,
            waiting_since_ms: None,
            visible: true,
            last_event_ms: 0,
            window,
            done_since_ms: None,
        },
        tag: "a".into(),
        repo: None,
        branch: None,
    }
}

#[test]
fn click_on_pet_requests_focus_not_bubble() {
    let (m, mask) = (meta(), full_mask());
    let a = key("a");
    let b = key("b");
    let placed = [
        Placed {
            key: a.clone(),
            mask: &mask,
            meta: &m,
            frame: 0,
            x_pt: 100.0,
            y_pt: 180.0,
            flip: false,
            scale: 2,
        },
        Placed {
            key: b.clone(),
            mask: &mask,
            meta: &m,
            frame: 0,
            x_pt: 300.0,
            y_pt: 180.0,
            flip: false,
            scale: 2,
        },
    ];
    let mut h = hint(&[("TERM_PROGRAM", "Apple_Terminal")]);
    h.tty = Some("ttys003".into());
    let views: HashMap<SessionKey, SessionView> = [
        (a.clone(), view(&a, PetState::Idle, Some(h.clone()))),
        (b.clone(), view(&b, PetState::Conflict { level: 2 }, None)),
    ]
    .into_iter()
    .collect();

    // OverlayView::on_click이 쓰는 on_pet_click: 누른 펫의 창 가져오기 요청을 내고 말풍선은 열지 않는다.
    let mut p = Pointer::new();
    for (k, x) in [(&a, 100.0), (&b, 300.0)] {
        let (clicked, req) = on_pet_click(&mut p, &placed, x, 172.0, 2.0, &views);
        assert_eq!(clicked.as_ref(), Some(k));
        let (rk, t) = req.expect("요청 하나");
        assert_eq!(&rk, k);
        assert_eq!(t.agent, AgentId::Claude);
        assert_eq!(t.cwd, PathBuf::from("/Users/dev/work/a"));
        // 클릭은 말풍선을 열지 않는다.
        assert!(p.bubble().is_none());
    }
    // hover로 뜬 말풍선은 펫을 눌러도 그대로다(닫지도 바꾸지도 않는다).
    p.on_cursor(&placed, Some((300.0, 172.0)), 2.0, 0);
    p.on_cursor(&placed, Some((300.0, 172.0)), 2.0, HOVER_DELAY_MS);
    assert_eq!(p.bubble().map(|bb| &bb.key), Some(&b));
    let (clicked, req) = on_pet_click(&mut p, &placed, 100.0, 172.0, 2.0, &views);
    assert_eq!(clicked.as_ref(), Some(&a));
    assert_eq!(req.map(|r| r.0).as_ref(), Some(&a));
    assert_eq!(p.bubble().map(|bb| &bb.key), Some(&b));
    // 빈 곳 클릭은 요청이 없다.
    assert_eq!(
        on_pet_click(&mut p, &placed, 200.0, 172.0, 2.0, &views),
        (None, None)
    );
    let (_, t) = focus_request(Some(&a), &views).unwrap();
    assert_eq!(t.hint, h);
    // 충돌 펫은 식별값이 없어도 요청을 낸다(결과가 NothingKnown이면 말풍선).
    let (_, t) = focus_request(Some(&b), &views).unwrap();
    assert_eq!(t.hint, WindowHint::default());
    // 빈 곳 클릭이나 snapshot에 없는 펫은 요청이 없다.
    assert!(focus_request(None, &views).is_none());
    assert!(focus_request(Some(&key("gone")), &views).is_none());
}

struct FakeProcs(Vec<TuiProc>);

impl ProcScan for FakeProcs {
    fn codex_tuis(&self) -> Vec<TuiProc> {
        self.0.clone()
    }
}

fn tui(pid: u32, cwd: &str, tty: &str, gui: Option<GuiApp>) -> TuiProc {
    TuiProc {
        pid,
        cwd: PathBuf::from(cwd),
        tty: Some(tty.to_string()),
        gui_app: gui,
    }
}

/// 데몬(`codex app-server`)을 처음 띄운 iTerm2 탭의 값.
fn daemon_hint() -> WindowHint {
    let mut h = hint(&[
        ("TERM_PROGRAM", "iTerm.app"),
        ("__CFBundleIdentifier", ITERM_BUNDLE),
        ("ITERM_SESSION_ID", &format!("w0t0p0:{UUID}")),
    ]);
    h.agent_pid = Some(900);
    h.tty = Some("ttys001".into());
    h.gui_app = Some(app(10, ITERM_BUNDLE));
    h
}

#[test]
fn codex_prefers_tui_and_drops_mismatched_env() {
    let t = target(AgentId::Codex, daemon_hint());
    // cwd가 다른 TUI 둘. 세션 cwd의 TUI는 Terminal.app 안에 있다.
    let procs = FakeProcs(vec![
        tui(
            501,
            "/Users/dev/work/other",
            "ttys007",
            Some(app(10, ITERM_BUNDLE)),
        ),
        tui(
            502,
            "/Users/dev/work/a",
            "ttys009",
            Some(app(20, TERMINAL_BUNDLE)),
        ),
    ]);
    let out = codex_target(&t, &procs);
    assert_eq!(out.hint.tty.as_deref(), Some("ttys009"));
    assert_eq!(out.hint.agent_pid, Some(502));
    assert_eq!(out.hint.gui_app, Some(app(20, TERMINAL_BUNDLE)));
    assert!(out.hint.env.is_empty(), "{:?}", out.hint.env);
    assert_eq!(term_ids(&out.hint), vec![TermIds::TerminalApp]);
    assert_eq!(
        applicable(&out),
        vec![Method::TerminalApp, Method::Activate]
    );

    // TUI가 데몬을 띄운 그 탭(같은 앱, 같은 tty)이면 환경 변수 식별값을 남긴다.
    let procs = FakeProcs(vec![tui(
        503,
        "/Users/dev/work/a",
        "ttys001",
        Some(app(10, ITERM_BUNDLE)),
    )]);
    let out = codex_target(&t, &procs);
    assert_eq!(out.hint.env, daemon_hint().env);
    assert_eq!(
        term_ids(&out.hint),
        vec![TermIds::Iterm {
            uuid: Some(UUID.into())
        }]
    );

    // Codex가 아니면 그대로다.
    let t = target(AgentId::Claude, daemon_hint());
    assert_eq!(codex_target(&t, &procs), t);
}

#[test]
fn codex_same_app_other_tty_drops_tab_ids() {
    // TUI가 데몬과 같은 iTerm2의 다른 탭에 있다. 데몬 탭의 UUID를 믿으면 데몬 탭을 앞으로 가져온다.
    let t = target(AgentId::Codex, daemon_hint());
    let procs = FakeProcs(vec![tui(
        504,
        "/Users/dev/work/a",
        "ttys005",
        Some(app(10, ITERM_BUNDLE)),
    )]);
    let out = codex_target(&t, &procs);
    assert_eq!(out.hint.tty.as_deref(), Some("ttys005"));
    assert_eq!(out.hint.agent_pid, Some(504));
    assert!(
        !out.hint.env.contains_key("ITERM_SESSION_ID"),
        "{:?}",
        out.hint.env
    );
    // 탭은 tty로 찾는다.
    assert_eq!(term_ids(&out.hint), vec![TermIds::Iterm { uuid: None }]);

    // cmux·Orca의 탭 식별값도 지운다(탭을 찾을 수 없으니 앱 활성화로 간다).
    for (bundle, keys) in [
        (
            "com.cmuxterm.app",
            &[("CMUX_WORKSPACE_ID", "ws-1"), ("CMUX_SURFACE_ID", "sf-1")][..],
        ),
        (
            "com.stablyai.orca",
            &[("ORCA_TERMINAL_HANDLE", "term_1")][..],
        ),
        ("com.apple.Terminal", &[("TERM_SESSION_ID", "w0t0p0:x")][..]),
    ] {
        let mut env: Vec<(&str, &str)> = vec![("__CFBundleIdentifier", bundle)];
        env.extend_from_slice(keys);
        let mut h = hint(&env);
        h.tty = Some("ttys001".into());
        h.gui_app = Some(app(30, bundle));
        let t = target(AgentId::Codex, h);
        let procs = FakeProcs(vec![tui(
            505,
            "/Users/dev/work/a",
            "ttys006",
            Some(app(30, bundle)),
        )]);
        let out = codex_target(&t, &procs);
        for (k, _) in keys {
            assert!(!out.hint.env.contains_key(*k), "{bundle}: {k} 남음");
        }
        assert_eq!(
            out.hint.env.get("__CFBundleIdentifier").map(String::as_str),
            Some(bundle)
        );
    }
}

#[test]
fn codex_ambiguous_tui_activates_app_only() {
    let t = target(AgentId::Codex, daemon_hint());
    for procs in [
        FakeProcs(vec![
            tui(
                501,
                "/Users/dev/work/a",
                "ttys007",
                Some(app(10, ITERM_BUNDLE)),
            ),
            tui(
                502,
                "/Users/dev/work/a",
                "ttys009",
                Some(app(10, ITERM_BUNDLE)),
            ),
        ]),
        FakeProcs(Vec::new()),
    ] {
        let out = codex_target(&t, &procs);
        assert!(out.hint.env.is_empty());
        assert_eq!(out.hint.tty, None);
        assert_eq!(out.hint.gui_app, Some(app(10, ITERM_BUNDLE)));
        assert_eq!(applicable(&out), vec![Method::Activate]);
    }
}

#[test]
fn focus_worker_keeps_last_request() {
    // 첫 요청이 도는 동안 온 클릭은 마지막 것 하나만 남는다.
    let (started_tx, started_rx) = mpsc::channel::<String>();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let worker = FocusWorker::spawn(move |t: &FocusTarget| {
        started_tx
            .send(t.cwd.display().to_string())
            .expect("test alive");
        go_rx.recv().expect("test alive");
        FocusOutcome::NothingKnown
    });
    let req = |id: &str| {
        let mut t = target(AgentId::Claude, WindowHint::default());
        t.cwd = PathBuf::from(id);
        (key(id), t)
    };
    let (k, t) = req("1");
    worker.request(k, t);
    assert_eq!(
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        "1"
    );
    for id in ["2", "3", "4"] {
        let (k, t) = req(id);
        worker.request(k, t);
    }
    go_tx.send(()).unwrap();
    assert_eq!(
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        "4"
    );
    go_tx.send(()).unwrap();
    let mut done = Vec::new();
    for _ in 0..500 {
        while let Some(d) = worker.try_done() {
            done.push(d);
        }
        if done.len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        done,
        vec![
            (key("1"), FocusOutcome::NothingKnown),
            (key("4"), FocusOutcome::NothingKnown)
        ]
    );
    assert!(started_rx.try_recv().is_err());
}

/// 펫 클릭은 그 세션의 확인 안 된 완료를 확인한다(스펙 6.3 "완료 확인" ①). 완료가 아니면 보내지 않는다.
#[test]
fn click_acks_done() {
    let (a, b) = (key("a"), key("b"));
    let mut done = view(&a, PetState::Done, None);
    done.info.done_since_ms = Some(1_000);
    // 승인 대기에 가려도 확인 전 완료가 있으면 확인한다.
    let mut hidden = view(&b, PetState::Waiting, None);
    hidden.info.done_since_ms = Some(1_000);
    let views = HashMap::from([(a.clone(), done), (b.clone(), hidden)]);
    assert_eq!(click_ack(Some(&a), &views), Some(a.clone()));
    assert_eq!(click_ack(Some(&b), &views), Some(b.clone()));
    let views = HashMap::from([(a.clone(), view(&a, PetState::Idle, None))]);
    assert_eq!(click_ack(Some(&a), &views), None);
    assert_eq!(click_ack(None, &views), None);
    assert_eq!(click_ack(Some(&key("gone")), &views), None);
}
