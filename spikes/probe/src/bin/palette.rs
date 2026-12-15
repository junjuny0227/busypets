//! 질문 7: 구운 시트에 런타임 팔레트 치환이 쓸 만한가.
//!
//! palette --src <green.png> --base <7색> --to <7색> --out <png> [--ref <구운 png> --compare <png>]
//! palette --color <slime-color.png> --light <slime-light.png> [--glow <7색>] --base … --to … --out … [--ref … --compare …]
//!
//! - `--src`(방식 A, 계획 그대로): 구운 시트에서 RGB가 기준 팔레트의 색과 정확히 같은 픽셀을 대상 색으로 바꾼다
//!   (알파는 그대로). 일치하지 않는 픽셀 수와 비율을 출력한다(불투명/반투명으로 나눠서).
//! - `--color`/`--light`(방식 C, `spikes/layers.mjs` 출력): color 층만 정확 치환하고 glow 층은 색상을 돌려 합성한다
//!   (`sheet::compose`, overlay와 같은 코드). `--glow`는 light 층을 구운 팔레트다. 없으면 `--base`로 보고
//!   색상을 `--to`로 돌린다. light 층을 대상 색으로 따로 구웠으면 `--glow`에 `--to`와 같은 값을 준다.
//! - `--ref`: pixelfx가 대상 팔레트로 직접 구운 시트와 픽셀 단위로 비교한다.
//! - `--compare`: 프레임 7개를 3배로 키운 비교 이미지. 행은 [원본, 런타임, 구운 것] × [어두운, 밝은 배경],
//!   구운 것을 straight로 잘못 읽었을 때(밝은 배경), 차이 지도(런타임 vs 구운 것) 순서다.
//!   1–6행은 시트 RGB를 premultiplied로 보고 합성한다(`sheet::pixelfx_to_argb` 설명 참고).
//!   색은 `--base`, `--to`에 `#rrggbb` 7개를 쉼표로(또는 JSON 배열로) 준다.

use std::path::{Path, PathBuf};

use probe::sheet::{self, Image, compose, load_meta, load_png, parse_palette, recolor, save_png};

enum Src {
    Baked(PathBuf),
    Layers(PathBuf, PathBuf, Option<Vec<[u8; 3]>>),
}

struct Args {
    src: Src,
    base: Vec<[u8; 3]>,
    to: Vec<[u8; 3]>,
    out: PathBuf,
    reference: Option<PathBuf>,
    compare: Option<PathBuf>,
}

fn usage() -> ! {
    eprintln!(
        "usage: palette (--src <png> | --color <png> --light <png> [--glow <7색>]) --base <7색> --to <7색> --out <png> [--ref <png> --compare <png>]"
    );
    std::process::exit(2)
}

fn parse_args() -> Args {
    let (mut src, mut base, mut to, mut out, mut reference, mut compare) = (None, None, None, None, None, None);
    let (mut color, mut light, mut glow) = (None, None, None);
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let v = it.next().unwrap_or_else(|| usage());
        match k.as_str() {
            "--src" => src = Some(PathBuf::from(v)),
            "--color" => color = Some(PathBuf::from(v)),
            "--light" => light = Some(PathBuf::from(v)),
            "--glow" => glow = Some(parse_palette(&v).filter(|p| p.len() == 7).unwrap_or_else(|| usage())),
            "--base" => base = parse_palette(&v),
            "--to" => to = parse_palette(&v),
            "--out" => out = Some(PathBuf::from(v)),
            "--ref" => reference = Some(PathBuf::from(v)),
            "--compare" => compare = Some(PathBuf::from(v)),
            _ => usage(),
        }
    }
    let src = match (src, color, light) {
        (Some(s), None, None) if glow.is_none() => Src::Baked(s),
        (None, Some(c), Some(l)) => Src::Layers(c, l, glow),
        _ => usage(),
    };
    let (Some(base), Some(to), Some(out)) = (base, to, out) else { usage() };
    if base.len() != 7 || to.len() != 7 || (compare.is_some() && reference.is_none()) {
        usage();
    }
    Args { src, base, to, out, reference, compare }
}

fn pct(n: usize, d: usize) -> f64 {
    if d == 0 { 0.0 } else { n as f64 * 100.0 / d as f64 }
}

fn main() {
    let a = parse_args();
    // src: 치환 전 모습(비교 이미지 1행), img: 런타임 치환 결과
    let (src, img, st, dir) = match &a.src {
        Src::Baked(p) => {
            let src = load_png(p);
            let mut img = Image { w: src.w, h: src.h, rgba: src.rgba.clone() };
            let st = recolor(&mut img, &a.base, &a.to);
            (src, img, st, p.parent().unwrap().to_path_buf())
        }
        Src::Layers(c, l, glow) => {
            let (color, light) = (load_png(c), load_png(l));
            let glow = glow.as_deref().unwrap_or(&a.base);
            // 1행(치환 전 모습)은 기준 팔레트로 합성한 것. glow를 따로 구운 경우에도 기준 glow 대신 그 glow를 돌려 쓴다.
            let (src, _) = compose(&color, &light, &a.base, &a.base, glow);
            let (img, st) = compose(&color, &light, &a.base, &a.to, glow);
            let how = if glow == &a.to[..] { "baked per color" } else { "hue-rotated" };
            println!("mode C: color layer recolored exactly, glow {how}; stats below are for the color layer");
            (src, img, st, c.parent().unwrap().to_path_buf())
        }
    };
    save_png(&a.out, &img);
    println!("sheet {}x{}, visible(alpha>0) pixels {}", img.w, img.h, st.visible);
    println!("matched {} ({:.2}%)", st.matched, pct(st.matched, st.visible));
    println!(
        "unmatched {} ({:.2}%): opaque {} ({:.2}%), translucent {} ({:.2}%)",
        st.unmatched(),
        pct(st.unmatched(), st.visible),
        st.unmatched_opaque,
        pct(st.unmatched_opaque, st.visible),
        st.unmatched_translucent,
        pct(st.unmatched_translucent, st.visible)
    );
    println!("wrote {}", a.out.display());

    let Some(ref_path) = &a.reference else { return };
    let baked = load_png(ref_path);
    assert!(baked.w == img.w && baked.h == img.h, "시트 크기가 다르다");
    let mut differ = 0;
    let (mut differ_opaque, mut differ_translucent, mut max_d, mut sum_d) = (0, 0, 0u8, 0u64);
    for (p, q) in img.rgba.chunks_exact(4).zip(baked.rgba.chunks_exact(4)) {
        if p[3] == 0 && q[3] == 0 {
            continue;
        }
        let d = (0..4).map(|i| p[i].abs_diff(q[i])).max().unwrap();
        if d > 0 {
            differ += 1;
            if q[3] == 255 { differ_opaque += 1 } else { differ_translucent += 1 }
            max_d = max_d.max(d);
            sum_d += d as u64;
        }
    }
    let visible = img.rgba.chunks_exact(4).zip(baked.rgba.chunks_exact(4)).filter(|(p, q)| p[3] > 0 || q[3] > 0).count();
    println!(
        "vs baked: differ {} of {} ({:.2}%): baked opaque {}, baked translucent {}; max channel diff {}, mean {:.1}",
        differ,
        visible,
        pct(differ, visible),
        differ_opaque,
        differ_translucent,
        max_d,
        if differ > 0 { sum_d as f64 / differ as f64 } else { 0.0 }
    );

    if let Some(cmp) = &a.compare {
        let meta = load_meta(&dir.join("slime.json"));
        compare_image(cmp, &meta, &[&src, &img, &baked]);
        println!("wrote {}", cmp.display());
    }
}

const ZOOM: usize = 3;
const PICK: [usize; 7] = [0, 8, 16, 24, 32, 40, 48];
const DARK: [u8; 3] = [0x1e, 0x1e, 0x24];
const LIGHT: [u8; 3] = [0xf2, 0xf2, 0xee];

/// 행: 원본/어두운, 런타임/어두운, 구운 것/어두운, 원본/밝은, 런타임/밝은, 구운 것/밝은,
/// 구운 것/밝은(straight로 읽음), 차이(런타임 vs 구운 것).
fn compare_image(path: &Path, meta: &sheet::SheetMeta, imgs: &[&Image; 3]) {
    let [_, _, fw, fh] = meta.frames[0];
    let (cw, ch) = (fw * ZOOM, fh * ZOOM);
    let rows = 8;
    let mut out = Image { w: cw * PICK.len(), h: ch * rows, rgba: vec![255; cw * PICK.len() * ch * rows * 4] };
    for (col, &fi) in PICK.iter().enumerate() {
        let [fx, fy, _, _] = meta.frames[fi.min(meta.frames.len() - 1)];
        for row in 0..rows {
            for y in 0..fh {
                for x in 0..fw {
                    let at = |img: &Image| {
                        let i = ((fy + y) * img.w + fx + x) * 4;
                        [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]
                    };
                    // premultiplied: rgb + bg*(1-a)
                    let over = |p: [u8; 4], bg: [u8; 3]| {
                        let a = p[3] as u32;
                        [0, 1, 2].map(|k| (p[k] as u32 + bg[k] as u32 * (255 - a) / 255).min(255) as u8)
                    };
                    // straight: rgb*a + bg*(1-a) (PNG 규약대로 읽는 일반 뷰어)
                    let over_straight = |p: [u8; 4], bg: [u8; 3]| {
                        let a = p[3] as u32;
                        [0, 1, 2].map(|k| ((p[k] as u32 * a + bg[k] as u32 * (255 - a)) / 255) as u8)
                    };
                    let px = match row {
                        0..=2 => over(at(imgs[row]), DARK),
                        3..=5 => over(at(imgs[row - 3]), LIGHT),
                        6 => over_straight(at(imgs[2]), LIGHT),
                        _ => {
                            let (p, q) = (at(imgs[1]), at(imgs[2]));
                            let d = (0..4).map(|i| p[i].abs_diff(q[i])).max().unwrap();
                            if d == 0 { [0, 0, 0] } else { [255, (255 - (d as u32 * 4).min(255)) as u8, 0] }
                        }
                    };
                    for dy in 0..ZOOM {
                        for dx in 0..ZOOM {
                            let (ox, oy) = (col * cw + x * ZOOM + dx, row * ch + y * ZOOM + dy);
                            let i = (oy * out.w + ox) * 4;
                            out.rgba[i..i + 3].copy_from_slice(&px);
                        }
                    }
                }
            }
        }
    }
    save_png(path, &out);
}
