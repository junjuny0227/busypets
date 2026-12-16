//! color 층 팔레트 치환과 색별 glow 합성, 구운 시트 옮기기. 모두 PNG를 **줄 단위로** 읽어 표시 버퍼에 바로 쓴다.
//!
//! 시트 전체 크기의 중간 버퍼(디코드한 color 층, light 층, 합성 결과)를 만들지 않는다. 계획 1에서 시트를 읽을 때 만든
//! 큰 임시 버퍼가 malloc 캐시로 남아 footprint 예산(50MB)을 넘었다(계획 4 Global Constraints).
//!
//! 출력은 premultiplied BGRA(메모리상 `0xAARRGGBB` little-endian, IOSurface `BGRA` 형식과 같음)다.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use crate::hit::BodyMask;
use crate::palette::PaletteMap;
use crate::sheet::RenderError;

/// JS `Uint8ClampedArray`에 쓸 때와 같게: NaN은 0, 0..255로 자르고 짝수 쪽으로 반올림한다.
fn clamp8(v: f64) -> u8 {
    if v.is_nan() {
        0
    } else {
        v.clamp(0.0, 255.0).round_ties_even() as u8
    }
}

/// 픽셀 하나의 합성(pixelfx `composite`와 `spriteSheet` paste를 그대로 따른다, 계획 1 질문 7).
///
/// - `color`: color 층 픽셀(straight RGBA). 알파가 0이 아니고 RGB가 `map.from[i]`와 정확히 같으면 `map.to[i]`로 바꾼다.
///   알파는 그대로 둔다.
/// - `light`: 그 에이전트 색으로 구운 light(glow) 층 픽셀(RGB = 더할 빛, 빛이 있으면 A = 255).
///   불투명 픽셀에는 빛을 더하고, 반투명·투명 픽셀에서는 premultiply해서 빛을 더한 뒤 새 알파로 나눈다.
/// - 결과를 한 번 반올림한 뒤 `rgb * a / 255`로 premultiply한다.
///
/// 반환값은 premultiplied **RGBA**다(`compose_into`는 BGRA로 바꿔 쓴다).
pub fn compose_pixel(color: [u8; 4], light: Option<[u8; 4]>, map: &PaletteMap) -> [u8; 4] {
    // 빛이 없는 투명·불투명 픽셀(시트 대부분)과 빛을 받는 불투명 픽셀은 실수 계산 없이 같은 값을 낸다
    // (`compose_general`과 같음을 테스트가 본다).
    let lit = light.filter(|&[lr, lg, lb, la]| la != 0 && (lr | lg | lb) != 0);
    match (color, lit) {
        ([_, _, _, 0], None) => return [0, 0, 0, 0],
        ([r, g, b, 255], lit) => {
            let [_, r, g, b] = map.map(u32::from_be_bytes([0, r, g, b])).to_be_bytes();
            let [lr, lg, lb, _] = lit.unwrap_or([0; 4]);
            return [
                r.saturating_add(lr),
                g.saturating_add(lg),
                b.saturating_add(lb),
                255,
            ];
        }
        _ => {}
    }
    compose_general(color, light, map)
}

/// [`compose_pixel`]의 일반 경로(빠른 경로 없이 정의 그대로).
fn compose_general(color: [u8; 4], light: Option<[u8; 4]>, map: &PaletteMap) -> [u8; 4] {
    let [mut r, mut g, mut b, a8] = color;
    if a8 != 0 {
        let to = map.map(u32::from_be_bytes([0, r, g, b]));
        [_, r, g, b] = to.to_be_bytes();
    }
    let (mut rgb, mut a) = ([r as f64, g as f64, b as f64], a8 as f64);
    if let Some([lr, lg, lb, la]) = light
        && la != 0
        && (lr | lg | lb) != 0
    {
        let lt = [lr as f64, lg as f64, lb as f64];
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
    let (rgb, a) = (rgb.map(clamp8), clamp8(a));
    let k = a as f64 / 255.0;
    let [r, g, b] = rgb.map(|v| clamp8(v as f64 * k));
    [r, g, b, a]
}

type PngReader = png::Reader<BufReader<File>>;

/// RGBA8, 비인터레이스 PNG만 연다(계획 3이 굽는 형식). 다른 형식은 오류다.
fn open_rgba8(path: &Path) -> Result<PngReader, RenderError> {
    let file = File::open(path).map_err(|e| RenderError::io(path, e))?;
    // 기본 8KiB 버퍼면 glow 층(수십 KiB)을 읽는 데 read를 여러 번 부른다. 시트 크기보다 훨씬 작은 64KiB로 한 번에 읽는다.
    let reader = png::Decoder::new(BufReader::with_capacity(64 * 1024, file))
        .read_info()
        .map_err(|e| RenderError::format(path, e))?;
    let info = reader.info();
    if info.interlaced {
        return Err(RenderError::format(path, "인터레이스 PNG는 읽지 않는다"));
    }
    if reader.output_color_type() != (png::ColorType::Rgba, png::BitDepth::Eight) {
        return Err(RenderError::format(
            path,
            format!("RGBA8 PNG만 읽는다({:?})", reader.output_color_type()),
        ));
    }
    Ok(reader)
}

/// `dst`가 `w`×`h` BGRA를 `dst_stride` 간격으로 담을 수 있는지 본다.
fn check_dst(
    path: &Path,
    w: u32,
    h: u32,
    dst: &[u8],
    dst_stride: usize,
) -> Result<(), RenderError> {
    let row = w as usize * 4;
    let need = match h {
        0 => 0,
        h => dst_stride * (h as usize - 1) + row,
    };
    if dst_stride < row || dst.len() < need {
        return Err(RenderError::invalid(
            path,
            format!(
                "dst가 작다: {w}×{h} 시트에 줄 간격 {dst_stride}(최소 {row}), 길이 {}(최소 {need})",
                dst.len()
            ),
        ));
    }
    Ok(())
}

fn next_row<'r>(reader: &'r mut PngReader, path: &Path) -> Result<&'r [u8], RenderError> {
    match reader
        .next_row()
        .map_err(|e| RenderError::format(path, e))?
    {
        Some(row) => Ok(row.data()),
        None => Err(RenderError::format(path, "줄이 모자란다")),
    }
}

/// color 층을 `map`으로 치환하고 그 색의 glow 층과 합성해 `dst`(premultiplied BGRA, 줄 간격 `dst_stride`)에 쓴다.
/// 두 PNG를 줄 단위로 읽어 합성한 줄을 바로 `dst`에 쓴다. 줄 간격 뒤의 여백 바이트는 건드리지 않는다.
/// 돌려주는 `BodyMask`는 color 층 알파가 0이 아닌 픽셀(몸)이고 glow를 넣지 않는다.
pub fn compose_into(
    color_png: &Path,
    glow_png: Option<&Path>,
    map: &PaletteMap,
    dst: &mut [u8],
    dst_stride: usize,
) -> Result<BodyMask, RenderError> {
    let mut color = open_rgba8(color_png)?;
    let (w, h) = (color.info().width, color.info().height);
    let mut glow = match glow_png {
        Some(path) => {
            let reader = open_rgba8(path)?;
            let (gw, gh) = (reader.info().width, reader.info().height);
            if (gw, gh) != (w, h) {
                return Err(RenderError::invalid(
                    path,
                    format!("glow 층 {gw}×{gh}이 color 층 {w}×{h}와 다르다"),
                ));
            }
            Some((reader, path))
        }
        None => None,
    };
    check_dst(color_png, w, h, dst, dst_stride)?;

    let mut mask = BodyMask::new(w, h);
    let row_len = w as usize * 4;
    // 픽셀 아트는 같은 (color, light) 픽셀이 줄 안에 이어진다: 바로 앞 픽셀과 같으면 그 결과를 다시 쓴다.
    let mut last_in: Option<([u8; 4], Option<[u8; 4]>)> = None;
    let mut last_out = [0u8; 4];
    for y in 0..h {
        let crow = next_row(&mut color, color_png)?.as_chunks::<4>().0;
        let lrow = match &mut glow {
            Some((reader, path)) => Some(next_row(reader, path)?.as_chunks::<4>().0),
            None => None,
        };
        let out = dst[y as usize * dst_stride..][..row_len]
            .as_chunks_mut::<4>()
            .0;
        for (x, (o, &c)) in out.iter_mut().zip(crow).enumerate() {
            let l = lrow.map(|l| l[x]);
            if last_in != Some((c, l)) {
                let [r, g, b, a] = compose_pixel(c, l, map);
                last_out = [b, g, r, a];
                last_in = Some((c, l));
            }
            *o = last_out;
            if c[3] != 0 {
                mask.set(x as u32, y);
            }
        }
    }
    Ok(mask)
}

/// 이미 구운 premultiplied 시트(이펙트)를 줄 단위로 `dst`(BGRA, 줄 간격 `dst_stride`)에 옮긴다.
/// 알파로 나누거나 다시 곱하지 않고 채널 순서만 RGBA → BGRA로 바꾼다.
pub fn decode_into(png: &Path, dst: &mut [u8], dst_stride: usize) -> Result<(), RenderError> {
    let mut reader = open_rgba8(png)?;
    let (w, h) = (reader.info().width, reader.info().height);
    check_dst(png, w, h, dst, dst_stride)?;
    let row_len = w as usize * 4;
    for y in 0..h as usize {
        let row = next_row(&mut reader, png)?;
        let out = &mut dst[y * dst_stride..][..row_len];
        for (o, p) in out
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(row.as_chunks::<4>().0)
        {
            *o = [p[2], p[1], p[0], p[3]];
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{compose_general, compose_pixel};
    use crate::palette::PaletteMap;

    /// 빠른 경로는 일반 경로와 모든 알파·빛 경우에서 같은 값을 낸다(그림이 바뀌지 않는다).
    #[test]
    fn fast_path_matches_general_path() {
        let map = PaletteMap {
            from: [
                0x102030, 0x405060, 0x708090, 0xa0b0c0, 0xd0e0f0, 0x000000, 0xffffff,
            ],
            to: [
                0x112233, 0x445566, 0x778899, 0xaabbcc, 0xddeeff, 0x010203, 0xfefdfc,
            ],
        };
        let lights = [
            None,
            Some([0, 0, 0, 0]),
            Some([0, 0, 0, 255]),
            Some([9, 0, 0, 0]),
            Some([40, 80, 120, 255]),
            Some([255, 255, 255, 255]),
        ];
        let rgbs = [
            [0x10, 0x20, 0x30],
            [0x40, 0x50, 0x60],
            [0, 0, 0],
            [255, 255, 255],
            [1, 2, 3],
            [200, 17, 99],
        ];
        for a in 0..=255u8 {
            for [r, g, b] in rgbs {
                for light in lights {
                    let c = [r, g, b, a];
                    assert_eq!(
                        compose_pixel(c, light, &map),
                        compose_general(c, light, &map),
                        "color {c:?} light {light:?}"
                    );
                }
            }
        }
    }
}
