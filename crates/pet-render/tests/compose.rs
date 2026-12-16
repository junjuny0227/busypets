//! 계획 4 Task 2: color 층 팔레트 치환, 색별 glow 합성, premultiplied 읽기, 줄 단위 쓰기.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use pet_render::{PaletteMap, compose_into, compose_pixel, decode_into, load_pack};

/// 테스트 전용 집계 할당자: 켜 둔 스레드에서 할당된 가장 큰 블록 크기를 잰다.
struct MaxAlloc;

static MAX_BLOCK: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static TRACK: Cell<bool> = const { Cell::new(false) };
}

fn note(size: usize) {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        MAX_BLOCK.fetch_max(size, Ordering::Relaxed);
    }
}

unsafe impl GlobalAlloc for MaxAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: MaxAlloc = MaxAlloc;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn slime() -> pet_render::PetPack {
    load_pack(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/pets/slime")).unwrap()
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) {
    let mut enc = png::Encoder::new(BufWriter::new(File::create(path).unwrap()), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(rgba).unwrap();
}

/// 비교용으로 PNG를 통째로 읽는다(RGBA8, PNG 바이트 그대로).
fn read_png(path: &Path) -> (u32, u32, Vec<u8>) {
    let dec = png::Decoder::new(std::io::BufReader::new(File::open(path).unwrap()));
    let mut reader = dec.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

/// BGRA(stride 간격) → RGBA(빽빽하게).
fn bgra_to_rgba(dst: &[u8], w: u32, h: u32, stride: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as usize {
        for p in dst[y * stride..y * stride + w as usize * 4]
            .as_chunks::<4>()
            .0
            .iter()
        {
            out.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    out
}

fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// JS Uint8ClampedArray처럼 0..255로 자르고 짝수 쪽으로 반올림한 `v * a / 255`.
fn premul(v: u8, a: u8) -> u8 {
    (v as f64 * (a as f64 / 255.0)).round_ties_even() as u8
}

#[test]
fn palette_swap_maps_each_step() {
    let pack = slime();
    let tmp = tempfile::tempdir().unwrap();
    let alphas = [255u8, 200, 128, 255, 64, 1, 255];
    let mut color = Vec::new();
    for (i, &a) in alphas.iter().enumerate() {
        color.extend_from_slice(&rgb(pack.base_palette[i]));
        color.push(a);
    }
    color.extend_from_slice(&[0x47, 0xc7, 0x52, 0]); // 투명(기준 색이어도 알파 0)
    let path = tmp.path().join("color.png");
    write_png(&path, 2, 4, &color);

    let map = PaletteMap::for_color(&pack, 1);
    let mut dst = vec![0u8; 2 * 4 * 4];
    let mask = compose_into(&path, None, &map, &mut dst, 2 * 4).unwrap();
    let out = bgra_to_rgba(&dst, 2, 4, 8);
    for (i, &a) in alphas.iter().enumerate() {
        let [r, g, b] = rgb(pack.agent_palettes[1][i]);
        let expect = [premul(r, a), premul(g, a), premul(b, a), a];
        assert_eq!(out[i * 4..i * 4 + 4], expect, "step {i}");
    }
    assert_eq!(out[28..32], [0, 0, 0, 0]);
    assert_eq!((mask.w, mask.h), (2, 4));
    for i in 0..7 {
        assert!(mask.get(i % 2, i / 2), "step {i} is body");
    }
    assert!(!mask.get(1, 3), "transparent pixel is not body");
}

#[test]
fn composite_matches_pixelfx_baked_sheet() {
    let pack = slime();
    let map = PaletteMap::for_color(&pack, 1);
    let (w, h, baked) = read_png(&fixture("composite/baked.p1.png"));
    let stride = w as usize * 4;
    let mut dst = vec![0u8; stride * h as usize];
    compose_into(
        &fixture("composite/color.png"),
        Some(&fixture("composite/glow.p1.png")),
        &map,
        &mut dst,
        stride,
    )
    .unwrap();
    let out = bgra_to_rgba(&dst, w, h, stride);
    let diff = out
        .as_chunks::<4>()
        .0
        .iter()
        .zip(baked.as_chunks::<4>().0.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(diff, 0, "pixels differing from pixelfx bake");
    assert!(
        baked
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] != 0 && p[3] != 255),
        "fixture has translucent glow"
    );
}

#[test]
fn sheet_is_read_premultiplied() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("effect.png");
    write_png(&path, 2, 1, &[100, 0, 0, 128, 10, 20, 30, 255]);
    let mut dst = vec![0u8; 8];
    decode_into(&path, &mut dst, 8).unwrap();
    assert_eq!(
        bgra_to_rgba(&dst, 2, 1, 8),
        [100, 0, 0, 128, 10, 20, 30, 255]
    );
    assert_eq!(dst[..4], [0, 0, 100, 128], "BGRA in memory");
}

#[test]
fn compose_into_writes_rows_without_full_buffers() {
    const W: u32 = 784;
    const H: u32 = 704;
    let pack = slime();
    let map = PaletteMap::for_color(&pack, 3);
    let tmp = tempfile::tempdir().unwrap();
    // 기준 팔레트 색, 반투명, 팔레트 밖 색, 투명이 섞인 color 층과 띄엄띄엄 빛이 있는 light 층.
    let mut color = Vec::with_capacity((W * H * 4) as usize);
    let mut light = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let n = x.wrapping_mul(31) ^ y.wrapping_mul(17);
            let a = match n % 5 {
                0 => 0,
                1 => 255,
                2 => (n % 256) as u8,
                _ => 255,
            };
            let c = if n % 9 == 0 {
                [0xff, 0xff, 0xff]
            } else {
                rgb(pack.base_palette[(n % 7) as usize])
            };
            color.extend_from_slice(&[c[0], c[1], c[2], a]);
            if n % 4 == 0 {
                light.extend_from_slice(&[(n % 97) as u8, (n % 53) as u8, (n % 211) as u8, 255]);
            } else {
                light.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    let (cp, lp) = (tmp.path().join("c.png"), tmp.path().join("l.png"));
    write_png(&cp, W, H, &color);
    write_png(&lp, W, H, &light);

    // 통째로 합성한 기대값.
    let mut expect = Vec::with_capacity(color.len());
    for (c, l) in color
        .as_chunks::<4>()
        .0
        .iter()
        .zip(light.as_chunks::<4>().0.iter())
    {
        let p = compose_pixel(
            [c[0], c[1], c[2], c[3]],
            Some([l[0], l[1], l[2], l[3]]),
            &map,
        );
        expect.extend_from_slice(&p);
    }
    drop((color, light));

    let stride = W as usize * 4;
    let mut dst = vec![0u8; stride * H as usize];
    MAX_BLOCK.store(0, Ordering::Relaxed);
    TRACK.with(|t| t.set(true));
    let mask = compose_into(&cp, Some(&lp), &map, &mut dst, stride);
    TRACK.with(|t| t.set(false));
    let mask = mask.unwrap();
    let max = MAX_BLOCK.load(Ordering::Relaxed);
    let row = stride;
    let sheet = stride * H as usize;
    // 가장 큰 블록은 `png` 0.18 디코더의 줄 버퍼다: 해제한 줄을 모아 두다가 max(4줄, 128KiB)가 비면 앞으로 당기므로
    // 시트 높이와 무관하게 256KiB 안이다(png-0.18.1 `decoder/unfiltering_buffer.rs` `shift_back_limit`).
    // 다음은 몸 마스크(픽셀당 1비트, 시트의 1/32)다. 시트 크기 버퍼(디코드한 층이나 합성 결과)는 이보다 훨씬 크다.
    const PNG_ROW_BUFFER: usize = 256 * 1024;
    assert!(
        max <= PNG_ROW_BUFFER && max < sheet / 8,
        "largest block {max} B (row {row} B, sheet {sheet} B)"
    );
    assert_eq!(bgra_to_rgba(&dst, W, H, stride), expect);
    assert_eq!((mask.w, mask.h), (W, H));
}

#[test]
fn dst_stride_larger_than_row_is_respected() {
    let pack = slime();
    let map = PaletteMap::for_color(&pack, 1);
    let (w, h, _) = read_png(&fixture("composite/baked.p1.png"));
    let tight = w as usize * 4;
    let mut a = vec![0u8; tight * h as usize];
    compose_into(
        &fixture("composite/color.png"),
        Some(&fixture("composite/glow.p1.png")),
        &map,
        &mut a,
        tight,
    )
    .unwrap();

    let stride = tight + 64;
    let mut b = vec![0xAB; stride * h as usize];
    compose_into(
        &fixture("composite/color.png"),
        Some(&fixture("composite/glow.p1.png")),
        &map,
        &mut b,
        stride,
    )
    .unwrap();
    assert_eq!(
        bgra_to_rgba(&b, w, h, stride),
        bgra_to_rgba(&a, w, h, tight)
    );
    for y in 0..h as usize {
        assert!(
            b[y * stride + tight..(y + 1) * stride]
                .iter()
                .all(|&v| v == 0xAB),
            "row {y} padding untouched"
        );
    }

    let mut c = vec![0xCD; stride * h as usize];
    decode_into(&fixture("composite/baked.p1.png"), &mut c, stride).unwrap();
    assert_eq!(
        bgra_to_rgba(&c, w, h, stride),
        bgra_to_rgba(&a, w, h, tight)
    );

    // 너무 작은 dst나 줄 간격은 오류다(패닉하지 않는다).
    let mut small = vec![0u8; tight * h as usize - 1];
    assert!(
        compose_into(
            &fixture("composite/color.png"),
            None,
            &map,
            &mut small,
            tight
        )
        .is_err()
    );
    assert!(decode_into(&fixture("composite/color.png"), &mut a, tight - 4).is_err());
}
