//! 이름표(알약)와 펫 호버 정보 말풍선 이미지.
//!
//! 둘 다 띠 전체 캔버스가 아니라 작은 premultiplied [`Rgba`] 이미지로 만들고, 글자가 바뀔 때만 다시 만든다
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

/// 말풍선 안쪽 여백(테두리 안, px).
pub const BUBBLE_PAD: u32 = 4;
/// 말풍선 줄 사이(px).
pub const BUBBLE_LINE_GAP: u32 = 1;
/// 꼬리 높이(px). 꼬리는 상자 아래 이 만큼의 줄을 쓰고 맨 아래 줄은 꼭짓점 한 픽셀이다.
pub const BUBBLE_TAIL_H: u32 = 4;
/// 상자 모서리 반지름(px).
const BUBBLE_RADIUS: u32 = 3;
/// 꼬리 x가 상자 가장자리에서 떨어져야 하는 거리(px). 꼬리 밑변이 둥근 모서리에 걸리지 않게 한다.
pub const BUBBLE_TAIL_MARGIN: i32 = BUBBLE_RADIUS as i32 + BUBBLE_TAIL_H as i32;
const BUBBLE_FILL: u32 = 0xffffff;
const BUBBLE_INK: u32 = 0x222034;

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

/// 줄 높이 `line_h`(px)인 글꼴로 `lines`줄을 넣은 말풍선 이미지 높이(꼬리 포함, px). [`render_bubble`]과 같다.
pub fn bubble_height(line_h: u32, lines: u32) -> u32 {
    let n = lines.max(1);
    n * line_h + (n - 1) * BUBBLE_LINE_GAP + 2 * (1 + BUBBLE_PAD) + BUBBLE_TAIL_H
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

/// 펫 호버 정보 말풍선(레포, 브랜치, 상태, 마지막 도구 등 `lines` 한 줄씩). 흰 상자, 어두운 1px 테두리와 글자,
/// 아래 가운데에 꼬리. 돌려주는 값은 (이미지, 이미지 안의 꼬리 꼭짓점 x)다. 띠 안의 자리와 꼬리 위치는
/// [`place_bubble`]로 정하고, 꼬리를 옮겨야 하면 [`set_bubble_tail`]로 다시 그린다.
pub fn render_bubble(text: &TextRenderer, lines: &[String]) -> (Rgba, i32) {
    let lh = text.line_height();
    let n = lines.len().max(1) as u32;
    let widest = lines.iter().map(|l| text.measure(l).0).max().unwrap_or(0);
    let inset = 1 + BUBBLE_PAD;
    // 꼬리가 둥근 모서리에 걸리지 않을 최소 폭.
    let box_w = (widest + 2 * inset).max(2 * BUBBLE_TAIL_MARGIN as u32 + 1);
    let box_h = bubble_height(lh, n) - BUBBLE_TAIL_H;
    let mut img = blank(box_w, box_h + BUBBLE_TAIL_H);

    let fill = opaque(BUBBLE_FILL);
    let ink = opaque(BUBBLE_INK);
    let r = BUBBLE_RADIUS as f32;
    for y in 0..box_h {
        for x in 0..box_w {
            if !inside_rounded(x, y, box_w, box_h, r) {
                continue;
            }
            let edge = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(ox, oy)| {
                let (nx, ny) = (x as i32 + ox, y as i32 + oy);
                nx < 0 || ny < 0 || !inside_rounded(nx as u32, ny as u32, box_w, box_h, r)
            });
            put(&mut img, x as i32, y as i32, if edge { ink } else { fill });
        }
    }
    for (i, line) in lines.iter().enumerate() {
        let y = inset + i as u32 * (lh + BUBBLE_LINE_GAP);
        text.draw(&mut img, line, inset as i32, y as i32, BUBBLE_INK);
    }

    let tail = (box_w / 2) as i32;
    set_bubble_tail(&mut img, tail);
    (img, tail)
}

/// `render_bubble`의 이미지에서 꼬리를 지우고 꼭짓점 x가 `tail_x`(이미지 좌표)인 꼬리를 다시 그린다.
/// `tail_x`는 상자 가장자리에서 [`BUBBLE_TAIL_MARGIN`] 안으로 맞춘다.
pub fn set_bubble_tail(img: &mut Rgba, tail_x: i32) {
    if img.h <= BUBBLE_TAIL_H || img.w == 0 {
        return;
    }
    let box_h = img.h - BUBBLE_TAIL_H;
    let bottom = box_h as i32 - 1;
    let lo = BUBBLE_TAIL_MARGIN;
    let hi = (img.w as i32 - 1 - BUBBLE_TAIL_MARGIN).max(lo);
    let tx = tail_x.clamp(lo, hi);
    let fill = opaque(BUBBLE_FILL);
    let ink = opaque(BUBBLE_INK);

    // 지우기: 꼬리 줄은 투명, 상자 밑변은 (둥근 모서리를 빼고) 테두리로 되돌린다.
    for y in box_h..img.h {
        for x in 0..img.w {
            put(img, x as i32, y as i32, [0; 4]);
        }
    }
    for x in BUBBLE_RADIUS as i32..img.w as i32 - BUBBLE_RADIUS as i32 {
        put(img, x, bottom, ink);
    }

    // 꼬리: 상자 밑변에서 아래로 좁아지는 삼각형. 밑변 자리는 열어 상자 안과 잇는다.
    let half = BUBBLE_TAIL_H as i32 - 1;
    for x in tx - half + 1..=tx + half - 1 {
        put(img, x, bottom, fill);
    }
    for k in 0..BUBBLE_TAIL_H as i32 {
        let hw = half - k;
        let y = box_h as i32 + k;
        for x in tx - hw..=tx + hw {
            let edge = x == tx - hw || x == tx + hw || k == half;
            put(img, x, y, if edge { ink } else { fill });
        }
    }
}

/// 띠 폭 `band_w` 안에서 펫 x `pet_x`(펫 가운데) 위에 폭 `bubble_w`의 말풍선을 놓는다. 돌려주는 값은
/// (말풍선 왼쪽 x, 꼬리 꼭짓점 x)이고 둘 다 띠 좌표다. 말풍선은 띠 밖으로 나가지 않게 옮기고(띠보다 넓으면 왼쪽에
/// 붙인다), 꼬리는 펫을 가리키되 상자 가장자리에서 [`BUBBLE_TAIL_MARGIN`] 안에 둔다. 단위는 모두 같아야 한다
/// (말풍선 이미지의 1배율 픽셀이면 `band_w`, `pet_x`도 1배율 픽셀).
pub fn place_bubble(band_w: u32, pet_x: i32, bubble_w: u32) -> (i32, i32) {
    let max_x = band_w as i64 - bubble_w as i64;
    let x = if max_x <= 0 {
        0
    } else {
        (pet_x as i64 - bubble_w as i64 / 2).clamp(0, max_x) as i32
    };
    let lo = x + BUBBLE_TAIL_MARGIN;
    let hi = (x + bubble_w as i32 - 1 - BUBBLE_TAIL_MARGIN).max(lo);
    (x, pet_x.clamp(lo, hi))
}

fn blank(w: u32, h: u32) -> Rgba {
    Rgba {
        w,
        h,
        px: vec![0; (w * h * 4) as usize],
    }
}

fn opaque(color: u32) -> [u8; 4] {
    let c = rgb_bytes(color);
    [c[0], c[1], c[2], 255]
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
