//! 계획 4 Task 2: 몸 마스크와 클릭 판정(맞춘 위치, pivot, 배율, 좌우 뒤집기).

use std::fs::File;
use std::path::{Path, PathBuf};

use pet_core::event::{AgentId, SessionKey};
use pet_render::{
    BodyMask, PaletteMap, Placed, Rect, SheetMeta, compose_into, hit_test, load_pack, snap_to_pixel,
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn key(id: &str) -> SessionKey {
    SessionKey {
        agent: AgentId::Claude,
        id: id.to_string(),
    }
}

fn read_png(path: &Path) -> (u32, u32, Vec<u8>) {
    let dec = png::Decoder::new(std::io::BufReader::new(File::open(path).unwrap()));
    let mut reader = dec.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

/// 몸 픽셀 목록으로 마스크를 만든다(`BodyMask` 비트 배치: 픽셀 i = y·w + x, `bits[i / 64]`의 `i % 64`번째 비트).
fn mask(w: u32, h: u32, body: &[(u32, u32)]) -> BodyMask {
    let mut bits = vec![0u64; (w as usize * h as usize).div_ceil(64)];
    for &(x, y) in body {
        let i = (y * w + x) as usize;
        bits[i / 64] |= 1 << (i % 64);
    }
    BodyMask { w, h, bits }
}

fn meta(size: (u32, u32), frames: Vec<Rect>, pivot: (i32, i32)) -> SheetMeta {
    SheetMeta {
        size,
        frame_w: frames[0].w,
        frame_h: frames[0].h,
        frames,
        pivot,
        fps: 12,
        looped: true,
        ..Default::default()
    }
}

fn rect(x: u32, y: u32, w: u32, h: u32) -> Rect {
    Rect { x, y, w, h }
}

#[test]
fn glow_pixels_are_not_hit() {
    let pack =
        load_pack(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/pets/slime")).unwrap();
    let (w, h, color) = read_png(&fixture("composite/color.png"));
    let (_, _, glow) = read_png(&fixture("composite/glow.p1.png"));
    let stride = w as usize * 4;
    let mut dst = vec![0u8; stride * h as usize];
    let body = compose_into(
        &fixture("composite/color.png"),
        Some(&fixture("composite/glow.p1.png")),
        &PaletteMap::for_color(&pack, 1),
        &mut dst,
        stride,
    )
    .unwrap();

    let at = |x: u32, y: u32| (y * w + x) as usize * 4;
    let glow_only = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .find(|&(x, y)| {
            color[at(x, y) + 3] == 0 && glow[at(x, y) + 3] != 0 && dst[at(x, y) + 3] != 0
        })
        .expect("fixture has a glow-only pixel");
    let solid = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .find(|&(x, y)| color[at(x, y) + 3] != 0)
        .expect("fixture has a body pixel");
    assert!(!body.get(glow_only.0, glow_only.1));
    assert!(body.get(solid.0, solid.1));

    // 배율 1, 화면 배율 1, pivot (48, 72)를 (100, 100)에 둔다 → 프레임 왼쪽 위는 (52, 28).
    let m = meta((w, h), vec![rect(0, 0, w, h)], (48, 72));
    let placed = [Placed {
        key: key("a"),
        mask: &body,
        meta: &m,
        frame: 0,
        x_pt: 100.0,
        y_pt: 100.0,
        flip: false,
        scale: 1,
    }];
    let pt = |(x, y): (u32, u32)| (52.0 + x as f64 + 0.5, 28.0 + y as f64 + 0.5);
    let (gx, gy) = pt(glow_only);
    assert_eq!(hit_test(&placed, gx, gy, 1.0), None);
    let (sx, sy) = pt(solid);
    assert_eq!(hit_test(&placed, sx, sy, 1.0), Some(key("a")));
    // 프레임 밖은 None.
    assert_eq!(hit_test(&placed, 10.0, 10.0, 1.0), None);
}

#[test]
fn hit_test_uses_snapped_position() {
    assert_eq!(snap_to_pixel(10.3, 2.0), 10.5);
    assert_eq!(snap_to_pixel(10.2, 2.0), 10.0);
    assert_eq!(snap_to_pixel(10.3, 1.0), 10.0);

    // 4×1 프레임, 0열은 비고 1–3열이 몸. 배율 2, 화면 배율 2, pivot (0, 0)을 x = 10.3pt에.
    // 맞춘 자리는 10.5pt → 1열은 [12.5, 14.5), 3열은 [16.5, 18.5). 맞추기 전이면 [12.3, 14.3), [16.3, 18.3).
    let body = mask(4, 1, &[(1, 0), (2, 0), (3, 0)]);
    let m = meta((4, 1), vec![rect(0, 0, 4, 1)], (0, 0));
    let placed = [Placed {
        key: key("a"),
        mask: &body,
        meta: &m,
        frame: 0,
        x_pt: 10.3,
        y_pt: 0.0,
        flip: false,
        scale: 2,
    }];
    assert_eq!(
        hit_test(&placed, 12.4, 1.0, 2.0),
        None,
        "left edge before snapping"
    );
    assert_eq!(hit_test(&placed, 12.6, 1.0, 2.0), Some(key("a")));
    assert_eq!(
        hit_test(&placed, 18.4, 1.0, 2.0),
        Some(key("a")),
        "right edge after snapping"
    );
    assert_eq!(hit_test(&placed, 18.6, 1.0, 2.0), None);
}

#[test]
fn hit_test_respects_flip_and_pivot() {
    // 시트 8×2에 4×2 프레임 둘. 몸은 프레임 1의 (0, 0) 한 픽셀(시트 (4, 0)).
    let body = mask(8, 2, &[(4, 0)]);
    let m = meta((8, 2), vec![rect(0, 0, 4, 2), rect(4, 0, 4, 2)], (1, 2));
    let at = |frame, flip| Placed {
        key: key("a"),
        mask: &body,
        meta: &m,
        frame,
        x_pt: 10.0,
        y_pt: 20.0,
        flip,
        scale: 1,
    };
    // 뒤집지 않으면 프레임 왼쪽 위 = (10 − 1, 20 − 2) = (9, 18). 몸은 x [9, 10), y [18, 19).
    let p = [at(1, false)];
    assert_eq!(hit_test(&p, 9.5, 18.5, 1.0), Some(key("a")));
    assert_eq!(hit_test(&p, 9.5, 19.5, 1.0), None);
    assert_eq!(hit_test(&p, 10.5, 18.5, 1.0), None);
    // 프레임 0에는 몸이 없다.
    assert_eq!(hit_test(&[at(0, false)], 9.5, 18.5, 1.0), None);
    // 뒤집으면 pivot을 축으로 좌우가 바뀐다: 프레임 왼쪽 위 x = 10 − (4 − 1) = 7, 원본 0열은 3번째 칸 [10, 11).
    let f = [at(1, true)];
    assert_eq!(hit_test(&f, 10.5, 18.5, 1.0), Some(key("a")));
    assert_eq!(hit_test(&f, 9.5, 18.5, 1.0), None);
    // 없는 프레임 번호는 None(패닉하지 않는다).
    assert_eq!(hit_test(&[at(5, false)], 9.5, 18.5, 1.0), None);

    // 겹치면 뒤 항목(위에 그려진 것)이 먼저다.
    let mut b = at(1, true);
    b.key = key("b");
    b.x_pt = 9.0; // 뒤집힌 몸 [9, 10)
    let both = [at(1, false), b];
    assert_eq!(hit_test(&both, 9.5, 18.5, 1.0), Some(key("b")));
}
