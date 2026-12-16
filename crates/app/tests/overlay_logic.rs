//! 오버레이 판정 로직(계획 4 Task 7). 창 없이 띠 계산, 클릭 통과, hover 말풍선만 본다.

use busypets::l10n::{Lang, state_msg, tr};
use busypets::platform::BandGeometry;
use busypets::ui::overlay_view::{
    BAND_HEIGHT_PT, HOVER_DELAY_MS, HoverChange, Pointer, ScreenInfo, SheetPlan, SheetSlot,
    WAKE_SLACK_MS, Wake, bottom_band, pet_sheet_plan, state_label,
};
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::PetState;
use pet_render::{BodyMask, PetAnim, Placed, Rect, SheetMeta};

const SF: f64 = 2.0;

fn key(id: &str) -> SessionKey {
    SessionKey {
        agent: AgentId::Claude,
        id: id.to_string(),
    }
}

/// 8×8 프레임 하나, pivot (4, 8). 가운데 4×4(2..6)가 몸이고 나머지는 glow 자리(몸 아님).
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

/// 배율 2로 pivot을 (100, 180)에 둔 펫. 프레임은 (92, 164)–(108, 180)pt, 몸은 (96, 168)–(104, 176)pt.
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

const BODY: (f64, f64) = (100.0, 172.0);
const GLOW: (f64, f64) = (93.0, 165.0);
const EMPTY: (f64, f64) = (400.0, 100.0);
/// 말풍선 사각형(x, y, 폭, 높이 pt)과 그 안의 점.
const BUBBLE: (f64, f64, f64, f64) = (60.0, 40.0, 80.0, 60.0);
const ON_BUBBLE: (f64, f64) = (100.0, 70.0);

fn screen(x: f64, y: f64, w: f64, h: f64, scale_factor: f64) -> ScreenInfo {
    ScreenInfo {
        frame_pt: (x, y, w, h),
        scale_factor,
    }
}

#[test]
fn band_uses_primary_screen_frame() {
    // 0번(주 모니터)의 frame 아래 200pt. 두 번째 화면이나 visibleFrame(Dock·메뉴 막대를 뺀 영역)이 아니다.
    let screens = [
        screen(0.0, 0.0, 1512.0, 982.0, 2.0),
        screen(1512.0, -200.0, 2560.0, 1440.0, 1.0),
    ];
    let band = bottom_band(&screens, BAND_HEIGHT_PT).unwrap();
    assert_eq!(
        band,
        BandGeometry {
            origin_pt: (0.0, 0.0),
            size_pt: (1512.0, 200.0),
            scale_factor: 2.0,
        }
    );
    assert_eq!(bottom_band(&[], BAND_HEIGHT_PT), None);
}

#[test]
fn band_follows_primary_change() {
    let before = [
        screen(0.0, 0.0, 1512.0, 982.0, 2.0),
        screen(1512.0, 0.0, 2560.0, 1440.0, 1.0),
    ];
    let a = bottom_band(&before, BAND_HEIGHT_PT).unwrap();
    // 해상도 변경
    let resized = [screen(0.0, 0.0, 1800.0, 1169.0, 2.0)];
    let b = bottom_band(&resized, BAND_HEIGHT_PT).unwrap();
    assert_ne!(a, b);
    assert_eq!(b.size_pt, (1800.0, 200.0));
    // 주 모니터를 외장 화면으로 바꿈: 0번이 그 화면이 된다(AppKit은 주 모니터를 원점에 둔다).
    let swapped = [
        screen(0.0, 0.0, 2560.0, 1440.0, 1.0),
        screen(-1512.0, 0.0, 1512.0, 982.0, 2.0),
    ];
    let c = bottom_band(&swapped, BAND_HEIGHT_PT).unwrap();
    assert_eq!(c.size_pt, (2560.0, 200.0));
    assert_eq!(c.scale_factor, 1.0);
    assert_ne!(a, c);
}

#[test]
fn click_through_only_over_body_or_bubble() {
    let (k, m, mt) = (key("a"), mask(), meta());
    let pets = [placed(&k, &m, &mt)];
    let mut p = Pointer::new();
    let at = |p: &mut Pointer, xy: (f64, f64), now| p.on_cursor(&pets, Some(xy), SF, now);

    assert!(at(&mut p, BODY, 0).accepts_mouse, "몸 위");
    assert!(!at(&mut p, GLOW, 10).accepts_mouse, "glow 위");
    assert!(!at(&mut p, EMPTY, 20).accepts_mouse, "빈 곳");

    // 말풍선을 띄운다(몸 위 400ms).
    at(&mut p, BODY, 100);
    assert_eq!(at(&mut p, BODY, 500).hover, HoverChange::Show(k.clone()));
    p.set_bubble_rect(Some(BUBBLE));
    assert!(at(&mut p, ON_BUBBLE, 520).accepts_mouse, "말풍선 위");
    assert_eq!(
        p.on_click(&pets, ON_BUBBLE.0, ON_BUBBLE.1, SF),
        Some(k.clone())
    );
    assert_eq!(p.on_click(&pets, BODY.0, BODY.1, SF), Some(k.clone()));
    assert_eq!(p.on_click(&pets, GLOW.0, GLOW.1, SF), None);
}

#[test]
fn outside_band_is_not_hit() {
    let (k, m, mt) = (key("a"), mask(), meta());
    let pets = [placed(&k, &m, &mt)];
    let mut p = Pointer::new();
    assert!(p.on_cursor(&pets, Some(BODY), SF, 0).accepts_mouse);
    // 띠 밖(커서 폴링이 None을 준다)이면 클릭을 받지 않는다.
    let out = p.on_cursor(&pets, None, SF, 10);
    assert!(!out.accepts_mouse);
    assert!(!p.accepts());
    // 띠 좌표 밖(음수 y)도 맞지 않는다.
    assert!(
        !p.on_cursor(&pets, Some((100.0, -5.0)), SF, 20)
            .accepts_mouse
    );
}

#[test]
fn hover_shows_bubble_after_delay_and_hides_on_leave() {
    let (k, m, mt) = (key("a"), mask(), meta());
    let pets = [placed(&k, &m, &mt)];
    let mut p = Pointer::new();
    let t0 = 1_000;
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, t0).hover,
        HoverChange::None
    );
    assert_eq!(p.hover_deadline(), Some(t0 + HOVER_DELAY_MS));
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, t0 + 399).hover,
        HoverChange::None
    );
    assert!(p.bubble().is_none());
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, t0 + 400).hover,
        HoverChange::Show(k.clone())
    );
    assert_eq!(p.bubble().map(|b| &b.key), Some(&k));
    p.set_bubble_rect(Some(BUBBLE));
    // 머무르는 동안은 다시 띄우지 않는다.
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, t0 + 600).hover,
        HoverChange::None
    );
    // 빈 곳으로 나가면 닫힌다.
    assert_eq!(
        p.on_cursor(&pets, Some(EMPTY), SF, t0 + 700).hover,
        HoverChange::Hide
    );
    assert!(p.bubble().is_none());
    // 다시 들어오면 처음부터 400ms를 기다린다.
    p.on_cursor(&pets, Some(BODY), SF, t0 + 800);
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, t0 + 1_100).hover,
        HoverChange::None
    );
    // glow 위로 빠지면 hover가 끊긴다(몸이 아니다).
    p.on_cursor(&pets, Some(GLOW), SF, t0 + 1_150);
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, t0 + 1_250).hover,
        HoverChange::None
    );
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, t0 + 1_649).hover,
        HoverChange::None
    );
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, t0 + 1_650).hover,
        HoverChange::Show(k)
    );
}

#[test]
fn bubble_stays_while_cursor_on_bubble() {
    let (k, m, mt) = (key("a"), mask(), meta());
    let pets = [placed(&k, &m, &mt)];
    let mut p = Pointer::new();
    p.on_cursor(&pets, Some(BODY), SF, 0);
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, HOVER_DELAY_MS).hover,
        HoverChange::Show(k.clone())
    );
    p.set_bubble_rect(Some(BUBBLE));
    // 몸에서 말풍선으로 옮겨 가면 열린 채다.
    let out = p.on_cursor(&pets, Some(ON_BUBBLE), SF, 500);
    assert_eq!(out.hover, HoverChange::None);
    assert!(out.accepts_mouse);
    assert_eq!(p.bubble().map(|b| &b.key), Some(&k));
    let out = p.on_cursor(&pets, Some(ON_BUBBLE), SF, 5_000);
    assert_eq!(out.hover, HoverChange::None);
    // 말풍선에서 다시 몸으로 와도 열린 채, 둘 다 떠나면 닫힌다.
    assert_eq!(
        p.on_cursor(&pets, Some(BODY), SF, 5_100).hover,
        HoverChange::None
    );
    assert_eq!(
        p.on_cursor(&pets, Some(EMPTY), SF, 5_200).hover,
        HoverChange::Hide
    );
}

#[test]
fn bubble_state_uses_menu_wording() {
    // 말풍선의 상태 이름은 메뉴와 같은 문구다(언어도 같다).
    for lang in [Lang::Ko, Lang::En] {
        for st in [
            PetState::Idle,
            PetState::Thinking,
            PetState::Typing,
            PetState::Building,
            PetState::Juggling,
            PetState::Waiting,
            PetState::Done,
            PetState::Error,
        ] {
            assert_eq!(state_label(st, lang), tr(state_msg(st), lang), "{st:?}");
        }
    }
    assert_eq!(state_label(PetState::Waiting, Lang::Ko), "승인 대기");
    assert_eq!(
        state_label(PetState::Conducting { n: 3 }, Lang::En),
        "Conducting (3)"
    );
    assert_eq!(
        state_label(PetState::Conflict { level: 2 }, Lang::Ko),
        "충돌 (2단계)"
    );
    assert_eq!(
        state_label(PetState::Conflict { level: 2 }, Lang::En),
        "Conflict (level 2)"
    );
}

// ---- 깨우기와 펫 시트 자리 (계획 4 Task 12 CPU) ----

#[test]
fn lazy_work_rides_on_the_next_frame() {
    // 그리기(정확)만 있으면 그 시각, 늦어도 되는 일만 있으면 기한 + 여유.
    assert_eq!(Wake::exact(1_083).at(), Some(1_083));
    assert_eq!(Wake::lazy(1_000).at(), Some(1_000 + WAKE_SLACK_MS));
    assert_eq!(Wake::default().at(), None);
    // 여유 안에 프레임이 있으면 따로 깨우지 않고 그 프레임에 같이 한다(띠 확인·메뉴가 12fps 프레임에 붙는다).
    let frame = Wake::exact(1_083).merge(Wake::lazy(1_000));
    assert_eq!(frame.at(), Some(1_083));
    // 프레임이 여유보다 멀면 기한 + 여유에 깬다.
    let far = Wake::exact(1_000 + WAKE_SLACK_MS + 50).merge(Wake::lazy(1_000));
    assert_eq!(far.at(), Some(1_000 + WAKE_SLACK_MS));
    // 합치면 정확한 일과 늦어도 되는 일 각각의 가장 이른 기한을 쓴다.
    let merged = Wake {
        exact: Some(500),
        lazy: Some(900),
    }
    .merge(Wake {
        exact: Some(700),
        lazy: Some(800),
    });
    assert_eq!(
        merged,
        Wake {
            exact: Some(500),
            lazy: Some(800)
        }
    );
}

#[test]
fn one_shot_sheet_keeps_the_state_sheet() {
    let idle = (PetAnim::Idle, 3);
    let hop = (PetAnim::IdleHop, 3);
    // 상태 시트가 있고 idle-hop이 오면: 잠깐 쓰는 자리에 올리고 상태 시트는 둔다.
    assert_eq!(
        pet_sheet_plan(hop, PetAnim::Idle, Some(idle), None),
        SheetPlan {
            show: SheetSlot::Extra,
            upload: true,
            release_extra: false
        }
    );
    // 이미 올린 잠깐 시트면 다시 올리지 않는다.
    assert_eq!(
        pet_sheet_plan(hop, PetAnim::Idle, Some(idle), Some(hop)),
        SheetPlan {
            show: SheetSlot::Extra,
            upload: false,
            release_extra: false
        }
    );
    // 상태 애니메이션으로 돌아오면 올리지 않고 상태 시트를 보이며 잠깐 시트는 놓는다(메모리는 전과 같다).
    assert_eq!(
        pet_sheet_plan(idle, PetAnim::Idle, Some(idle), Some(hop)),
        SheetPlan {
            show: SheetSlot::Base,
            upload: false,
            release_extra: true
        }
    );
    // 상태가 바뀌면(Idle → Typing) 상태 자리에 새 시트를 올린다.
    assert_eq!(
        pet_sheet_plan((PetAnim::Typing, 3), PetAnim::Typing, Some(idle), None),
        SheetPlan {
            show: SheetSlot::Base,
            upload: true,
            release_extra: false
        }
    );
    // 색이 바뀌어도 다시 올린다.
    assert_eq!(
        pet_sheet_plan((PetAnim::Idle, 4), PetAnim::Idle, Some(idle), None),
        SheetPlan {
            show: SheetSlot::Base,
            upload: true,
            release_extra: false
        }
    );
    // 처음(enter): 상태 시트가 아직 없어도 잠깐 자리에 올린다.
    assert_eq!(
        pet_sheet_plan((PetAnim::Enter, 3), PetAnim::Idle, None, None),
        SheetPlan {
            show: SheetSlot::Extra,
            upload: true,
            release_extra: false
        }
    );
}
