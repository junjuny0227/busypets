//! 오버레이 화면: 무대와 레이어 연결, 클릭·hover 판정 (계획 4 Task 7).
//!
//! OS와 무관한 판단(띠 계산, 클릭 통과와 hover 말풍선, 레이어 사각형, 말풍선 자리와 글)은 이 파일 위쪽의
//! 순수 함수와 [`Pointer`]이고 `tests/overlay_logic.rs`가 창 없이 확인한다. macOS의 `OverlayView`는 아래
//! `view` 모듈이다: 엔진 `Snapshot` → `Stage` → 펫마다 CALayer + IOSurface(`LayerPresenter`).
//!
//! 좌표는 모두 띠 왼쪽 위가 원점이고 y가 아래로 커지는 pt다(`pet-render`와 같다).

use std::collections::HashMap;

use pet_core::event::SessionKey;
use pet_core::session::PetState;
use pet_core::view::SessionView;
use pet_render::stage::{TAG_HEAD_GAP_PT, TAG_MAX_ROWS, TAG_ROW_GAP_PT};
use pet_render::{
    Anchor, Effects, PetAnim, PetPack, Placed, Rect, SheetMeta, bubble_height, frame_origin,
    hit_test, place_bubble, snap_to_pixel, tag_height,
};

use crate::focus::{FocusOutcome, FocusTarget};
use crate::l10n::{Lang, Msg, fill, state_msg, tr};
use crate::platform::{BandGeometry, OverlayEvent};
/// 같은 펫 몸 위에 이만큼 머무르면 말풍선을 띄운다.
pub const HOVER_DELAY_MS: u64 = 400;
/// 띠 자리(해상도, 모니터 연결·해제, 주 모니터 변경)를 다시 계산하는 간격.
pub const BAND_CHECK_MS: u64 = 1_000;
/// 커서 폴링 간격: 띠 안이거나 기다리는 펫이 있으면 30Hz, 아니면 4Hz.
pub const POLL_NEAR_MS: u64 = 33;
pub const POLL_FAR_MS: u64 = 250;
/// 말풍선 꼬리 끝과 펫 머리 사이(pt).
pub const BUBBLE_GAP_PT: f64 = 2.0;
/// 말풍선 한 줄 최대 글자 수(넘으면 `…`로 자른다).
pub const BUBBLE_LINE_CHARS: usize = 40;
/// 펫을 눌렀는데 가져올 창을 모르면(`FocusOutcome::NothingKnown`) 그 펫 말풍선을 이만큼 띄운다(Task 7a).
pub const NOTHING_KNOWN_BUBBLE_MS: u64 = 3_000;
/// 누른 자리에서 이 거리(pt)보다 멀리 움직이면 클릭이 아니라 끌기다(2026-12-16 끌어 옮기기). 클릭 중 손떨림은 넘지 않는다.
pub const DRAG_THRESHOLD_PT: f64 = 3.0;

/// 화면 하나. `frame_pt`는 (x, y, 폭, 높이), AppKit 전역 좌표(주 모니터 왼쪽 아래 원점)이고 `visibleFrame`이 아니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenInfo {
    pub frame_pt: (f64, f64, f64, f64),
    pub scale_factor: f64,
}

/// 주 모니터(0번, 메뉴 막대가 있는 화면)의 `frame` 아래쪽 `height_pt` 띠. 화면이 없으면 None.
/// Dock을 피하지 않는다(펫은 Dock 위에 그린다, Global Constraints).
pub fn bottom_band(screens: &[ScreenInfo], height_pt: f64) -> Option<BandGeometry> {
    let s = screens.first()?;
    let (x, y, w, h) = s.frame_pt;
    Some(BandGeometry {
        origin_pt: (x, y),
        size_pt: (w, height_pt.min(h)),
        scale_factor: s.scale_factor,
    })
}

// ---- 띠 높이 (펫 크기·글자 크기, 2026-12-16 사용자 결정) ----

/// 말풍선 최대 줄 수(이름표를 끄면 이름 줄이 더해진다, [`bubble_lines`]).
pub const BUBBLE_MAX_LINES: u32 = 3;

/// 띠 높이를 정하는 그림·글꼴 치수(1배율 px). [`band_metrics`]가 펫 팩, 이펙트, 글꼴에서 읽는다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BandMetrics {
    /// 띠 아래 끝에서 가장 높은 그림(펫 프레임, 이펙트) 꼭대기까지.
    pub art_top_px: u32,
    /// 띠 아래 끝에서 가장 높은 머리(펫 시트의 `anchors.head`, mini 제외)까지. 이름표와 말풍선은 이 위에 놓인다.
    pub head_px: u32,
    /// 글꼴 한 줄 높이.
    pub line_px: u32,
}

/// 펫 팩과 이펙트에서 [`BandMetrics`]를 읽는다. 펫 발(idle pivot)은 idle 프레임 아래 끝이 띠 아래 끝에 닿는
/// 자리다(`Stage`와 같다). 머리 이펙트는 가장 높은 머리 위에 얹는 것으로 셈한다.
pub fn band_metrics(pack: &PetPack, effects: &Effects, line_px: u32) -> BandMetrics {
    let idle = &pack.resolve(PetAnim::Idle).0.meta;
    let feet = idle.frame_h as i32 - idle.pivot.1;
    let pets = pack
        .sheets
        .iter()
        // mini는 작은 펫이고, held는 끄는 동안(창을 화면 높이로 키운 동안)만 그린다.
        .filter(|(a, _)| **a != PetAnim::Mini && **a != PetAnim::Held)
        .map(|(_, s)| &s.meta);
    let head = pets
        .clone()
        .map(|m| m.anchors.get("head").map_or(m.frame_h as i32 / 2, |h| -h.1))
        .max()
        .unwrap_or(0);
    let frame_top = pets.map(|m| m.pivot.1).max().unwrap_or(0);
    let effect_top = effects
        .map
        .values()
        .map(|(m, _, anchor)| match anchor {
            Anchor::Head => head + m.pivot.1,
            Anchor::Feet | Anchor::Between => m.pivot.1,
        })
        .max()
        .unwrap_or(0);
    let px = |v: i32| v.max(0) as u32;
    BandMetrics {
        art_top_px: px(feet + frame_top.max(effect_top)),
        head_px: px(feet + head),
        line_px,
    }
}

/// 띠 높이(pt). 펫 배율 `pet_scale`의 그림 전체와, 가장 높은 머리 위에 글자 배율 `text_scale`의 이름표
/// [`TAG_MAX_ROWS`]줄이나 [`BUBBLE_MAX_LINES`]줄 말풍선 중 큰 쪽이 들어가는 높이다. 띠 높이는 여기서만 정한다.
pub fn band_height_pt(m: &BandMetrics, pet_scale: u32, text_scale: u32) -> f64 {
    let (p, t) = (pet_scale.max(1) as f64, text_scale.max(1) as f64);
    let rows = TAG_MAX_ROWS as f64;
    let tags =
        TAG_HEAD_GAP_PT + rows * tag_height(m.line_px) as f64 * t + (rows - 1.0) * TAG_ROW_GAP_PT;
    let bubble = BUBBLE_GAP_PT + bubble_height(m.line_px, BUBBLE_MAX_LINES) as f64 * t;
    let above_head = m.head_px as f64 * p + tags.max(bubble);
    (m.art_top_px as f64 * p).max(above_head).ceil()
}

/// 끄는 펫을 띠 위 끝보다 더 올릴 수 있는 높이(pt, 2026-12-17 사용자 결정: 화면 어디로든 끌기). 띠 위 끝에서
/// `visible_top_pt`(주 모니터 `visibleFrame` 위 끝, AppKit 전역 좌표)까지이고, 물리 픽셀에 맞춰 내린다(키운 창
/// 안에서 띠 그림을 이만큼 내려도 픽셀 정렬이 그대로다). 음수면 0.
pub fn lift_room_pt(band: &BandGeometry, visible_top_pt: f64) -> f64 {
    let top = band.origin_pt.1 + band.size_pt.1;
    let sf = band.scale_factor.max(1.0);
    (((visible_top_pt - top) * sf).floor() / sf).max(0.0)
}

// ---- 클릭 통과와 hover 말풍선 ----

/// 커서 폴링 한 번이 말풍선에 일으키는 변화.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HoverChange {
    None,
    /// 그 펫의 말풍선을 띄운다.
    Show(SessionKey),
    Hide,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CursorOutcome {
    /// 오버레이 창이 클릭을 받을지(`set_accepts_mouse`). 몸이나 말풍선 위일 때만 true다.
    pub accepts_mouse: bool,
    pub hover: HoverChange,
}

/// 떠 있는 말풍선. `rect`(x, y, 폭, 높이 pt)는 표시 계층이 자리를 정한 뒤 [`Pointer::set_bubble_rect`]로 준다.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub key: SessionKey,
    pub rect: Option<(f64, f64, f64, f64)>,
}

/// 누르기 하나가 낸 결과(2026-12-16 끌어 옮기기). 클릭은 뗄 때 정해진다.
#[derive(Clone, Debug, PartialEq)]
pub enum PressChange {
    None,
    /// 누른 자리 `from`에서 [`DRAG_THRESHOLD_PT`]를 넘어 `to`로 움직였다: 그 펫을 잡는다.
    DragStart {
        key: SessionKey,
        from: (f64, f64),
        to: (f64, f64),
    },
    /// 잡은 펫을 `to`(띠 밖 값일 수 있다)로 끈다.
    DragMove {
        key: SessionKey,
        to: (f64, f64),
    },
    /// 잡은 펫을 `at`(뗀 자리)에서 놓았다: 거기서 떨어진다. 창 가져오기·완료 확인은 하지 않는다.
    Drop {
        key: SessionKey,
        at: (f64, f64),
    },
    /// 끌지 않고 뗐다: 지금까지의 펫 클릭(누른 펫, 빈 곳이면 None).
    Click(Option<SessionKey>),
}

impl PressChange {
    /// 클릭한 펫(완료 확인 대상). 끌기·떨어뜨리기는 None이다.
    pub fn clicked(&self) -> Option<&SessionKey> {
        match self {
            PressChange::Click(k) => k.as_ref(),
            _ => None,
        }
    }
}

/// 눌러 있는 마우스.
#[derive(Clone, Debug)]
struct Press {
    /// 누른 펫(말풍선 위면 그 말풍선의 펫).
    key: Option<SessionKey>,
    at: (f64, f64),
    /// 펫 몸을 눌렀다(말풍선·빈 곳은 끌지 않는다).
    draggable: bool,
    dragging: bool,
}

/// 커서 판정: 클릭 통과(몸 알파와 말풍선만 받는다)와 hover 말풍선, 클릭과 끌기 가르기.
#[derive(Debug, Default)]
pub struct Pointer {
    /// 커서가 머무는 펫 몸과 머물기 시작한 시각.
    hover: Option<(SessionKey, u64)>,
    bubble: Option<Bubble>,
    /// 클릭 결과로 띄운 말풍선을 이 시각까지 커서와 관계없이 둔다.
    pinned_until: Option<u64>,
    accepts: bool,
    press: Option<Press>,
}

impl Pointer {
    pub fn new() -> Pointer {
        Pointer::default()
    }

    /// 커서 위치(띠 밖이면 None)로 클릭 통과와 말풍선을 정한다. `placed`는 지금 그려진 펫들(위에 그린 것이 뒤).
    /// 말풍선은 같은 펫 몸 위에 [`HOVER_DELAY_MS`] 머무르면 뜨고, 커서가 그 펫 몸과 말풍선을 모두 떠나면 닫힌다.
    pub fn on_cursor(
        &mut self,
        placed: &[Placed],
        cursor: Option<(f64, f64)>,
        scale_factor: f64,
        now_ms: u64,
    ) -> CursorOutcome {
        if self.press.is_some() {
            // 누르고 있는 동안은 커서가 몸·띠 밖이어도 마우스를 받는다(통과로 바꾸면 끌기·떼기가 아래 창으로
            // 갈 수 있다). 말풍선도 바꾸지 않는다(끌기가 시작되면 이미 닫혔다).
            self.accepts = true;
            self.hover = None;
            return CursorOutcome {
                accepts_mouse: true,
                hover: HoverChange::None,
            };
        }
        let (body, on_bubble) = match cursor {
            Some((x, y)) => (hit_test(placed, x, y, scale_factor), self.over_bubble(x, y)),
            None => (None, false),
        };
        self.accepts = body.is_some() || on_bubble;
        match &body {
            Some(k) if self.hover.as_ref().is_some_and(|(h, _)| h == k) => {}
            Some(k) => self.hover = Some((k.clone(), now_ms)),
            None => self.hover = None,
        }
        if self.pinned_until.is_some_and(|t| now_ms >= t) {
            self.pinned_until = None;
        }
        let hover = match &self.bubble {
            Some(_) if on_bubble || self.pinned_until.is_some() => HoverChange::None,
            Some(b) if body.as_ref() == Some(&b.key) => HoverChange::None,
            Some(_) => {
                self.bubble = None;
                HoverChange::Hide
            }
            None => match &self.hover {
                Some((k, since)) if now_ms >= since + HOVER_DELAY_MS => {
                    self.bubble = Some(Bubble {
                        key: k.clone(),
                        rect: None,
                    });
                    HoverChange::Show(k.clone())
                }
                _ => HoverChange::None,
            },
        };
        CursorOutcome {
            accepts_mouse: self.accepts,
            hover,
        }
    }

    /// 누른 펫. 말풍선 위 클릭은 그 말풍선의 펫이다.
    pub fn on_click(
        &self,
        placed: &[Placed],
        x: f64,
        y: f64,
        scale_factor: f64,
    ) -> Option<SessionKey> {
        if self.over_bubble(x, y) {
            return self.bubble.as_ref().map(|b| b.key.clone());
        }
        hit_test(placed, x, y, scale_factor)
    }

    /// 마우스를 눌렀다. 누른 펫을 적어 두고, 클릭인지 끌기인지는 [`Pointer::on_drag`]·[`Pointer::on_release`]가
    /// 정한다.
    pub fn on_press(&mut self, placed: &[Placed], x: f64, y: f64, scale_factor: f64) {
        let key = self.on_click(placed, x, y, scale_factor);
        let draggable = key.is_some() && !self.over_bubble(x, y);
        self.press = Some(Press {
            key,
            at: (x, y),
            draggable,
            dragging: false,
        });
    }

    /// 누른 채 `(x, y)`로 움직였다. 펫 몸을 누르고 [`DRAG_THRESHOLD_PT`]를 넘으면 끌기가 시작되고(말풍선을
    /// 닫는다), 그 뒤로는 문턱 안으로 돌아와도 끌기다.
    pub fn on_drag(&mut self, x: f64, y: f64) -> PressChange {
        let Some(press) = &mut self.press else {
            return PressChange::None;
        };
        let Some(key) = press.key.clone().filter(|_| press.draggable) else {
            return PressChange::None;
        };
        if press.dragging {
            return PressChange::DragMove { key, to: (x, y) };
        }
        let (dx, dy) = (x - press.at.0, y - press.at.1);
        if dx.hypot(dy) <= DRAG_THRESHOLD_PT {
            return PressChange::None;
        }
        press.dragging = true;
        let from = press.at;
        self.close_bubble();
        self.hover = None;
        PressChange::DragStart {
            key,
            from,
            to: (x, y),
        }
    }

    /// 뗐다. 끌던 중이면 [`PressChange::Drop`], 아니면 누른 펫의 [`PressChange::Click`]이다.
    pub fn on_release(&mut self, x: f64, y: f64) -> PressChange {
        let Some(press) = self.press.take() else {
            return PressChange::None;
        };
        match (press.dragging, press.key) {
            (true, Some(key)) => PressChange::Drop { key, at: (x, y) },
            (_, key) => PressChange::Click(key),
        }
    }

    /// 떼기 이벤트를 놓쳤을 때(버튼이 이미 올라가 있다) 누르기를 버린다. 클릭으로 치지 않는다. 끌던 펫이
    /// 있으면 그 펫을 돌려준다(놓아서 떨어뜨린다).
    pub fn cancel_press(&mut self) -> Option<SessionKey> {
        self.press.take().filter(|p| p.dragging).and_then(|p| p.key)
    }

    /// 마우스를 누르고 있는지.
    pub fn pressed(&self) -> bool {
        self.press.is_some()
    }

    /// 끌고 있는 펫.
    pub fn dragging(&self) -> Option<&SessionKey> {
        self.press
            .as_ref()
            .filter(|p| p.dragging)
            .and_then(|p| p.key.as_ref())
    }

    /// 마지막 판정에서 클릭을 받기로 했는지.
    pub fn accepts(&self) -> bool {
        self.accepts
    }

    pub fn bubble(&self) -> Option<&Bubble> {
        self.bubble.as_ref()
    }

    /// 표시 계층이 정한 말풍선 자리. 말풍선이 없으면 무시한다.
    pub fn set_bubble_rect(&mut self, rect: Option<(f64, f64, f64, f64)>) {
        if let Some(b) = &mut self.bubble {
            b.rect = rect;
        }
    }

    /// 말풍선을 닫는다(펫이 사라졌거나 숨겼을 때).
    pub fn close_bubble(&mut self) {
        self.bubble = None;
        self.pinned_until = None;
    }

    /// 그 펫 말풍선을 커서와 관계없이 [`NOTHING_KNOWN_BUBBLE_MS`] 띄운다(펫을 눌렀는데 가져올 창을 모를 때).
    /// 그 뒤로는 hover 규칙대로 닫힌다.
    pub fn pin_bubble(&mut self, key: &SessionKey, now_ms: u64) -> HoverChange {
        self.bubble = Some(Bubble {
            key: key.clone(),
            rect: None,
        });
        self.pinned_until = Some(now_ms + NOTHING_KNOWN_BUBBLE_MS);
        HoverChange::Show(key.clone())
    }

    /// 다음에 말풍선을 바꿀 시각: 몸 위에서 기다리는 중이면 띄울 시각, 고정한 말풍선이면 풀 시각.
    pub fn hover_deadline(&self) -> Option<u64> {
        match (&self.bubble, &self.hover) {
            (None, Some((_, since))) => Some(since + HOVER_DELAY_MS),
            (Some(_), _) => self.pinned_until,
            _ => None,
        }
    }

    fn over_bubble(&self, x: f64, y: f64) -> bool {
        self.bubble
            .as_ref()
            .and_then(|b| b.rect)
            .is_some_and(|(bx, by, w, h)| x >= bx && x < bx + w && y >= by && y < by + h)
    }
}

/// 펫 클릭 하나(Task 7a): 누른 펫(말풍선 위 클릭은 그 말풍선의 펫)과 그 창 가져오기 요청. 클릭은 말풍선을
/// 열지도 닫지도 않는다(말풍선은 hover와 `NothingKnown` 결과만 띄운다). `OverlayView::on_click`이 쓴다.
pub fn on_pet_click(
    pointer: &mut Pointer,
    placed: &[Placed],
    x: f64,
    y: f64,
    scale_factor: f64,
    views: &HashMap<SessionKey, SessionView>,
) -> (Option<SessionKey>, Option<(SessionKey, FocusTarget)>) {
    let key = pointer.on_click(placed, x, y, scale_factor);
    let request = focus_request(key.as_ref(), views);
    (key, request)
}

/// 오버레이 마우스 이벤트 하나(2026-12-16 끌어 옮기기): 누르기·끌기·떼기로 클릭과 끌기를 가른다. 창 가져오기
/// 요청은 끌지 않고 뗀 클릭에서만 나온다(끌기는 터미널을 앞으로 가져오지 않는다). `OverlayView::on_mouse`가 쓴다.
pub fn on_pet_mouse(
    pointer: &mut Pointer,
    placed: &[Placed],
    event: OverlayEvent,
    scale_factor: f64,
    views: &HashMap<SessionKey, SessionView>,
) -> (PressChange, Option<(SessionKey, FocusTarget)>) {
    let change = match event {
        OverlayEvent::Press { x_pt, y_pt } => {
            pointer.on_press(placed, x_pt, y_pt, scale_factor);
            PressChange::None
        }
        OverlayEvent::Drag { x_pt, y_pt } => pointer.on_drag(x_pt, y_pt),
        OverlayEvent::Release { x_pt, y_pt } => pointer.on_release(x_pt, y_pt),
    };
    let request = match &change {
        PressChange::Click(key) => focus_request(key.as_ref(), views),
        _ => None,
    };
    (change, request)
}

/// 창 가져오기 결과 하나(Task 7a). 가져올 창을 몰랐고(`NothingKnown`) 그 펫이 아직 그려져 있으면(`drawn`) 그 펫
/// 말풍선을 [`NOTHING_KNOWN_BUBBLE_MS`] 고정해 띄운다. 앞 앱은 클릭 전 그대로다. `OverlayView::tick`이 쓴다.
pub fn on_focus_done(
    pointer: &mut Pointer,
    key: &SessionKey,
    out: &FocusOutcome,
    drawn: bool,
    now_ms: u64,
) -> HoverChange {
    if *out == FocusOutcome::NothingKnown && drawn {
        pointer.pin_bubble(key, now_ms)
    } else {
        HoverChange::None
    }
}

/// 펫 클릭이 내는 창 가져오기 요청(Task 7a). 클릭은 말풍선을 열지 않는다. 충돌 상태 펫도 같다.
/// 빈 곳 클릭이나 snapshot에 없는 펫이면 None.
pub fn focus_request(
    clicked: Option<&SessionKey>,
    views: &HashMap<SessionKey, SessionView>,
) -> Option<(SessionKey, FocusTarget)> {
    let key = clicked?;
    let view = views.get(key)?;
    Some((key.clone(), FocusTarget::from_view(view)))
}

/// 펫 클릭이 확인할 완료(스펙 6.3 "완료 확인" ①): 누른 펫에 확인 안 된 완료가 있으면 그 세션 키.
/// 더 높은 상태(승인 대기 등)에 가려 있어도 확인한다. 앱이 엔진 `acknowledge`로 보낸다.
pub fn click_ack(
    clicked: Option<&SessionKey>,
    views: &HashMap<SessionKey, SessionView>,
) -> Option<SessionKey> {
    let key = clicked?;
    views
        .get(key)?
        .info
        .done_since_ms
        .is_some()
        .then(|| key.clone())
}

// ---- 레이어 ----

/// 작은 이미지(이름표, 말풍선).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ImageId {
    Tag(SessionKey),
    Bubble,
}

/// 레이어 하나(화면에 그려지는 사각형 하나).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LayerId {
    Pet(SessionKey),
    /// (지휘자, mini 번호).
    Mini(SessionKey, u8),
    /// (펫, `Sprite::overlays` 번호).
    Effect(SessionKey, u8),
    Image(ImageId),
}

/// 올린 시트(IOSurface 하나). 펫 시트는 펫마다 상태 시트와 잠깐 시트 둘(바뀌면 바꿔 올린다), 이펙트는 이름별로 하나다.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SheetId {
    /// 펫의 상태 시트([`SheetSlot::Base`]).
    Pet(SessionKey),
    /// 펫의 잠깐 시트([`SheetSlot::Extra`]: enter, walk, idle-hop 등).
    PetExtra(SessionKey),
    Mini(SessionKey),
    Effect(String),
    Image(ImageId),
}

/// 레이어 앞뒤 순서. 펫 시트에는 상태 그림(생각 구름, 땀방울 등)이 머리 위로 그려져 이름표 자리와 겹치므로
/// 펫·mini·이펙트를 모두 이름표보다 앞에 둔다(2026-12-17 사용자 결정). 말풍선은 맨 앞이다.
pub const Z_TAG: f64 = 0.0;
pub const Z_PET: f64 = 1.0;
pub const Z_MINI: f64 = 2.0;
pub const Z_EFFECT: f64 = 3.0;
pub const Z_BUBBLE: f64 = 4.0;
const _: () = assert!(Z_TAG < Z_PET && Z_PET < Z_MINI && Z_MINI < Z_EFFECT && Z_EFFECT < Z_BUBBLE);

/// 레이어 하나를 놓는 법: 시트 안 사각형(`src`, 시트 픽셀)을 띠의 사각형(물리 픽셀에 맞춘 pt)에 그린다.
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    pub layer: LayerId,
    pub sheet: SheetId,
    pub src: Rect,
    /// 왼쪽 위(pt, `snap_to_pixel`로 맞춘 값).
    pub origin_pt: (f64, f64),
    pub size_pt: (f64, f64),
    /// 좌우 뒤집기(사각형 가운데 축).
    pub flip: bool,
    /// 위에 그릴수록 크다([`Z_TAG`] < [`Z_PET`] < [`Z_MINI`] < [`Z_EFFECT`] < [`Z_BUBBLE`]).
    pub z: f64,
    /// 레이어가 스스로 돌리는 반복([`QuadLoop`]). 있으면 `src`는 지금 프레임이다.
    pub looped: Option<QuadLoop>,
}

/// 레이어가 스스로(Core Animation) 하는 시트 재생: `frames`를 `fps`로 `since_ms`부터 보인다. `repeat`이면 되풀이하고,
/// 아니면 마지막 프레임에 머문다. 무대의 `frame_at`과 같은 프레임을 같은 시각에 보인다. 앱은 그동안 프레임마다 깨지
/// 않는다(계획 4 Task 12 CPU, `Sprite::loop_since`).
#[derive(Clone, Debug, PartialEq)]
pub struct QuadLoop {
    /// 재생을 시작한 시각(`now_ms`와 같은 ms).
    pub since_ms: u64,
    /// 이 사각형을 정한 시각. 레이어 시계와 맞출 때 쓴다.
    pub now_ms: u64,
    pub fps: u32,
    pub frames: Vec<Rect>,
    pub repeat: bool,
}

/// (시트 안 사각형, 왼쪽 위 pt, 크기 pt).
pub type SheetRect = (Rect, (f64, f64), (f64, f64));

/// 시트의 `frame`번 프레임을 pivot 자리 `(x, y)`에 놓는 사각형: (시트 안 사각형, 왼쪽 위 pt, 크기 pt).
/// 클릭 판정(`hit_test`)과 같은 `frame_origin`으로 물리 픽셀에 맞춘다. 프레임 번호가 넘치면 마지막 프레임이다.
pub fn sheet_rect(
    meta: &SheetMeta,
    frame: usize,
    x: f64,
    y: f64,
    flip: bool,
    scale: u32,
    scale_factor: f64,
) -> Option<SheetRect> {
    let last = meta.frames.len().checked_sub(1)?;
    let src = meta.frames[frame.min(last)];
    let origin = frame_origin(meta, x, y, flip, scale, scale_factor);
    let s = scale as f64;
    Some((src, origin, (src.w as f64 * s, src.h as f64 * s)))
}

/// 말풍선 자리.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubblePlace {
    /// 왼쪽 위(pt, 맞춘 값).
    pub origin_pt: (f64, f64),
    /// 표시 배율(이미지 1픽셀 = `scale`pt).
    pub scale: u32,
    /// 이미지 안의 꼬리 꼭짓점 x(이미지 픽셀).
    pub tail_px: i32,
}

/// 펫(가운데 x `pet_x`, 머리 y `head_y`) 위에 `img_w`×`img_h`(이미지 픽셀) 말풍선을 놓는다. 꼬리 끝이 머리 위
/// [`BUBBLE_GAP_PT`]에 오고, 띠 밖으로 나가지 않게 x를 옮긴다(`place_bubble`). 배율은 글자 배율이다. 띠 높이
/// ([`band_height_pt`])가 [`BUBBLE_MAX_LINES`]줄을 넣으므로 줄지 않지만, 머리 위 공간이 모자라면 들어가는 가장
/// 큰 정수로 내리고 그래도 넘치면 위쪽을 띠 위 끝에 붙인다.
pub fn bubble_place(
    band_w: f64,
    pet_x: f64,
    head_y: f64,
    (img_w, img_h): (u32, u32),
    text_scale: u32,
    scale_factor: f64,
) -> BubblePlace {
    let room = head_y - BUBBLE_GAP_PT;
    let scale = (1..=text_scale.max(1))
        .rev()
        .find(|k| (img_h * k) as f64 <= room)
        .unwrap_or(1);
    let s = scale as f64;
    let band_px = (band_w / s).floor().max(0.0) as u32;
    let (x_px, tail) = place_bubble(band_px, (pet_x / s).round() as i32, img_w);
    let y = (room - img_h as f64 * s).max(0.0);
    BubblePlace {
        origin_pt: (
            snap_to_pixel(x_px as f64 * s, scale_factor),
            snap_to_pixel(y, scale_factor),
        ),
        scale,
        tail_px: tail - x_px,
    }
}

/// hover 말풍선의 글: 이름표에 없는 것만 넣는다(2026-12-16 사용자 결정). `상태 · 마지막 도구`(명령이 있으면
/// 붙인다)와 `<에이전트 id> · <브랜치>`(git이 아니면 에이전트 id만, detached HEAD는 `(detached)`). 이름표를 껐으면
/// (`name_tags` false) 이름(이름표 글자)을 첫 줄에 더한다. 줄 수는 최대 [`BUBBLE_MAX_LINES`]다.
pub fn bubble_lines(view: &SessionView, lang: Lang, name_tags: bool) -> Vec<String> {
    let mut status = state_label(view.info.state, lang);
    let tool = match (&view.info.last_tool, &view.info.last_command) {
        (Some(t), Some(c)) => Some(format!("{t}: {c}")),
        (Some(t), None) => Some(t.clone()),
        (None, Some(c)) => Some(c.clone()),
        (None, None) => None,
    };
    if let Some(t) = tool {
        status.push_str(" · ");
        status.push_str(&t);
    }
    let agent = view.info.key.agent.to_string();
    let place = match (&view.repo, &view.branch) {
        (Some(_), Some(b)) => format!("{agent} · {b}"),
        (Some(_), None) => format!("{agent} · (detached)"),
        (None, _) => agent,
    };
    let name = (!name_tags).then(|| view.tag.clone());
    name.into_iter()
        .chain([status, place])
        .map(|l| truncate(&l, BUBBLE_LINE_CHARS))
        .collect()
}

/// 상태 이름(말풍선용). 메뉴와 같은 문구([`state_msg`])에 지휘 수와 충돌 단계를 붙인다.
pub fn state_label(state: PetState, lang: Lang) -> String {
    let label = tr(state_msg(state), lang);
    match state {
        PetState::Conducting { n } => format!("{label} ({n})"),
        PetState::Conflict { level } => fill(
            tr(Msg::StateConflictLevel, lang),
            &[("level", &level.to_string())],
        ),
        _ => label.to_string(),
    }
}

/// 한 줄로 만들고(제어 문자는 공백) `max`자를 넘으면 `…`로 자른다.
fn truncate(s: &str, max: usize) -> String {
    let one_line: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if one_line.chars().count() <= max {
        return one_line;
    }
    let mut out: String = one_line.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

// ---- 깨우기 ----

/// 늦어도 되는 일(띠 확인, 띠 밖 커서 폴링, 메뉴 갱신)을 따로 깨우지 않고 기다려 주는 시간(ms). 펫을 그리는 동안은
/// 프레임마다(12fps면 84ms) 깨므로 이 일들은 그 프레임에 같이 한다(계획 4 Task 12 CPU).
pub const WAKE_SLACK_MS: u64 = 100;

/// 다음에 할 일의 기한. `exact`는 그 시각에 해야 하는 일(그리기, 띠 안 커서 폴링, hover), `lazy`는 [`WAKE_SLACK_MS`]만큼
/// 늦어도 되는 일이다. 깨면 기한이 지난 일을 모두 한다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wake {
    pub exact: Option<u64>,
    pub lazy: Option<u64>,
}

impl Wake {
    pub fn exact(t: u64) -> Wake {
        Wake {
            exact: Some(t),
            lazy: None,
        }
    }

    pub fn lazy(t: u64) -> Wake {
        Wake {
            exact: None,
            lazy: Some(t),
        }
    }

    /// 두 기한 묶음을 합친다(각각 이른 쪽).
    pub fn merge(self, other: Wake) -> Wake {
        let min = |a: Option<u64>, b: Option<u64>| match (a, b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        Wake {
            exact: min(self.exact, other.exact),
            lazy: min(self.lazy, other.lazy),
        }
    }

    /// 깨울 시각: 정확한 기한과 (늦어도 되는 기한 + 여유) 중 이른 쪽. 할 일이 없으면 None.
    pub fn at(self) -> Option<u64> {
        Wake {
            exact: self.exact,
            lazy: None,
        }
        .merge(Wake {
            exact: self.lazy.map(|t| t + WAKE_SLACK_MS),
            lazy: None,
        })
        .exact
    }
}

// ---- 펫 시트 자리 ----

/// 펫 하나의 시트 자리 둘. `Base`는 상태 애니메이션 시트(상태가 이어지는 동안 쓴다), `Extra`는 잠깐 쓰는 시트
/// (enter, walk, idle-hop, done 등)다. idle-hop이 끝나 idle로 돌아올 때 idle 시트를 다시 합성하지 않으려고 나눈다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetSlot {
    Base,
    Extra,
}

/// [`pet_sheet_plan`]의 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheetPlan {
    /// 보일 자리.
    pub show: SheetSlot,
    /// 그 자리에 `want` 시트를 (다시) 올린다.
    pub upload: bool,
    /// 잠깐 시트를 놓는다(상태 시트로 돌아왔다). 메모리는 자리를 나누기 전과 같다.
    pub release_extra: bool,
}

/// 지금 보일 (시트 애니메이션, 색) `want`를 어느 자리에서 보일지. `base_anim`은 그 펫 상태의 시트 애니메이션이고
/// `base`·`extra`는 두 자리에 올라 있는 (애니메이션, 색)이다.
pub fn pet_sheet_plan(
    want: (PetAnim, u8),
    base_anim: PetAnim,
    base: Option<(PetAnim, u8)>,
    extra: Option<(PetAnim, u8)>,
) -> SheetPlan {
    if want.0 == base_anim {
        SheetPlan {
            show: SheetSlot::Base,
            upload: base != Some(want),
            release_extra: extra.is_some(),
        }
    } else {
        SheetPlan {
            show: SheetSlot::Extra,
            upload: extra != Some(want),
            release_extra: false,
        }
    }
}

#[cfg(target_os = "macos")]
pub use view::OverlayView;

#[cfg(target_os = "macos")]
mod view {
    use std::collections::{HashMap, HashSet};
    use std::path::Path;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSEvent, NSScreen};
    use pet_core::event::SessionKey;
    use pet_core::session::PetState;
    use pet_core::view::{SessionView, Snapshot};
    use pet_render::stage::{frame_at, state_anim};
    use pet_render::{
        AnimSet, BodyMask, Effects, GALMURI11_PX, PaletteMap, PetAnim, PetPack, Placed, Rect, Rgba,
        SheetMeta, Sprite, Stage, TextRenderer, compose_into, decode_into, load_effects, load_pack,
        render_bubble, render_tag, set_bubble_tail, snap_to_pixel, tag_size,
    };
    use winit::event_loop::EventLoopProxy;

    use super::{
        BAND_CHECK_MS, BandMetrics, HoverChange, ImageId, LayerId, POLL_FAR_MS, POLL_NEAR_MS,
        Pointer, PressChange, Quad, QuadLoop, ScreenInfo, SheetId, SheetSlot, Wake, Z_BUBBLE,
        Z_EFFECT, Z_MINI, Z_PET, Z_TAG, band_height_pt, band_metrics, bottom_band, bubble_lines,
        bubble_place, on_focus_done, on_pet_mouse, pet_sheet_plan, sheet_rect,
    };
    use crate::brand::APP_NAME;
    use crate::focus::{FocusOutcome, FocusWorker};
    use crate::l10n::Lang;
    use crate::platform::macos::focus::activate::{self, ActivationInbox};
    use crate::platform::macos::focus::run_chain;
    use crate::platform::macos::layers::LayerPresenter;
    use crate::platform::macos::overlay::OverlayWindow;
    use crate::platform::{BandGeometry, OverlayEvent};

    /// 한 자리에 올린 시트.
    struct Loaded {
        /// 올린 시트의 애니메이션(fallback이면 base). `sheet_anim(Sprite::anim)`과 비교한다.
        anim: PetAnim,
        color: u8,
        meta: SheetMeta,
        /// 올린 시트의 몸 마스크(클릭 판정). 시트 전체 1비트/픽셀이다.
        mask: BodyMask,
    }

    /// 펫 하나의 올린 시트(상태 시트와 잠깐 시트)와 이름표.
    struct PetSlot {
        base: Option<Loaded>,
        extra: Option<Loaded>,
        /// 보이는 자리.
        show: SheetSlot,
        mini_color: Option<u8>,
        /// 올린 이름표의 (글자, 색)과 크기(이미지 픽셀).
        tag: Option<(String, u8)>,
        tag_size: (u32, u32),
    }

    impl PetSlot {
        /// 보이는 시트와 그 자리. 보일 자리가 비었으면(올리다 실패) 다른 자리다.
        fn shown(&self) -> Option<(SheetSlot, &Loaded)> {
            let base = self.base.as_ref().map(|l| (SheetSlot::Base, l));
            let extra = self.extra.as_ref().map(|l| (SheetSlot::Extra, l));
            match self.show {
                SheetSlot::Base => base.or(extra),
                SheetSlot::Extra => extra.or(base),
            }
        }

        fn loaded_mut(&mut self, at: SheetSlot) -> &mut Option<Loaded> {
            match at {
                SheetSlot::Base => &mut self.base,
                SheetSlot::Extra => &mut self.extra,
            }
        }
    }

    fn pet_sheet_id(key: &SessionKey, at: SheetSlot) -> SheetId {
        match at {
            SheetSlot::Base => SheetId::Pet(key.clone()),
            SheetSlot::Extra => SheetId::PetExtra(key.clone()),
        }
    }

    struct BubbleImage {
        key: SessionKey,
        lines: Vec<String>,
        img: Rgba,
        tail: i32,
    }

    /// 화면이 없어 띠를 놓지 못한 동안의 자리. 띠 확인(`check_band`)이 화면을 찾으면 바꾼다.
    const UNPLACED: BandGeometry = BandGeometry {
        origin_pt: (0.0, 0.0),
        size_pt: (0.0, 0.0),
        scale_factor: 1.0,
    };

    /// 오버레이 창 + 레이어 + 무대. 메인 스레드에서만 쓴다.
    pub struct OverlayView {
        mtm: MainThreadMarker,
        lang: Lang,
        window: OverlayWindow,
        presenter: LayerPresenter,
        stage: Stage,
        pack: PetPack,
        effects: Effects,
        text: Rc<TextRenderer>,
        pointer: Pointer,
        band: BandGeometry,
        /// 띠 높이를 정하는 그림·글꼴 치수([`band_height_pt`]).
        metrics: BandMetrics,
        /// 펫 배율(메뉴 펫 크기). 처음은 펫 팩의 배율이다.
        pet_scale: u32,
        /// 이름표·말풍선 배율(메뉴 글자 크기).
        text_scale: u32,
        /// 이름표가 켜져 있는지(꺼져 있으면 말풍선에 이름 줄을 더한다).
        name_tags: bool,
        slots: HashMap<SessionKey, PetSlot>,
        /// 올리다 실패한 (시트, 색). 같은 것을 매 프레임 다시 시도하지 않는다.
        failed: HashMap<SessionKey, (PetAnim, u8)>,
        sprites: Vec<Sprite>,
        views: HashMap<SessionKey, SessionView>,
        bubble: Option<BubbleImage>,
        /// 펫 클릭 → 창 가져오기 작업 스레드(Task 7a).
        focus: FocusWorker,
        /// 작업 스레드가 맡긴 앱 활성화(메인 스레드에서 한다).
        activations: ActivationInbox,
        any_waiting: bool,
        accepts: bool,
        next_draw: Option<u64>,
        /// 마지막으로 그린 시각(`redraw`의 `now_ms`).
        drawn_ms: u64,
        next_poll: u64,
        /// 다음 커서 폴링이 30Hz(띠 안·기다리는 펫)인지. 아니면 늦어도 되는 일이다([`Wake::lazy`]).
        poll_near: bool,
        next_band: u64,
        /// 띠 위로 펫을 올릴 수 있는 높이(pt, [`super::lift_room_pt`]).
        lift_room: f64,
        /// 지금 창을 띠 위로 키운 높이(pt). 끄는 동안과 놓은 펫이 떨어지는 동안만 `lift_room`이고 평소 0이다.
        lift: f64,
    }

    impl OverlayView {
        /// 펫 팩 폴더 `pet`(`app::overlay_pet`)과 `assets`(저장소의 `assets/`나 번들의 리소스)의 이펙트, 글꼴을
        /// 읽고 창을 띄운다.
        /// 화면이 아직 없으면(로그인 직후 등) 띠를 놓지 않고 시작한다. 1초 띠 확인이 화면을 찾으면 놓는다.
        pub fn new<T>(
            mtm: MainThreadMarker,
            proxy: EventLoopProxy<T>,
            assets: &Path,
            pet: &Path,
            lang: Lang,
        ) -> Result<OverlayView, String>
        where
            T: From<OverlayEvent> + 'static,
        {
            let pack = load_pack(pet).map_err(|e| e.to_string())?;
            let effects = load_effects(&assets.join("effects")).map_err(|e| e.to_string())?;
            let font_path = assets.join("fonts").join("Galmuri11.bdf");
            let font =
                std::fs::read(&font_path).map_err(|e| format!("{}: {e}", font_path.display()))?;
            let text = Rc::new(TextRenderer::new(&font, GALMURI11_PX).map_err(|e| e.to_string())?);
            drop(font);

            let metrics = band_metrics(&pack, &effects, text.line_height());
            let (pet_scale, text_scale) = (pack.scale, pack.scale);
            let window = OverlayWindow::new(mtm, proxy);
            let height = band_height_pt(&metrics, pet_scale, text_scale);
            let band = window.place_bottom_band(height).unwrap_or_else(|| {
                eprintln!("{APP_NAME}: no screen yet; the overlay waits for one");
                UNPLACED
            });
            let mut stage = Stage::new(
                band.size_pt.0 as u32,
                band.size_pt.1 as u32,
                pet_scale,
                AnimSet::new(&pack, &effects),
            );
            let lift_room = window.lift_room(&band);
            stage.set_lift_room(lift_room);
            let measure = text.clone();
            stage.set_tag_measure(move |s| tag_size(&measure, s));
            // 멈춘 펫의 반복 시트는 레이어(Core Animation)가 돌린다: 그동안 앱은 프레임마다 깨지 않는다.
            stage.set_loops_offloaded(true);
            let presenter = LayerPresenter::new(window.root_layer());
            let (activator, activations) = activate::channel();
            let focus = FocusWorker::spawn(move |t| run_chain(t, &activator));
            Ok(OverlayView {
                mtm,
                lang,
                window,
                presenter,
                stage,
                pack,
                effects,
                text,
                pointer: Pointer::new(),
                band,
                metrics,
                pet_scale,
                text_scale,
                name_tags: true,
                slots: HashMap::new(),
                failed: HashMap::new(),
                sprites: Vec::new(),
                views: HashMap::new(),
                bubble: None,
                focus,
                activations,
                any_waiting: false,
                accepts: false,
                next_draw: None,
                drawn_ms: 0,
                next_poll: 0,
                poll_near: false,
                next_band: 0,
                lift_room,
                lift: 0.0,
            })
        }

        pub fn window(&self) -> &OverlayWindow {
            &self.window
        }

        pub fn band(&self) -> BandGeometry {
            self.band
        }

        /// 엔진 snapshot을 반영하고 다음 `tick`에서 바로 다시 그리게 한다.
        pub fn update(&mut self, snap: &Snapshot, now_ms: u64) {
            self.views = snap
                .sessions
                .iter()
                .map(|s| (s.info.key.clone(), s.clone()))
                .collect();
            self.any_waiting = snap
                .sessions
                .iter()
                .any(|s| s.info.visible && s.info.state == PetState::Waiting);
            if self.idle() {
                // 펫이 없는 동안은 띠를 확인하지 않았다.
                self.next_band = now_ms;
            }
            self.stage.update(snap, now_ms);
            self.next_draw = Some(now_ms);
            self.refresh_bubble();
        }

        /// 펫 숨기기·방해 금지.
        pub fn set_hidden(&mut self, hidden: bool) {
            self.stage.set_hidden(hidden);
            self.next_draw = Some(0);
        }

        /// 이름표 켜기/끄기. 말풍선이 떠 있으면 이름 줄을 더하거나 빼서 다시 만든다.
        pub fn set_name_tags(&mut self, on: bool) {
            self.name_tags = on;
            self.stage.set_name_tags(on);
            self.next_draw = Some(0);
            self.refresh_bubble();
        }

        /// 펫 배율과 글자 배율(메뉴 펫 크기·글자 크기, 1·2·3). 띠 높이를 다시 정해 창을 옮기고 바로 다시 그린다.
        /// 이름표·말풍선 이미지는 1배율이라 다시 만들지 않는다(표시 크기만 바뀐다).
        pub fn set_sizes(&mut self, pet_scale: u32, text_scale: u32, now_ms: u64) {
            let (pet_scale, text_scale) = (pet_scale.max(1), text_scale.max(1));
            if (pet_scale, text_scale) == (self.pet_scale, self.text_scale) {
                return;
            }
            self.pet_scale = pet_scale;
            self.text_scale = text_scale;
            self.stage.set_scales(pet_scale, text_scale);
            // 화면이 없으면 다음 띠 확인이 새 높이로 놓는다.
            self.place_band();
            self.next_draw = Some(now_ms);
            self.next_band = now_ms + BAND_CHECK_MS;
            if !self.sprites.is_empty() {
                // 띠와 펫 크기가 바뀌었으니 클릭 통과·hover를 새 자리로 바로 다시 판정한다.
                self.redraw(now_ms);
                self.poll_cursor(now_ms);
            }
        }

        /// 지금 펫·글자 크기의 띠 높이(pt).
        fn band_height(&self) -> f64 {
            band_height_pt(&self.metrics, self.pet_scale, self.text_scale)
        }

        /// 할 때가 된 일(띠 확인, 그리기, 커서 폴링)을 하고 다음 기한을 돌려준다. 띠 확인과 띠 밖 커서 폴링은
        /// 늦어도 되는 일이라 프레임에 같이 한다([`Wake`]). 펫이 없거나 숨김이면 None이다: 프레임 타이머와 커서
        /// 폴링이 멈추고 다음 `update`가 다시 깨운다.
        pub fn tick(&mut self, now_ms: u64) -> Option<Wake> {
            self.activations.serve(self.mtm);
            while let Some((key, out)) = self.focus.try_done() {
                eprintln!(
                    "{APP_NAME}: focus {}:{} -> {}",
                    key.agent.as_str(),
                    key.id,
                    match out {
                        FocusOutcome::Focused(name) => name,
                        FocusOutcome::NothingKnown => "nothing known",
                    }
                );
                // 앞 앱은 클릭 전 그대로다. 오류 창 대신 그 펫 말풍선을 잠시 띄운다.
                let drawn = self.slots.contains_key(&key);
                if let HoverChange::Show(k) =
                    on_focus_done(&mut self.pointer, &key, &out, drawn, now_ms)
                {
                    self.show_bubble(&k);
                }
            }
            if !self.idle() && now_ms >= self.next_band {
                self.check_band(now_ms);
                self.next_band = now_ms + BAND_CHECK_MS;
            }
            let draw = self.next_draw.is_some_and(|t| now_ms >= t);
            if draw {
                self.redraw(now_ms);
            }
            // 펫이 움직이면 커서가 가만히 있어도 아래 픽셀이 바뀐다: 그릴 때마다 커서도 본다.
            if draw || now_ms >= self.next_poll {
                self.poll_cursor(now_ms);
            }
            if self.idle() {
                return None;
            }
            let poll = if self.poll_near {
                Wake::exact(self.next_poll)
            } else {
                Wake::lazy(self.next_poll)
            };
            let exact = [self.next_draw, self.pointer.hover_deadline()]
                .into_iter()
                .flatten()
                .fold(Wake::default(), |w, t| w.merge(Wake::exact(t)));
            Some(exact.merge(poll).merge(Wake::lazy(self.next_band)))
        }

        /// 오버레이 마우스 이벤트(누르기·끌기·떼기, [`on_pet_mouse`]). 끌지 않고 뗀 클릭이면 누른 펫(말풍선 위
        /// 클릭은 그 말풍선의 펫)의 창 가져오기를 작업 스레드에 맡기고 기다리지 않는다(Task 7a). 결과가
        /// `NothingKnown`이면 다음 `tick`에서 그 펫 말풍선을 3초 띄운다. 끌기는 말풍선을 닫고 펫을 커서로 옮기며,
        /// 놓으면 그 자리에서 떨어뜨린다. 창 가져오기는 하지 않는다. 패널은 key가 되지 않고 앱을 활성화하지
        /// 않는다: 앞으로 오는 것은 클릭한 펫 에이전트의 앱뿐이다. 완료 확인은 [`PressChange::clicked`]로 앱이 한다.
        pub fn on_mouse(&mut self, event: OverlayEvent, now_ms: u64) -> PressChange {
            self.advance_loops(now_ms);
            let (change, request) = {
                let placed = placed(&self.sprites, &self.slots, &self.pack, self.pet_scale);
                on_pet_mouse(
                    &mut self.pointer,
                    &placed,
                    event,
                    self.band.scale_factor,
                    &self.views,
                )
            };
            if let Some((k, target)) = request {
                self.focus.request(k, target);
            }
            self.apply_drag(&change, now_ms);
            change
        }

        /// 끌기 결과([`PressChange`]의 잡기·끌기·놓기)를 무대와 창에 반영한다. 잡으면 창을 화면 위쪽까지 키우고
        /// (내려앉으면 `redraw`가 줄인다), 클릭은 아무것도 하지 않는다. `on_mouse`가 쓰고, 화면 확인용 예제
        /// (`overlay_demo --drag`)는 마우스 없이 이것을 바로 불러 같은 경로를 본다(그때는 창이 클릭을 받지 않는다).
        pub fn apply_drag(&mut self, change: &PressChange, now_ms: u64) {
            match change {
                PressChange::DragStart { key, from, to } => {
                    self.hide_bubble();
                    if self.stage.grab(key, *from, now_ms) {
                        self.stage.drag_to(key, *to);
                        // 화면 어디로든 끌 수 있게 창을 위로 키운다. 내려앉으면 `redraw`가 다시 줄인다.
                        self.set_lift(self.lift_room);
                    }
                    self.next_draw = Some(now_ms);
                }
                PressChange::DragMove { key, to } => {
                    self.stage.drag_to(key, *to);
                    self.next_draw = Some(now_ms);
                }
                PressChange::Drop { key, at } => {
                    self.stage.drag_to(key, *at);
                    self.stage.release(key, now_ms);
                    self.next_draw = Some(now_ms);
                }
                PressChange::None | PressChange::Click(_) => {}
            }
        }

        /// 그 펫의 지금 pivot 자리(띠 기준 pt). 그려져 있지 않으면 None. 화면 확인용(`overlay_demo --drag`).
        pub fn pet_at(&self, key: &SessionKey) -> Option<(f64, f64)> {
            self.sprites
                .iter()
                .find(|s| &s.key == key)
                .map(|s| (s.x, s.y))
        }

        /// 그 펫 말풍선을 커서와 관계없이 잠시(펫 클릭의 `NothingKnown`과 같은 시간) 띄운다. 화면 확인용
        /// (`overlay_demo --bubble`)이다. 그 펫이 그려져 있지 않으면 아무것도 하지 않는다.
        pub fn pin_bubble(&mut self, key: &SessionKey, now_ms: u64) {
            if !self.slots.contains_key(key) {
                return;
            }
            if let HoverChange::Show(k) = self.pointer.pin_bubble(key, now_ms) {
                self.show_bubble(&k);
            }
        }

        /// 누른 펫에 확인 안 된 완료가 있으면 그 세션 키([`click_ack`]). 앱이 엔진 `acknowledge`로 보낸다.
        pub fn click_ack(&self, clicked: Option<&SessionKey>) -> Option<SessionKey> {
            super::click_ack(clicked, &self.views)
        }

        /// 커서 위치(띠 기준 pt, 띠 밖이면 None)로 클릭 통과와 hover 말풍선을 정한다.
        pub fn on_cursor(&mut self, cursor: Option<(f64, f64)>, now_ms: u64) {
            self.advance_loops(now_ms);
            let out = {
                let placed = placed(&self.sprites, &self.slots, &self.pack, self.pet_scale);
                self.pointer
                    .on_cursor(&placed, cursor, self.band.scale_factor, now_ms)
            };
            self.set_accepts(out.accepts_mouse);
            match out.hover {
                HoverChange::Show(k) => self.show_bubble(&k),
                HoverChange::Hide => self.hide_bubble(),
                HoverChange::None => {}
            }
        }

        // ---- 내부 ----

        /// 레이어가 돌리는 반복 시트의 프레임을 지금 시각으로 맞춘다(클릭 판정이 보이는 프레임의 몸 모양을 쓰게).
        fn advance_loops(&mut self, now_ms: u64) {
            for sp in &mut self.sprites {
                if let Some(since) = sp.loop_since
                    && let Some((_, shown)) = self.slots.get(&sp.key).and_then(PetSlot::shown)
                    && shown.anim == sheet_anim(&self.pack, sp.anim)
                {
                    sp.frame = frame_at(&shown.meta, now_ms.saturating_sub(since));
                }
            }
        }

        /// 그린 펫도 그릴 예정도 없다.
        fn idle(&self) -> bool {
            self.sprites.is_empty() && self.next_draw.is_none()
        }

        fn set_accepts(&mut self, on: bool) {
            if on != self.accepts {
                self.accepts = on;
                self.window.set_accepts_mouse(on);
            }
        }

        /// 커서 위치(띠 왼쪽 위 원점 pt). 띠 밖도 준다(기다리는 펫은 커서 x 쪽으로 걷는다). 창을 키운 동안에도
        /// 띠 기준이다. 권한이 필요 없다.
        fn cursor_rel(&self) -> (f64, f64) {
            self.window.cursor_rel()
        }

        /// 창을 띠 위로 `lift`만큼 키우거나(0이면 띠로) 줄이고, 레이어를 새 창 좌표에 바로 다시 놓는다.
        fn set_lift(&mut self, lift: f64) {
            if lift == self.lift {
                return;
            }
            self.lift = lift;
            self.window.set_lift(&self.band, lift);
            self.present();
        }

        /// 지금 펫·글자 크기로 띠를 다시 놓는다(화면이 없으면 그대로). 끄는 중이면 키운 창을 새 띠 위로 다시 키운다.
        fn place_band(&mut self) -> bool {
            let Some(placed) = self.window.place_bottom_band(self.band_height()) else {
                return false;
            };
            self.band = placed;
            self.stage
                .resize(self.band.size_pt.0 as u32, self.band.size_pt.1 as u32);
            self.lift_room = self.window.lift_room(&self.band);
            self.stage.set_lift_room(self.lift_room);
            if self.lift > 0.0 {
                self.lift = 0.0;
                self.set_lift(self.lift_room);
            }
            true
        }

        fn poll_cursor(&mut self, now_ms: u64) {
            // 떼기를 놓쳤으면(다른 창이 마우스를 가져갔다 등) 누르기를 버린다: 창이 계속 마우스를 받지 않게.
            if self.pointer.pressed()
                && NSEvent::pressedMouseButtons() & 1 == 0
                && let Some(key) = self.pointer.cancel_press()
            {
                self.stage.release(&key, now_ms);
                self.next_draw = Some(now_ms);
            }
            let (x, y) = self.cursor_rel();
            let (w, h) = self.band.size_pt;
            // 창을 키운 동안은 띠 위(음수 y)도 창 안이다.
            let inside = (x >= 0.0 && x < w && y >= -self.lift && y < h).then_some((x, y));
            if self.sprites.is_empty() {
                self.set_accepts(false);
                self.hide_bubble();
            } else {
                self.on_cursor(inside, now_ms);
            }
            let near = inside.is_some() || self.any_waiting;
            self.poll_near = near;
            self.next_poll = now_ms + if near { POLL_NEAR_MS } else { POLL_FAR_MS };
        }

        fn check_band(&mut self, now_ms: u64) {
            let screens: Vec<ScreenInfo> = NSScreen::screens(self.mtm)
                .iter()
                .map(|s| {
                    let f = s.frame();
                    ScreenInfo {
                        frame_pt: (f.origin.x, f.origin.y, f.size.width, f.size.height),
                        scale_factor: s.backingScaleFactor(),
                    }
                })
                .collect();
            let height = self.band_height();
            let Some(band) = bottom_band(&screens, height) else {
                return;
            };
            // 그사이 화면이 없어졌으면 다음 확인에서 다시 본다.
            if band != self.band && self.place_band() {
                self.next_draw = Some(now_ms);
            }
        }

        fn redraw(&mut self, now_ms: u64) {
            self.drawn_ms = now_ms;
            let (cx, _) = self.cursor_rel();
            self.stage.set_cursor_x(Some(cx.round() as i32));
            self.stage.step(now_ms);
            self.sprites = self.stage.sprites();
            self.sync();
            // 놓은 펫이 내려앉으면 키운 창을 띠로 되돌린다(`set_lift`가 다시 놓으므로 한 번만 그린다).
            if self.lift > 0.0 && !self.stage.aloft() && self.pointer.dragging().is_none() {
                self.set_lift(0.0);
            } else {
                self.present();
            }
            self.next_draw = self.stage.next_wake_ms();
        }

        /// 스프라이트에 맞춰 시트와 이름표를 올리고, 사라진 펫의 것은 놓는다.
        fn sync(&mut self) {
            let live: HashSet<SessionKey> = self.sprites.iter().map(|s| s.key.clone()).collect();
            let gone: Vec<SessionKey> = self
                .slots
                .keys()
                .filter(|k| !live.contains(*k))
                .cloned()
                .collect();
            for k in gone {
                self.slots.remove(&k);
                self.presenter.release(&SheetId::Pet(k.clone()));
                self.presenter.release(&SheetId::PetExtra(k.clone()));
                self.presenter.release(&SheetId::Mini(k.clone()));
                self.presenter.release(&SheetId::Image(ImageId::Tag(k)));
            }
            self.failed.retain(|k, _| live.contains(k));
            if self.bubble.as_ref().is_some_and(|b| !live.contains(&b.key)) {
                self.hide_bubble();
            }

            let sprites = std::mem::take(&mut self.sprites);
            for sp in &sprites {
                self.sync_pet(sp);
                self.sync_mini(sp);
                self.sync_effects(sp);
                self.sync_tag(sp);
            }
            self.sprites = sprites;
        }

        /// 그 펫 시트를 맞춘다. 상태 시트는 잠깐 시트(idle-hop, walk 등)가 도는 동안에도 두어 상태 애니메이션으로
        /// 돌아올 때 다시 합성하지 않는다([`pet_sheet_plan`]). 돌아오면 잠깐 시트는 놓는다.
        fn sync_pet(&mut self, sp: &Sprite) {
            let anim = sheet_anim(&self.pack, sp.anim);
            let want = (anim, sp.color);
            let state = self
                .views
                .get(&sp.key)
                .map_or(PetState::Idle, |v| v.info.state);
            let base_anim = sheet_anim(&self.pack, state_anim(state));
            let (base, extra) = self.slots.get(&sp.key).map_or((None, None), |s| {
                let have = |l: &Option<Loaded>| l.as_ref().map(|l| (l.anim, l.color));
                (have(&s.base), have(&s.extra))
            });
            let plan = pet_sheet_plan(want, base_anim, base, extra);
            if plan.upload {
                if self.failed.get(&sp.key) == Some(&want) {
                    return;
                }
                let sheet = &self.pack.sheets[&anim];
                let map = PaletteMap::for_color(&self.pack, sp.color);
                let glow = sheet.glow_png.get(sp.color as usize).cloned().flatten();
                let fill = |dst: &mut [u8], stride: usize| {
                    compose_into(&sheet.color_png, glow.as_deref(), &map, dst, stride)
                };
                let result = match plan.show {
                    SheetSlot::Base => self.presenter.upload_pet(&sp.key, sheet.meta.size, fill),
                    SheetSlot::Extra => {
                        self.presenter
                            .upload_pet_extra(&sp.key, sheet.meta.size, fill)
                    }
                };
                match result {
                    Ok(mask) => {
                        self.failed.remove(&sp.key);
                        let loaded = Loaded {
                            anim,
                            color: sp.color,
                            meta: sheet.meta.clone(),
                            mask,
                        };
                        let slot = self.slots.entry(sp.key.clone()).or_insert(PetSlot {
                            base: None,
                            extra: None,
                            show: plan.show,
                            mini_color: None,
                            tag: None,
                            tag_size: (0, 0),
                        });
                        *slot.loaded_mut(plan.show) = Some(loaded);
                    }
                    Err(e) => {
                        eprintln!("{APP_NAME}: sheet {} for {:?}: {e}", anim.name(), sp.key);
                        self.failed.insert(sp.key.clone(), want);
                        // 잠그지 못했으면 이전 시트가 그대로 남는다(보이는 자리도 그대로). 시트가 없어진 자리는
                        // 비우고, 두 자리가 다 비면 슬롯도 지운다.
                        if let Some(slot) = self.slots.get_mut(&sp.key) {
                            for at in [SheetSlot::Base, SheetSlot::Extra] {
                                if !self.presenter.has_sheet(&pet_sheet_id(&sp.key, at)) {
                                    *slot.loaded_mut(at) = None;
                                }
                            }
                            if slot.shown().is_none() {
                                self.slots.remove(&sp.key);
                            }
                        }
                        return;
                    }
                }
            }
            let Some(slot) = self.slots.get_mut(&sp.key) else {
                return;
            };
            slot.show = plan.show;
            if plan.release_extra && slot.extra.take().is_some() {
                self.presenter.release(&SheetId::PetExtra(sp.key.clone()));
            }
        }

        fn sync_mini(&mut self, sp: &Sprite) {
            let Some(slot) = self.slots.get_mut(&sp.key) else {
                return;
            };
            if sp.minis == 0 {
                if slot.mini_color.take().is_some() {
                    self.presenter.release(&SheetId::Mini(sp.key.clone()));
                }
                return;
            }
            if slot.mini_color == Some(sp.color) {
                return;
            }
            let (sheet, _) = self.pack.resolve(PetAnim::Mini);
            let map = PaletteMap::for_color(&self.pack, sp.color);
            let glow = sheet.glow_png.get(sp.color as usize).cloned().flatten();
            let result = self
                .presenter
                .upload_mini(&sp.key, sheet.meta.size, |dst, stride| {
                    compose_into(&sheet.color_png, glow.as_deref(), &map, dst, stride)
                });
            // 실패해도 색을 적어 두어 매 프레임 다시 시도하지 않는다(시트가 없으면 그리지 않는다).
            slot.mini_color = Some(sp.color);
            if let Err(e) = result {
                eprintln!("{APP_NAME}: mini sheet for {:?}: {e}", sp.key);
                self.presenter.release(&SheetId::Mini(sp.key.clone()));
            }
        }

        fn sync_effects(&mut self, sp: &Sprite) {
            for (name, ..) in &sp.overlays {
                if self.presenter.has_sheet(&SheetId::Effect(name.clone())) {
                    continue;
                }
                let Some((meta, png, _)) = self.effects.map.get(name) else {
                    continue;
                };
                let result = self
                    .presenter
                    .upload_effect(name, meta.size, |dst, stride| decode_into(png, dst, stride));
                if let Err(e) = result {
                    eprintln!("{APP_NAME}: effect {name}: {e}");
                }
            }
        }

        fn sync_tag(&mut self, sp: &Sprite) {
            let Some(slot) = self.slots.get_mut(&sp.key) else {
                return;
            };
            let Some((text, ..)) = &sp.tag else {
                return;
            };
            let want = (text.clone(), sp.color);
            if slot.tag.as_ref() == Some(&want) {
                return;
            }
            // 점은 그 에이전트 색의 본체 색(메뉴바 점과 같다).
            let dot = self.pack.body_color(sp.color).unwrap_or(0xffffff);
            let img = render_tag(&self.text, text, dot);
            match self.presenter.set_image(ImageId::Tag(sp.key.clone()), &img) {
                Ok(()) => {
                    slot.tag = Some(want);
                    slot.tag_size = (img.w, img.h);
                }
                Err(e) => eprintln!("{APP_NAME}: name tag for {:?}: {e}", sp.key),
            }
        }

        /// 모든 레이어를 지금 스프라이트 자리에 놓는다(한 CATransaction, 물리 픽셀에 맞춤).
        fn present(&mut self) {
            let s = self.pet_scale;
            let ts = self.text_scale;
            let sf = self.band.scale_factor;
            let mut quads = Vec::new();
            let mut bubble_at = None;
            for sp in &self.sprites {
                let Some(slot) = self.slots.get(&sp.key) else {
                    continue;
                };
                let Some((at, shown)) = slot.shown() else {
                    continue;
                };
                let frame = pet_frame(&self.pack, sp, shown);
                // 멈춘 펫의 시트 재생은 레이어가 한다(올린 시트가 그 애니메이션일 때만).
                let looped = sp
                    .loop_since
                    .filter(|_| shown.anim == sheet_anim(&self.pack, sp.anim))
                    .map(|since_ms| QuadLoop {
                        since_ms,
                        now_ms: self.drawn_ms,
                        fps: shown.meta.fps,
                        frames: shown.meta.frames.clone(),
                        repeat: shown.meta.looped,
                    });
                if let Some((src, origin, size)) =
                    sheet_rect(&shown.meta, frame, sp.x, sp.y, sp.flip, s, sf)
                {
                    quads.push(Quad {
                        layer: LayerId::Pet(sp.key.clone()),
                        sheet: pet_sheet_id(&sp.key, at),
                        src,
                        origin_pt: origin,
                        size_pt: size,
                        flip: sp.flip,
                        z: Z_PET,
                        looped,
                    });
                }
                if slot.mini_color.is_some() {
                    let mini = &self.pack.resolve(PetAnim::Mini).0.meta;
                    for (i, mx) in sp.mini_xs.iter().enumerate() {
                        if let Some((src, origin, size)) =
                            sheet_rect(mini, sp.mini_frame, *mx, sp.y, sp.flip, s, sf)
                        {
                            quads.push(Quad {
                                layer: LayerId::Mini(sp.key.clone(), i as u8),
                                sheet: SheetId::Mini(sp.key.clone()),
                                src,
                                origin_pt: origin,
                                size_pt: size,
                                flip: sp.flip,
                                z: Z_MINI,
                                looped: None,
                            });
                        }
                    }
                }
                for (i, (name, frame, ex, ey)) in sp.overlays.iter().enumerate() {
                    let Some((meta, ..)) = self.effects.map.get(name) else {
                        continue;
                    };
                    if let Some((src, origin, size)) =
                        sheet_rect(meta, *frame, *ex, *ey, false, s, sf)
                    {
                        quads.push(Quad {
                            layer: LayerId::Effect(sp.key.clone(), i as u8),
                            sheet: SheetId::Effect(name.clone()),
                            src,
                            origin_pt: origin,
                            size_pt: size,
                            flip: false,
                            // 머리 이펙트(반짝임, 느낌표 등)는 이름표 자리와 겹친다(2026-12-16 화면 확인).
                            z: Z_EFFECT,
                            looped: None,
                        });
                    }
                }
                if let (Some((text, cx, bottom)), Some((tagged, _))) = (&sp.tag, &slot.tag)
                    && text == tagged
                {
                    let (tw, th) = slot.tag_size;
                    let (w, h) = ((tw * ts) as f64, (th * ts) as f64);
                    quads.push(Quad {
                        layer: LayerId::Image(ImageId::Tag(sp.key.clone())),
                        sheet: SheetId::Image(ImageId::Tag(sp.key.clone())),
                        src: Rect {
                            x: 0,
                            y: 0,
                            w: tw,
                            h: th,
                        },
                        origin_pt: (
                            snap_to_pixel(cx - w / 2.0, sf),
                            snap_to_pixel(bottom - h, sf),
                        ),
                        size_pt: (w, h),
                        flip: false,
                        z: Z_TAG,
                        looped: None,
                    });
                }
                if self.bubble.as_ref().is_some_and(|b| b.key == sp.key) {
                    let head = shown
                        .meta
                        .anchors
                        .get("head")
                        .map_or(-(shown.meta.frame_h as i32) / 2, |h| h.1);
                    bubble_at = Some((sp.x, sp.y + head as f64 * s as f64));
                }
            }

            let mut bubble_rect = None;
            if let (Some(b), Some((px, head_y))) = (&mut self.bubble, bubble_at) {
                let place =
                    bubble_place(self.band.size_pt.0, px, head_y, (b.img.w, b.img.h), ts, sf);
                if place.tail_px != b.tail {
                    set_bubble_tail(&mut b.img, place.tail_px);
                    b.tail = place.tail_px;
                    if let Err(e) = self.presenter.set_image(ImageId::Bubble, &b.img) {
                        eprintln!("{APP_NAME}: bubble: {e}");
                    }
                }
                let bs = place.scale as f64;
                let size = (b.img.w as f64 * bs, b.img.h as f64 * bs);
                quads.push(Quad {
                    layer: LayerId::Image(ImageId::Bubble),
                    sheet: SheetId::Image(ImageId::Bubble),
                    src: Rect {
                        x: 0,
                        y: 0,
                        w: b.img.w,
                        h: b.img.h,
                    },
                    origin_pt: place.origin_pt,
                    size_pt: size,
                    flip: false,
                    z: Z_BUBBLE,
                    looped: None,
                });
                bubble_rect = Some((place.origin_pt.0, place.origin_pt.1, size.0, size.1));
            }
            self.pointer.set_bubble_rect(bubble_rect);
            // 띠 좌표 → 창 좌표: 창을 위로 키운 만큼 내린다(`lift`는 물리 픽셀에 맞춘 값이다).
            if self.lift > 0.0 {
                for q in &mut quads {
                    q.origin_pt.1 += self.lift;
                }
            }
            self.presenter.present(&quads);
        }

        fn show_bubble(&mut self, key: &SessionKey) {
            let Some(view) = self.views.get(key) else {
                self.pointer.close_bubble();
                return;
            };
            let lines = bubble_lines(view, self.lang, self.name_tags);
            let (img, tail) = render_bubble(&self.text, &lines);
            if let Err(e) = self.presenter.set_image(ImageId::Bubble, &img) {
                eprintln!("{APP_NAME}: bubble: {e}");
                self.pointer.close_bubble();
                return;
            }
            self.bubble = Some(BubbleImage {
                key: key.clone(),
                lines,
                img,
                tail,
            });
            self.present();
        }

        /// 떠 있는 말풍선의 글이 바뀌었으면 다시 만든다.
        fn refresh_bubble(&mut self) {
            if let Some(b) = &self.bubble
                && let Some(v) = self.views.get(&b.key)
                && bubble_lines(v, self.lang, self.name_tags) != b.lines
            {
                let key = b.key.clone();
                self.show_bubble(&key);
            }
        }

        fn hide_bubble(&mut self) {
            self.pointer.close_bubble();
            if self.bubble.take().is_some() {
                self.presenter.release(&SheetId::Image(ImageId::Bubble));
                self.present();
            }
        }
    }

    /// 그 애니메이션을 그리는 시트의 애니메이션(시트가 없으면 fallback의 base, held 같은 선택 상태는 idle).
    fn sheet_anim(pack: &PetPack, anim: PetAnim) -> PetAnim {
        pack.sheet_anim(anim)
    }

    /// 올린 시트 기준 프레임. 새 시트를 올리지 못해 이전 시트가 남아 있으면 그 시트의 첫 프레임이다.
    fn pet_frame(pack: &PetPack, sp: &Sprite, shown: &Loaded) -> usize {
        if shown.anim == sheet_anim(pack, sp.anim) {
            sp.frame
        } else {
            0
        }
    }

    /// 지금 그려진 펫들(클릭 판정용). 레이어와 같은 시트·프레임·자리다.
    fn placed<'a>(
        sprites: &'a [Sprite],
        slots: &'a HashMap<SessionKey, PetSlot>,
        pack: &PetPack,
        scale: u32,
    ) -> Vec<Placed<'a>> {
        sprites
            .iter()
            .filter_map(|sp| {
                let (_, shown) = slots.get(&sp.key)?.shown()?;
                Some(Placed {
                    key: sp.key.clone(),
                    mask: &shown.mask,
                    meta: &shown.meta,
                    frame: pet_frame(pack, sp, shown),
                    x_pt: sp.x,
                    y_pt: sp.y,
                    flip: sp.flip,
                    scale,
                })
            })
            .collect()
    }
}
