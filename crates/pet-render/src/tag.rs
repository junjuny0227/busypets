//! 이름표(알약) 이미지.
//!
//! 띠 전체 캔버스가 아니라 작은 premultiplied [`Rgba`] 이미지로 만들고, 글자가 바뀔 때만 다시 만든다
//! (macOS에서는 이미지마다 CALayer 하나, Task 7). 1배율 픽셀 크기로 만들고 표시할 때 글자 배율(1·2·3)로 키운다.
//! 모양은 픽셀 단위로 안에/밖에만 정하므로(안티앨리어싱 없음) 키워도 가장자리가 흐려지지 않는다.

use crate::sheet::Rgba;
use crate::text::{TextRenderer, put, rgb_bytes};

/// 이름표 좌우 여백(px). 알약 끝의 둥근 부분이 글자나 점에 닿지 않을 만큼이다.
pub const TAG_PAD_X: u32 = 5;
/// 이름표 위아래 여백(px).
pub const TAG_PAD_Y: u32 = 1;
/// 에이전트 색 점의 지름(px).
pub const TAG_DOT: u32 = 4;
/// 점과 글자 사이(px).
pub const TAG_GAP: u32 = 3;
/// 알약 배경: 어두운 색, 반투명(straight 알파. 이미지에는 premultiply해서 넣는다).
const TAG_BG: u32 = 0x14141e;
const TAG_BG_ALPHA: u8 = 200;
const TAG_TEXT: u32 = 0xffffff;

/// 이름표 이미지 크기(1배율 px). [`render_tag`]가 만드는 이미지와 같고, 무대 배치(`Stage::set_tag_measure`)도
/// 이것으로 잰다.
pub fn tag_size(text: &TextRenderer, label: &str) -> (u32, u32) {
    let (tw, th) = text.measure(label);
    (
        TAG_PAD_X + TAG_DOT + TAG_GAP + tw + TAG_PAD_X,
        tag_height(th),
    )
}

/// 줄 높이 `line_h`(px)인 글꼴의 이름표 높이(px). 띠 높이 계산이 이미지 없이 쓴다.
pub fn tag_height(line_h: u32) -> u32 {
    line_h + 2 * TAG_PAD_Y
}

/// 이름표: 어두운 반투명 알약 배경, 왼쪽에 에이전트 색(`dot_color`, `0xRRGGBB`) 점, 그 오른쪽에 흰 글자.
pub fn render_tag(text: &TextRenderer, label: &str, dot_color: u32) -> Rgba {
    let (w, h) = tag_size(text, label);
    let mut img = blank(w, h);

    let bg = premultiply(TAG_BG, TAG_BG_ALPHA);
    let r = h as f32 / 2.0;
    for y in 0..h {
        for x in 0..w {
            if inside_rounded(x, y, w, h, r) {
                put(&mut img, x as i32, y as i32, bg);
            }
        }
    }

    // 점: 네 모서리를 뺀 지름 TAG_DOT의 픽셀 원.
    let dot = rgb_bytes(dot_color);
    let (dx, dy) = (TAG_PAD_X, (h - TAG_DOT) / 2);
    for y in 0..TAG_DOT {
        for x in 0..TAG_DOT {
            if inside_rounded(x, y, TAG_DOT, TAG_DOT, TAG_DOT as f32 / 2.0) {
                put(
                    &mut img,
                    (dx + x) as i32,
                    (dy + y) as i32,
                    [dot[0], dot[1], dot[2], 255],
                );
            }
        }
    }

    let tx = TAG_PAD_X + TAG_DOT + TAG_GAP;
    text.draw(&mut img, label, tx as i32, TAG_PAD_Y as i32, TAG_TEXT);
    img
}

fn blank(w: u32, h: u32) -> Rgba {
    Rgba {
        w,
        h,
        px: vec![0; (w * h * 4) as usize],
    }
}

fn premultiply(color: u32, a: u8) -> [u8; 4] {
    let c = rgb_bytes(color);
    let m = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8;
    [m(c[0]), m(c[1]), m(c[2]), a]
}

/// 픽셀 (x, y)의 가운데가 `w`×`h` 사각형을 반지름 `r`로 둥글린 모양 안에 있는지.
fn inside_rounded(x: u32, y: u32, w: u32, h: u32, r: f32) -> bool {
    if x >= w || y >= h {
        return false;
    }
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let r = r.min(w as f32 / 2.0).min(h as f32 / 2.0);
    let qx = cx.clamp(r, w as f32 - r);
    let qy = cy.clamp(r, h as f32 - r);
    let (dx, dy) = (cx - qx, cy - qy);
    dx * dx + dy * dy <= r * r
}
