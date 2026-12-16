//! 픽셀 글꼴(Galmuri11) 글자 이미지.
//!
//! 글자는 1배율 픽셀로 그리고 표시할 때 글자 배율(메뉴 글자 크기, 1·2·3)로 키운다. 글꼴은 Galmuri 릴리스의 비트맵 글꼴(BDF)이라
//! 래스터 없이 글꼴의 픽셀을 그대로 찍는다(알파는 0 또는 255). 외곽선 글꼴(TTF)을 래스터 라이브러리로
//! 읽으면 한글 전체 글리프 외곽선 때문에 메모리가 앱 예산을 넘었다(계획 4 "변경 기록").

use std::path::Path;

use crate::sheet::{RenderError, Rgba};

/// Galmuri11 BDF의 픽셀 크기(`FONT_ASCENT` 14 + `FONT_DESCENT` 2). 비트맵 글꼴은 이 크기로만 그린다.
pub const GALMURI11_PX: f32 = 16.0;

/// 비트맵 글꼴 하나로 한 줄 글자를 재고 그린다.
pub struct TextRenderer {
    font: bdf::Font,
}

impl TextRenderer {
    /// `font_bytes`는 BDF 내용, `px`는 그 글꼴의 픽셀 크기(`FONT_ASCENT + FONT_DESCENT`,
    /// Galmuri11은 [`GALMURI11_PX`]). 다른 크기면 오류다.
    pub fn new(font_bytes: &[u8], px: f32) -> Result<TextRenderer, RenderError> {
        let font = bdf::Font::parse(font_bytes)
            .map_err(|e| RenderError::format(Path::new("<font>"), e))?;
        let native = font.ascent + font.descent;
        if px != native as f32 {
            return Err(RenderError::invalid(
                Path::new("<font>"),
                format!("비트맵 글꼴은 제 크기({native}px)로만 그린다: {px}px"),
            ));
        }
        Ok(TextRenderer { font })
    }

    /// 한 줄 높이(px).
    pub fn line_height(&self) -> u32 {
        (self.font.ascent + self.font.descent).max(1) as u32
    }

    /// 한 줄로 그렸을 때의 (폭, 높이). 폭은 글자 advance(`DWIDTH`)의 합이다(줄바꿈은 하지 않는다).
    pub fn measure(&self, s: &str) -> (u32, u32) {
        let w: i32 = s
            .chars()
            .map(|c| self.font.glyph(c).map_or(0, |g| g.adv as i32))
            .sum();
        (w.max(0) as u32, self.line_height())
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
        let baseline = y + self.font.ascent;
        let mut pen = x;
        for c in s.chars() {
            let Some(g) = self.font.glyph(c) else {
                continue;
            };
            let top = baseline - (g.yoff as i32 + g.h as i32);
            for gy in 0..g.h as usize {
                for gx in 0..g.w as usize {
                    if self.font.ink(g, gx, gy) {
                        put(
                            dst,
                            pen + g.xoff as i32 + gx as i32,
                            top + gy as i32,
                            [rgb[0], rgb[1], rgb[2], 255],
                        );
                    }
                }
            }
            pen += g.adv as i32;
        }
    }

    /// 글자 픽셀 값이 0과 255뿐인지. 비트맵 글꼴이라 항상 참이다(이전 래스터 방식과의 인터페이스 호환, 테스트용).
    pub fn coverage_is_binary(&self, _c: char) -> bool {
        true
    }

    /// 읽은 글꼴이 들고 있는 힙 바이트(글리프 색인 + 비트맵). 메모리 예산 점검용.
    pub fn heap_bytes(&self) -> usize {
        self.font.heap_bytes()
    }
}

/// BDF 2.1 중 그리는 데 필요한 것만 읽는다: `FONT_ASCENT`/`FONT_DESCENT`와 글리프마다
/// `ENCODING`, `DWIDTH`, `BBX`, `BITMAP`. 비트맵은 줄마다 `ceil(w/8)`바이트로 한 `Vec<u8>`에 이어 담고
/// 글리프 색인(코드포인트 순)에서 오프셋으로 찾는다.
mod bdf {
    /// 글리프 하나. 비트맵은 `Font::bits[off..]`에서 `h`줄, 줄마다 `ceil(w/8)`바이트(MSB가 왼쪽 픽셀).
    #[derive(Clone, Copy)]
    pub(super) struct Glyph {
        cp: u32,
        off: u32,
        pub(super) adv: i16,
        pub(super) w: u8,
        pub(super) h: u8,
        pub(super) xoff: i8,
        /// 기준선에서 비트맵 아래 끝까지(위가 +).
        pub(super) yoff: i8,
    }

    pub(super) struct Font {
        pub(super) ascent: i32,
        pub(super) descent: i32,
        glyphs: Vec<Glyph>,
        /// 글꼴에 없는 글자를 그릴 `.notdef`(`ENCODING -1`).
        notdef: Option<Glyph>,
        bits: Vec<u8>,
    }

    impl Font {
        pub(super) fn parse(bytes: &[u8]) -> Result<Font, String> {
            let text = std::str::from_utf8(bytes).map_err(|e| format!("UTF-8이 아니다: {e}"))?;
            let mut lines = text.lines().map(str::trim_end).enumerate();
            match lines.next() {
                Some((_, l)) if l.starts_with("STARTFONT ") => {}
                _ => return Err("BDF가 아니다(STARTFONT 없음)".into()),
            }
            let mut ascent = None;
            let mut descent = None;
            let mut glyphs = Vec::new();
            let mut notdef = None;
            let mut bits = Vec::new();
            // 지금 읽는 글리프의 (ENCODING, DWIDTH, BBX).
            let mut enc: Option<i64> = None;
            let mut adv: Option<i16> = None;
            let mut bbx: Option<[i32; 4]> = None;
            while let Some((n, line)) = lines.next() {
                let err = |msg: &str| format!("{}번째 줄: {msg}: {line}", n + 1);
                let mut it = line.split_ascii_whitespace();
                let key = it.next().unwrap_or("");
                let mut num = |what: &str| -> Result<i64, String> {
                    it.next()
                        .and_then(|v| v.parse::<i64>().ok())
                        .ok_or_else(|| err(what))
                };
                match key {
                    "FONT_ASCENT" => ascent = Some(num("FONT_ASCENT 값")? as i32),
                    "FONT_DESCENT" => descent = Some(num("FONT_DESCENT 값")? as i32),
                    "STARTCHAR" => (enc, adv, bbx) = (None, None, None),
                    "ENCODING" => enc = Some(num("ENCODING 값")?),
                    "DWIDTH" => adv = Some(num("DWIDTH 값")? as i16),
                    "BBX" => {
                        let mut v = [0; 4];
                        for x in &mut v {
                            *x = num("BBX 값")? as i32;
                        }
                        if !(0..=255).contains(&v[0]) || !(0..=255).contains(&v[1]) {
                            return Err(err("BBX 크기가 범위 밖"));
                        }
                        bbx = Some(v);
                    }
                    "BITMAP" => {
                        let (Some(e), Some([w, h, xoff, yoff])) = (enc, bbx) else {
                            return Err(err("BITMAP 앞에 ENCODING·BBX가 없다"));
                        };
                        let off = bits.len() as u32;
                        let row_bytes = (w as usize).div_ceil(8);
                        for _ in 0..h {
                            let (_, row) = lines
                                .next()
                                .ok_or_else(|| err("비트맵이 끝나기 전에 파일이 끝났다"))?;
                            let row = row.trim();
                            if row.len() < row_bytes * 2 {
                                return Err(err("비트맵 줄이 짧다"));
                            }
                            for i in 0..row_bytes {
                                let b = u8::from_str_radix(&row[2 * i..2 * i + 2], 16)
                                    .map_err(|_| err("비트맵 줄이 16진수가 아니다"))?;
                                bits.push(b);
                            }
                        }
                        let g = Glyph {
                            cp: e.max(0) as u32,
                            off,
                            adv: adv.unwrap_or(w as i16),
                            w: w as u8,
                            h: h as u8,
                            xoff: xoff as i8,
                            yoff: yoff as i8,
                        };
                        match u32::try_from(e).ok().and_then(char::from_u32) {
                            Some(_) => glyphs.push(g),
                            None => notdef = notdef.or(Some(g)),
                        }
                    }
                    _ => {}
                }
            }
            let (Some(ascent), Some(descent)) = (ascent, descent) else {
                return Err("FONT_ASCENT·FONT_DESCENT가 없다".into());
            };
            if glyphs.is_empty() {
                return Err("글리프가 없다".into());
            }
            glyphs.sort_by_key(|g| g.cp);
            glyphs.dedup_by_key(|g| g.cp);
            glyphs.shrink_to_fit();
            bits.shrink_to_fit();
            Ok(Font {
                ascent,
                descent,
                glyphs,
                notdef,
                bits,
            })
        }

        /// `c`의 글리프. 없으면 `.notdef`, 그것도 없으면 `None`(그리지 않고 폭 0).
        pub(super) fn glyph(&self, c: char) -> Option<&Glyph> {
            match self.glyphs.binary_search_by_key(&(c as u32), |g| g.cp) {
                Ok(i) => Some(&self.glyphs[i]),
                Err(_) => self.notdef.as_ref(),
            }
        }

        /// 글리프 `g`의 (x, y) 픽셀(비트맵 왼쪽 위 기준)이 칠해졌는지.
        pub(super) fn ink(&self, g: &Glyph, x: usize, y: usize) -> bool {
            let row_bytes = (g.w as usize).div_ceil(8);
            let b = self.bits[g.off as usize + y * row_bytes + x / 8];
            b & (0x80 >> (x % 8)) != 0
        }

        pub(super) fn heap_bytes(&self) -> usize {
            self.glyphs.capacity() * std::mem::size_of::<Glyph>() + self.bits.capacity()
        }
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
