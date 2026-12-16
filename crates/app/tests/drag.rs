//! 펫 끌어 옮기기(2026-12-16 사용자 결정): 누른 채 조금(문턱) 넘게 움직이면 끌기, 아니면 클릭이다.
//! 끌기는 창 가져오기와 완료 확인을 하지 않고, 클릭은 지금처럼 한다. 창 없이 판정 로직만 본다.

use std::collections::HashMap;
use std::path::PathBuf;

use busypets::platform::OverlayEvent;
use busypets::ui::overlay_view::{
    DRAG_THRESHOLD_PT, HOVER_DELAY_MS, Pointer, PressChange, click_ack, on_pet_mouse,
};
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{PetState, SessionInfo};
use pet_core::view::SessionView;
use pet_render::{BodyMask, Placed, Rect, SheetMeta};

const SF: f64 = 2.0;
/// 몸 가운데(pt). 펫 pivot은 (100, 180), 몸은 (96, 168)–(104, 176)pt.
const BODY: (f64, f64) = (100.0, 172.0);

fn key(id: &str) -> SessionKey {
    SessionKey {
        agent: AgentId::Claude,
        id: id.to_string(),
    }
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

fn mask() -> BodyMask {
    let mut m = BodyMask::new(8, 8);
    for y in 2..6u32 {
        for x in 2..6u32 {
            let i = (y * 8 + x) as usize;
            m.bits[i / 64] |= 1 << (i % 64);
        }
    }
    m
}

fn placed<'a>(k: &SessionKey, mask: &'a BodyMask, meta: &'a SheetMeta) -> Placed<'a> {
    Placed {
        key: k.clone(),
        mask,
        meta,
        frame: 0,
        x_pt: 100.0,
        y_pt: 180.0,
        flip: false,
        scale: 2,
    }
}

/// 확인 안 된 완료가 있는 세션(클릭이면 완료 확인 대상).
fn views(k: &SessionKey) -> HashMap<SessionKey, SessionView> {
    let v = SessionView {
        info: SessionInfo {
            key: k.clone(),
            cwd: PathBuf::from("/Users/dev/work/a"),
            state: PetState::Done,
            color: 0,
            subagents: 0,
            last_command: None,
            last_tool: None,
            waiting_since_ms: None,
            visible: true,
            last_event_ms: 0,
            window: None,
            done_since_ms: Some(1),
        },
        tag: "a".into(),
        repo: None,
        branch: None,
    };
    [(k.clone(), v)].into_iter().collect()
}

fn press(x: f64, y: f64) -> OverlayEvent {
    OverlayEvent::Press { x_pt: x, y_pt: y }
}

fn drag(x: f64, y: f64) -> OverlayEvent {
    OverlayEvent::Drag { x_pt: x, y_pt: y }
}

fn release(x: f64, y: f64) -> OverlayEvent {
    OverlayEvent::Release { x_pt: x, y_pt: y }
}

#[test]
fn threshold_is_small() {
    assert!((3.0..=4.0).contains(&DRAG_THRESHOLD_PT));
}

#[test]
fn small_wiggle_is_still_a_click_that_focuses_and_acks() {
    let (m, mk, a) = (meta(), mask(), key("a"));
    let pl = [placed(&a, &mk, &m)];
    let vs = views(&a);
    let mut p = Pointer::new();
    // 누르기만으로는 아직 아무 일도 없다(클릭인지 끌기인지 모른다).
    assert_eq!(
        on_pet_mouse(&mut p, &pl, press(BODY.0, BODY.1), SF, &vs),
        (PressChange::None, None)
    );
    assert!(p.pressed());
    // 문턱 안의 손떨림은 끌기가 아니다.
    let jitter = DRAG_THRESHOLD_PT - 0.5;
    let (c, req) = on_pet_mouse(&mut p, &pl, drag(BODY.0 + jitter, BODY.1), SF, &vs);
    assert_eq!((c, req), (PressChange::None, None));
    // 놓으면 클릭: 지금처럼 창 가져오기 요청과 완료 확인.
    let (c, req) = on_pet_mouse(&mut p, &pl, release(BODY.0 + jitter, BODY.1), SF, &vs);
    assert_eq!(c, PressChange::Click(Some(a.clone())));
    assert_eq!(req.map(|r| r.0), Some(a.clone()));
    assert_eq!(click_ack(c.clicked(), &vs), Some(a.clone()));
    assert!(!p.pressed());
}

#[test]
fn press_on_nothing_clicks_nothing() {
    let (m, mk, a) = (meta(), mask(), key("a"));
    let pl = [placed(&a, &mk, &m)];
    let vs = views(&a);
    let mut p = Pointer::new();
    on_pet_mouse(&mut p, &pl, press(300.0, 172.0), SF, &vs);
    // 빈 곳에서 시작한 움직임은 끌기가 아니다.
    assert_eq!(
        on_pet_mouse(&mut p, &pl, drag(340.0, 100.0), SF, &vs),
        (PressChange::None, None)
    );
    let (c, req) = on_pet_mouse(&mut p, &pl, release(340.0, 100.0), SF, &vs);
    assert_eq!((c, req), (PressChange::Click(None), None));
}

#[test]
fn drag_moves_pet_and_never_focuses_or_acks() {
    let (m, mk, a) = (meta(), mask(), key("a"));
    let pl = [placed(&a, &mk, &m)];
    let vs = views(&a);
    let mut p = Pointer::new();
    on_pet_mouse(&mut p, &pl, press(BODY.0, BODY.1), SF, &vs);
    let past = DRAG_THRESHOLD_PT + 0.5;
    let (c, req) = on_pet_mouse(&mut p, &pl, drag(BODY.0, BODY.1 - past), SF, &vs);
    assert_eq!(
        c,
        PressChange::DragStart {
            key: a.clone(),
            from: BODY,
            to: (BODY.0, BODY.1 - past),
        }
    );
    assert!(req.is_none());
    assert_eq!(p.dragging(), Some(&a));
    // 띠 밖(음수 y)으로 나가도 끌기는 이어진다(놓을 때까지 그 펫).
    let (c, req) = on_pet_mouse(&mut p, &pl, drag(400.0, -50.0), SF, &vs);
    assert_eq!(
        c,
        PressChange::DragMove {
            key: a.clone(),
            to: (400.0, -50.0),
        }
    );
    assert!(req.is_none());
    // 문턱 안으로 돌아와도 한 번 끌기가 되면 끌기다.
    let (c, _) = on_pet_mouse(&mut p, &pl, drag(BODY.0, BODY.1), SF, &vs);
    assert!(matches!(c, PressChange::DragMove { .. }));
    // 놓으면 떨어뜨리기: 창 가져오기도 완료 확인도 없다.
    let (c, req) = on_pet_mouse(&mut p, &pl, release(BODY.0, BODY.1), SF, &vs);
    assert_eq!(
        c,
        PressChange::Drop {
            key: a.clone(),
            at: BODY,
        }
    );
    assert!(req.is_none());
    assert_eq!(c.clicked(), None);
    assert_eq!(click_ack(c.clicked(), &vs), None);
    assert!(!p.pressed() && p.dragging().is_none());
    // 끌고 난 뒤의 클릭은 다시 클릭이다.
    on_pet_mouse(&mut p, &pl, press(BODY.0, BODY.1), SF, &vs);
    let (c, req) = on_pet_mouse(&mut p, &pl, release(BODY.0, BODY.1), SF, &vs);
    assert_eq!(c, PressChange::Click(Some(a.clone())));
    assert!(req.is_some());
}

#[test]
fn press_keeps_mouse_and_drag_closes_bubble_and_blocks_hover() {
    let (m, mk, a) = (meta(), mask(), key("a"));
    let pl = [placed(&a, &mk, &m)];
    let vs = views(&a);
    let mut p = Pointer::new();
    // hover로 말풍선을 띄운 뒤 그 펫을 잡는다.
    p.on_cursor(&pl, Some(BODY), SF, 0);
    p.on_cursor(&pl, Some(BODY), SF, HOVER_DELAY_MS);
    assert!(p.bubble().is_some());
    on_pet_mouse(&mut p, &pl, press(BODY.0, BODY.1), SF, &vs);
    on_pet_mouse(&mut p, &pl, drag(BODY.0 + 20.0, BODY.1), SF, &vs);
    // 끌기가 시작되면 말풍선은 닫힌다.
    assert!(p.bubble().is_none());
    // 누르고 있는 동안은 커서가 몸 밖·띠 밖이어도 창이 마우스를 받는다(놓는 이벤트를 놓치지 않게).
    // 말풍선은 다시 뜨지 않는다.
    for (t, cur) in [(500, Some((300.0, 10.0))), (600, None), (2_000, Some(BODY))] {
        let out = p.on_cursor(&pl, cur, SF, t);
        assert!(out.accepts_mouse, "t={t}");
        assert!(p.bubble().is_none(), "t={t}");
    }
    on_pet_mouse(&mut p, &pl, release(300.0, 10.0), SF, &vs);
    // 놓은 뒤에는 평소처럼: 몸 밖이면 통과.
    let out = p.on_cursor(&pl, Some((300.0, 10.0)), SF, 3_000);
    assert!(!out.accepts_mouse);
}

#[test]
fn release_without_press_does_nothing() {
    let (m, mk, a) = (meta(), mask(), key("a"));
    let pl = [placed(&a, &mk, &m)];
    let vs = views(&a);
    let mut p = Pointer::new();
    assert_eq!(
        on_pet_mouse(&mut p, &pl, drag(BODY.0 + 30.0, BODY.1), SF, &vs),
        (PressChange::None, None)
    );
    assert_eq!(
        on_pet_mouse(&mut p, &pl, release(BODY.0, BODY.1), SF, &vs),
        (PressChange::None, None)
    );
}
