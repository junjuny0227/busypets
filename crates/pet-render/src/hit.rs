//! 몸 알파 마스크와 클릭 판정.
//!
//! 좌표계: 띠 왼쪽 위가 원점이고 y는 아래로 커지는 pt 좌표다. 펫 위치 `(x_pt, y_pt)`는 pivot(발)이 놓이는 자리다.
//! 프레임의 1배율 픽셀 하나는 `scale`pt 정사각형이다. 레이어 배치(Task 7)와 클릭 판정은 같은 `snap_to_pixel`과
//! 같은 프레임 원점 규칙(`frame_origin`)을 쓴다.

use pet_core::event::SessionKey;

use crate::sheet::SheetMeta;

/// color 층 알파가 0이 아닌 픽셀(몸). 시트 전체 크기(`w`×`h`)이고 glow를 넣지 않는다. 클릭 판정 전용이다.
/// 비트 배치: 픽셀 i = y·w + x가 `bits[i / 64]`의 `i % 64`번째 비트다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BodyMask {
    pub w: u32,
    pub h: u32,
    pub bits: Vec<u64>,
}

impl BodyMask {
    /// 빈(모두 몸이 아닌) 마스크.
    pub fn new(w: u32, h: u32) -> BodyMask {
        BodyMask {
            w,
            h,
            bits: vec![0; (w as usize * h as usize).div_ceil(64)],
        }
    }

    pub(crate) fn set(&mut self, x: u32, y: u32) {
        let i = y as usize * self.w as usize + x as usize;
        self.bits[i / 64] |= 1 << (i % 64);
    }

    /// (x, y)가 몸 픽셀인가. 시트 밖은 false다.
    pub fn get(&self, x: u32, y: u32) -> bool {
        if x >= self.w || y >= self.h {
            return false;
        }
        let i = y as usize * self.w as usize + x as usize;
        self.bits
            .get(i / 64)
            .is_some_and(|b| b >> (i % 64) & 1 == 1)
    }
}

/// pt 좌표를 물리 픽셀 경계로 맞춘다(가장 가까운 경계). 소수점 pt 위치는 CoreAnimation이 보간해 픽셀 아트가 흐려진다.
/// `scale_factor`가 0 이하이거나 유한하지 않으면 그대로 돌려준다.
pub fn snap_to_pixel(pt: f64, scale_factor: f64) -> f64 {
    if scale_factor > 0.0 && scale_factor.is_finite() {
        (pt * scale_factor).round() / scale_factor
    } else {
        pt
    }
}

/// 그려진 펫 하나. 위치는 맞추기 전 pt이고 `hit_test`가 맞춘다.
#[derive(Clone, Debug)]
pub struct Placed<'a> {
    pub key: SessionKey,
    pub mask: &'a BodyMask,
    pub meta: &'a SheetMeta,
    pub frame: usize,
    /// pivot이 놓이는 자리(pt, 맞추기 전).
    pub x_pt: f64,
    pub y_pt: f64,
    /// 좌우 뒤집기. pivot을 축으로 뒤집는다.
    pub flip: bool,
    pub scale: u32,
}

/// 프레임 왼쪽 위의 pt 좌표. pivot 자리를 `snap_to_pixel`로 맞춘 뒤 pivot만큼 뺀다.
/// 뒤집으면 pivot 열 경계 `pivot.x`가 `frame_w - pivot.x`로 옮겨지므로 그만큼 뺀다.
pub fn frame_origin(
    meta: &SheetMeta,
    x_pt: f64,
    y_pt: f64,
    flip: bool,
    scale: u32,
    scale_factor: f64,
) -> (f64, f64) {
    let s = scale as f64;
    let px = if flip {
        meta.frame_w as i64 - meta.pivot.0 as i64
    } else {
        meta.pivot.0 as i64
    };
    (
        snap_to_pixel(x_pt, scale_factor) - px as f64 * s,
        snap_to_pixel(y_pt, scale_factor) - meta.pivot.1 as f64 * s,
    )
}

/// 커서 `(x_pt, y_pt)` 아래에 몸 픽셀이 있는 펫. 맞춘 위치, pivot, 배율, 좌우 뒤집기를 반영한다.
/// 뒤 항목(위에 그려진 것)이 먼저다. glow만 있는 픽셀은 맞지 않는다.
pub fn hit_test(placed: &[Placed], x_pt: f64, y_pt: f64, scale_factor: f64) -> Option<SessionKey> {
    placed.iter().rev().find_map(|p| {
        let rect = p.meta.frames.get(p.frame)?;
        if p.scale == 0 {
            return None;
        }
        let s = p.scale as f64;
        let (ox, oy) = frame_origin(p.meta, p.x_pt, p.y_pt, p.flip, p.scale, scale_factor);
        let (cx, cy) = (((x_pt - ox) / s).floor(), ((y_pt - oy) / s).floor());
        if cx < 0.0 || cy < 0.0 || cx >= rect.w as f64 || cy >= rect.h as f64 {
            return None;
        }
        let (cx, cy) = (cx as u32, cy as u32);
        let col = if p.flip { rect.w - 1 - cx } else { cx };
        p.mask.get(rect.x + col, rect.y + cy).then(|| p.key.clone())
    })
}
