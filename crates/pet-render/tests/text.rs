//! 계획 4 Task 3: 픽셀 글꼴 글자, 이름표, 호버 말풍선. 저장소의 `assets/fonts/Galmuri11.ttf`를 직접 읽는다.

use std::path::Path;

use pet_render::tag::{TAG_DOT, TAG_GAP, TAG_PAD_X, place_bubble, render_bubble, render_tag};
use pet_render::text::{GALMURI11_PX, TextRenderer};

fn font_bytes() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/Galmuri11.ttf");
    std::fs::read(path).unwrap()
}

fn renderer() -> TextRenderer {
    TextRenderer::new(&font_bytes(), GALMURI11_PX).unwrap()
}

fn alpha(img: &pet_render::Rgba, x: u32, y: u32) -> u8 {
    img.px[((y * img.w + x) * 4 + 3) as usize]
}

#[test]
fn hangul_and_ascii_measure() {
    let t = renderer();
    let ascii = "api-server › feat-login";
    let hangul = "문서 › 초안";
    let (aw, ah) = t.measure(ascii);
    let (hw, hh) = t.measure(hangul);
    assert!(aw > 0 && hw > 0);
    assert_eq!(ah, hh, "줄 높이는 글자와 무관하다");
    assert!(ah >= 11, "Galmuri11 글자 높이(11px)가 들어가야 한다: {ah}");

    // 글자 수에 비례한다: 같은 문자열을 두 번 이으면 폭도 두 배이고, 글자당 폭이 픽셀 글꼴 범위 안이다.
    for s in [ascii, hangul] {
        let (w, _) = t.measure(s);
        let doubled = format!("{s}{s}");
        assert_eq!(t.measure(&doubled).0, 2 * w, "{s}");
        let per_char = w as f32 / s.chars().count() as f32;
        assert!((3.0..=12.0).contains(&per_char), "{s}: 글자당 {per_char}px");
    }
    // 한글은 전각(12px), 영문은 반각보다 좁지 않게.
    assert_eq!(t.measure("가나다").0, 3 * t.measure("가").0);
    assert!(t.measure("가").0 > t.measure("a").0);
}

#[test]
fn text_pixels_are_crisp() {
    let t = renderer();
    for s in ["api-server › feat-login", "문서 › 초안", "main (codex)"] {
        let img = t.render(s, 0xffffff);
        assert_eq!((img.w, img.h), t.measure(s));
        assert_eq!(img.px.len(), (img.w * img.h * 4) as usize);
        let mut ink = 0;
        for px in img.px.as_chunks::<4>().0 {
            assert!(px[3] == 0 || px[3] == 255, "{s}: 알파 {}", px[3]);
            if px[3] == 255 {
                assert_eq!(&px[..3], &[255, 255, 255]);
                ink += 1;
            } else {
                assert_eq!(&px[..3], &[0, 0, 0], "투명 픽셀은 premultiplied 0");
            }
        }
        assert!(ink > 0, "{s}: 글자 픽셀이 있어야 한다");
    }
}

#[test]
fn native_size_has_no_partial_coverage() {
    // 자르기 전 래스터 값이 이미 0/255뿐이어야 픽셀 모양이 글꼴 그대로다(잘못된 크기면 획이 뭉개진다).
    let t = renderer();
    for c in "api-server›feat-login문서초안가힣(codex)".chars() {
        assert!(t.coverage_is_binary(c), "{c}: 부분 coverage가 있다");
    }
}

#[test]
fn hangul_glyph_has_expected_shape() {
    // '문'의 ㅁ 윗변: 글자 이미지 위쪽에 가로로 9px 이상 이어진 획이 있다(빈 상자나 .notdef가 아니다).
    let t = renderer();
    let img = t.render("문", 0x000000);
    let longest_run = (0..img.h)
        .map(|y| {
            let mut best = 0;
            let mut run = 0;
            for x in 0..img.w {
                if alpha(&img, x, y) == 255 {
                    run += 1;
                    best = best.max(run);
                } else {
                    run = 0;
                }
            }
            best
        })
        .max()
        .unwrap();
    assert!(longest_run >= 9, "가장 긴 가로 획 {longest_run}px");
    // 다른 한글 글자는 다른 모양이다.
    assert_ne!(t.render("문", 0).px, t.render("초", 0).px);
}

#[test]
fn tag_image_contains_text() {
    let t = renderer();
    let label = "api-server › feat-login";
    let (tw, th) = t.measure(label);
    let tag = render_tag(&t, label, 0x3b7bd4);
    // 점 + 점과 글자 사이 + 좌우 여백.
    assert!(tag.w > tw + TAG_DOT + TAG_GAP + TAG_PAD_X);
    assert_eq!(tag.w, tw + TAG_DOT + TAG_GAP + 2 * TAG_PAD_X);
    assert!(tag.h > th);
    // 글자(흰색, 불투명)와 점(에이전트 색)이 있다.
    let has = |rgb: [u8; 3]| {
        tag.px
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] == 255 && p[..3] == rgb)
    };
    assert!(has([0xff, 0xff, 0xff]), "글자");
    assert!(has([0x3b, 0x7b, 0xd4]), "에이전트 색 점");
    // 알약: 네 모서리는 투명, 가운데 배경은 반투명.
    assert_eq!(alpha(&tag, 0, 0), 0);
    assert_eq!(alpha(&tag, tag.w - 1, tag.h - 1), 0);
    let mid = alpha(&tag, tag.w - TAG_PAD_X / 2 - 1, tag.h / 2);
    assert!(mid > 0 && mid < 255, "배경 알파 {mid}");
    // 한글 이름표도 만들어진다.
    let k = render_tag(&t, "문서 › 초안", 0xd94f4f);
    assert!(k.w > t.measure("문서 › 초안").0);
}

#[test]
fn bubble_stays_inside_band() {
    let t = renderer();
    let lines = vec![
        "api-server › feat-login".to_string(),
        "상태: 작업 중".to_string(),
        "마지막 도구: Bash (cargo test)".to_string(),
    ];
    let (img, tail) = render_bubble(&t, &lines);
    let widest = lines.iter().map(|l| t.measure(l).0).max().unwrap();
    assert!(img.w > widest);
    assert!(img.h > 3 * t.measure("가").1);
    assert!(tail > 0 && (tail as u32) < img.w);
    // 꼬리는 이미지 맨 아래 줄에 있다.
    assert_eq!(alpha(&img, tail as u32, img.h - 1), 255);

    let band_w = 800;
    for pet_x in [780, 799, 795] {
        let (x, tail_x) = place_bubble(band_w, pet_x, img.w);
        assert!(x >= 0 && x as u32 + img.w <= band_w, "pet_x {pet_x}: x {x}");
        assert!(tail_x > x && tail_x < x + img.w as i32);
        assert!(
            (tail_x - pet_x).abs() <= 24,
            "꼬리 {tail_x}가 펫 {pet_x} 위가 아니다"
        );
    }
    // 왼쪽 끝도 같다.
    let (x, tail_x) = place_bubble(band_w, 10, img.w);
    assert_eq!(x, 0);
    assert!((tail_x - 10).abs() <= 24);
    // 가운데 펫은 말풍선 가운데가 펫 위다.
    let (x, tail_x) = place_bubble(band_w, 400, img.w);
    assert_eq!(tail_x, 400);
    assert!((x + img.w as i32 / 2 - 400).abs() <= 1);
    // 띠보다 넓은 말풍선은 왼쪽에 붙인다(패닉 없음).
    let (x, _) = place_bubble(50, 25, img.w);
    assert_eq!(x, 0);
}

#[test]
fn bubble_tail_can_move() {
    let t = renderer();
    let (mut img, tail) = render_bubble(&t, &["main".to_string()]);
    let bottom = img.h - 1;
    pet_render::tag::set_bubble_tail(&mut img, tail - 3);
    assert_eq!(alpha(&img, (tail - 3) as u32, bottom), 255);
    assert_eq!(alpha(&img, (tail + 1) as u32, bottom), 0);
}

#[test]
fn broken_font_is_error_not_panic() {
    assert!(TextRenderer::new(b"not a font", GALMURI11_PX).is_err());
}
