//! pixelfx 시트(PNG + Aseprite 형식 JSON) 읽기와 팔레트 치환 (질문 7). `palette`와 `overlay`가 함께 쓴다.

use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;
use std::sync::Arc;

/// RGBA8 이미지(straight alpha, PNG 그대로).
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

pub fn load_png(path: &Path) -> Image {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().expect("png header");
    let mut buf = vec![0; reader.output_buffer_size().expect("png size")];
    let info = reader.next_frame(&mut buf).expect("png frame");
    assert!(
        info.color_type == png::ColorType::Rgba && info.bit_depth == png::BitDepth::Eight,
        "{}: RGBA8 PNG만 읽는다 ({:?} {:?})",
        path.display(),
        info.color_type,
        info.bit_depth
    );
    buf.truncate(info.buffer_size());
    Image { w: info.width as usize, h: info.height as usize, rgba: buf }
}

pub fn save_png(path: &Path, img: &Image) {
    let file = File::create(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut enc = png::Encoder::new(BufWriter::new(file), img.w as u32, img.h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().expect("png header").write_image_data(&img.rgba).expect("png data");
}

/// `#061412,#0b2f2b,…` 또는 JSON 배열 `["#061412", …]`을 RGB 목록으로.
pub fn parse_palette(s: &str) -> Option<Vec<[u8; 3]>> {
    s.split(|c: char| c == ',' || c.is_whitespace())
        .map(|t| t.trim_matches(|c| matches!(c, '[' | ']' | '"' | '\'' | '#')))
        .filter(|t| !t.is_empty())
        .map(|t| {
            let v = u32::from_str_radix(t, 16).ok().filter(|_| t.len() == 6)?;
            Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
        })
        .collect()
}

/// 치환 결과 집계. "보이는" 픽셀은 알파가 0이 아닌 것.
#[derive(Default, Debug)]
pub struct RecolorStats {
    pub visible: usize,
    pub matched: usize,
    pub unmatched_opaque: usize,
    pub unmatched_translucent: usize,
}

impl RecolorStats {
    pub fn unmatched(&self) -> usize {
        self.unmatched_opaque + self.unmatched_translucent
    }
}

/// RGB가 `base[i]`와 정확히 같은 픽셀을 `to[i]`로 바꾼다. 알파는 그대로 둔다.
pub fn recolor(img: &mut Image, base: &[[u8; 3]], to: &[[u8; 3]]) -> RecolorStats {
    assert_eq!(base.len(), to.len());
    let mut st = RecolorStats::default();
    for p in img.rgba.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        st.visible += 1;
        match base.iter().position(|c| c[..] == p[..3]) {
            Some(i) => {
                p[..3].copy_from_slice(&to[i]);
                st.matched += 1;
            }
            None if p[3] == 255 => st.unmatched_opaque += 1,
            None => st.unmatched_translucent += 1,
        }
    }
    st
}

/// pixelfx `--sheet` JSON의 프레임 목록(시트 픽셀 좌표)과 fps.
pub struct SheetMeta {
    pub frames: Vec<[usize; 4]>,
    pub fps: f64,
}

pub fn load_meta(path: &Path) -> SheetMeta {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let v: serde_json::Value = serde_json::from_str(&text).expect("sheet json");
    let num = |v: &serde_json::Value| v.as_u64().expect("number") as usize;
    let frames = v["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .map(|f| {
            let r = &f["frame"];
            [num(&r["x"]), num(&r["y"]), num(&r["w"]), num(&r["h"])]
        })
        .collect();
    let fps = v["meta"]["pixelfx"]["fps"].as_f64().unwrap_or(30.0);
    SheetMeta { frames, fps }
}

/// pixelfx 시트 PNG → ARGB u32(메모리상 BGRA, `macos`의 presenter들과 같은 형식).
///
/// pixelfx `spriteSheet`는 프레임을 투명 검정 위에 `rgb*a`로 얹는다. 그래서 PNG의 RGB는 이미 알파가 곱해진
/// premultiplied 값이다(PNG 규약상 straight로 읽으면 반투명 glow가 한 번 더 어두워져 밝은 배경에서 회색 얼룩이 된다).
/// 여기서는 다시 곱하지 않고 그대로 premultiplied로 넘긴다. 시트를 여러 곳(CGImage, 클릭 판정)이 함께 쓰므로 Arc로,
/// 중간 Vec 없이 바로 만든다.
pub fn pixelfx_to_argb(img: &Image) -> Arc<[u32]> {
    img.rgba
        .chunks_exact(4)
        .map(|p| ((p[3] as u32) << 24) | ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32)
        .collect()
}

fn hsv(c: [f64; 3]) -> [f64; 3] {
    let (mx, mn) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == c[0] {
        ((c[1] - c[2]) / d) % 6.0
    } else if mx == c[1] {
        (c[2] - c[0]) / d + 2.0
    } else {
        (c[0] - c[1]) / d + 4.0
    };
    [h * 60.0, if mx > 0.0 { d / mx } else { 0.0 }, mx]
}

fn from_hsv([h, s, v]: [f64; 3]) -> [f64; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let [r, g, b] = match h {
        h if h < 60.0 => [c, x, 0.0],
        h if h < 120.0 => [x, c, 0.0],
        h if h < 180.0 => [0.0, c, x],
        h if h < 240.0 => [0.0, x, c],
        h if h < 300.0 => [x, 0.0, c],
        _ => [c, 0.0, x],
    };
    [r + m, g + m, b + m].map(|v| v.min(255.0).round())
}

/// 팔레트 방식 C: color 층은 RGB가 `base[i]`와 정확히 같으면 `to[i]`로 바꾸고, light(glow) 층은 색상(hue)을
/// `glow_pal[4]`→`to[4]`만큼 돌린 뒤, pixelfx의 `composite`(빛을 더함)와 `spriteSheet`의 paste(`rgb*a`)를 그대로
/// 따라 합성한다. 결과는 pixelfx `--sheet` PNG와 같은 형식이다. 집계는 color 층 기준.
/// `glow_pal`은 light 층을 구운 팔레트다. glow를 대상 색으로 따로 구웠으면 `to`를 주고(돌리지 않음),
/// 기준 팔레트의 glow를 돌려 쓰려면 `base`를 준다.
pub fn compose(
    color: &Image,
    light: &Image,
    base: &[[u8; 3]],
    to: &[[u8; 3]],
    glow_pal: &[[u8; 3]],
) -> (Image, RecolorStats) {
    assert!(color.w == light.w && color.h == light.h, "color 층과 light 층 크기가 다르다");
    let mut c = Image { w: color.w, h: color.h, rgba: color.rgba.clone() };
    let st = recolor(&mut c, base, to);
    let f = |p: [u8; 3]| p.map(|v| v as f64);
    let dh = hsv(f(to[4]))[0] - hsv(f(glow_pal[4]))[0];
    // JS의 Uint8ClampedArray 저장과 같게: 0..255로 자르고 짝수 쪽으로 반올림
    let clamp = |v: f64| v.clamp(0.0, 255.0).round_ties_even() as u8;
    for (p, l) in c.rgba.chunks_exact_mut(4).zip(light.rgba.chunks_exact(4)) {
        let (mut rgb, mut a) = ([p[0], p[1], p[2]].map(|v| v as f64), p[3] as f64);
        if l[3] != 0 {
            let lt = if dh == 0.0 {
                f([l[0], l[1], l[2]])
            } else {
                let [h, s, v] = hsv(f([l[0], l[1], l[2]]));
                from_hsv([(h + dh + 360.0) % 360.0, s, v])
            };
            if a < 255.0 {
                let pa = a / 255.0;
                let pr = [0, 1, 2].map(|k| rgb[k] * pa + lt[k]);
                let na = pa.max(lt[0].max(lt[1]).max(lt[2]) / 255.0).min(1.0);
                if na > 0.0 {
                    rgb = pr.map(|v| (v / na).min(255.0));
                    a = na * 255.0;
                }
            } else {
                rgb = [0, 1, 2].map(|k| (rgb[k] + lt[k]).min(255.0));
            }
        }
        let (rgb, a) = (rgb.map(clamp), clamp(a));
        let k = a as f64 / 255.0;
        for i in 0..3 {
            p[i] = clamp(rgb[i] as f64 * k);
        }
        p[3] = a;
    }
    (c, st)
}
