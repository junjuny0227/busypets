//! 픽셀 글꼴(Galmuri11) 글자 이미지.
//!
//! 글자는 1배율 픽셀로 그리고 표시할 때 배율 2로 키운다. 픽셀 글꼴이므로 안티앨리어싱 없이 알파를 0 또는 255로 자른다.
//! Galmuri11은 글자 높이가 11px이고 em이 12px(1200 단위, 픽셀 하나가 100 단위)이라 **12px**로 래스터해야
//! 글꼴의 픽셀 격자와 맞는다. 11px로 래스터하면 획이 0.92px 격자에 떨어져 모양이 뭉개진다.

use std::path::Path;

use fontdue::{Font, FontSettings};

use crate::sheet::{RenderError, Rgba};

/// Galmuri11을 픽셀 격자 그대로 그리는 크기(px).
pub const GALMURI11_PX: f32 = 12.0;

/// coverage가 이 값 이상이면 글자 픽셀(알파 255), 아니면 투명이다.
const INK_THRESHOLD: u8 = 128;

/// 글꼴 하나와 크기 하나로 한 줄 글자를 재고 그린다.
pub struct TextRenderer {
    font: Font,
    px: f32,
    /// 줄 맨 위에서 기준선까지(px).
    ascent: i32,
    /// 줄 높이(기준선 위 + 아래, px).
    height: u32,
}

impl TextRenderer {
    /// `font_bytes`는 TTF/OTF 내용, `px`는 래스터 크기(Galmuri11은 [`GALMURI11_PX`]).
    pub fn new(font_bytes: &[u8], px: f32) -> Result<TextRenderer, RenderError> {
        let font = Font::from_bytes(font_bytes, FontSettings::default())
            .map_err(|e| RenderError::format(Path::new("<font>"), e))?;
        let lm = font.horizontal_line_metrics(px).ok_or_else(|| {
            RenderError::invalid(Path::new("<font>"), "가로 줄 정보(hhea)가 없다")
        })?;
        let ascent = lm.ascent.ceil() as i32;
        let descent = lm.descent.floor() as i32; // 음수
        Ok(TextRenderer {
            font,
            px,
            ascent,
            height: (ascent - descent).max(1) as u32,
        })
    }

    /// 한 줄 높이(px).
    pub fn line_height(&self) -> u32 {
        self.height
    }

    /// 한 줄로 그렸을 때의 (폭, 높이). 폭은 글자 advance의 합이다(줄바꿈은 하지 않는다).
    pub fn measure(&self, s: &str) -> (u32, u32) {
        let w: i32 = s.chars().map(|c| self.advance(c)).sum();
        (w.max(0) as u32, self.height)
    }

    /// `s`를 `color`(`0xRRGGBB`)로 그린 premultiplied RGBA 이미지. 크기는 `measure(s)`와 같다.
    pub fn render(&self, s: &str, color: u32) -> Rgba {
        let (w, h) = self.measure(s);
        let mut img = Rgba {
            w,
            h,
            px: vec![0; (w * h * 4) as usize],
        };
        self.draw(&mut img, s, 0, 0, color);
        img
    }

    /// `dst`의 (x, y)(줄 맨 위 왼쪽)에 `s`를 불투명하게 그린다. 이미지 밖은 자른다.
    pub(crate) fn draw(&self, dst: &mut Rgba, s: &str, x: i32, y: i32, color: u32) {
        let rgb = rgb_bytes(color);
        let baseline = y + self.ascent;
        let mut pen = x;
        for c in s.chars() {
            let (m, cov) = self.font.rasterize(c, self.px);
            let top = baseline - (m.ymin + m.height as i32);
            for gy in 0..m.height {
                for gx in 0..m.width {
                    if cov[gy * m.width + gx] >= INK_THRESHOLD {
                        put(
                            dst,
                            pen + m.xmin + gx as i32,
                            top + gy as i32,
                            [rgb[0], rgb[1], rgb[2], 255],
                        );
                    }
                }
            }
            pen += self.advance(c);
        }
    }

    /// 자르기 전 래스터 값이 0과 255뿐인지(크기가 글꼴의 픽셀 격자와 맞는지). 테스트와 점검용.
    pub fn coverage_is_binary(&self, c: char) -> bool {
        let (_, cov) = self.font.rasterize(c, self.px);
        cov.iter().all(|&v| v == 0 || v == 255)
    }

    fn advance(&self, c: char) -> i32 {
        self.font.metrics(c, self.px).advance_width.round() as i32
    }
}

pub(crate) fn rgb_bytes(color: u32) -> [u8; 3] {
    [(color >> 16) as u8, (color >> 8) as u8, color as u8]
}

/// premultiplied RGBA 픽셀 하나를 덮어쓴다. 이미지 밖이면 아무것도 하지 않는다.
pub(crate) fn put(dst: &mut Rgba, x: i32, y: i32, px: [u8; 4]) {
    if x < 0 || y < 0 || x as u32 >= dst.w || y as u32 >= dst.h {
        return;
    }
    let i = ((y as u32 * dst.w + x as u32) * 4) as usize;
    dst.px[i..i + 4].copy_from_slice(&px);
}
