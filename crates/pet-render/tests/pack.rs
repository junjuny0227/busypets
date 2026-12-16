//! 계획 4 Task 1: 시트 메타데이터와 펫 팩 로딩. 저장소의 `assets/`를 직접 읽는다.

use std::fs;
use std::path::{Path, PathBuf};

use pet_render::{Anchor, PetAnim, load_effects, load_meta, load_pack};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// 펫 팩 폴더를 임시 폴더로 복사한다(PNG는 내용이 필요 없으므로 빈 파일로).
fn copy_pack(dst: &Path) {
    let src = assets().join("pets/slime");
    for entry in fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap();
        if path.extension().is_some_and(|e| e == "png") {
            fs::write(dst.join(name), b"").unwrap();
        } else {
            fs::copy(&path, dst.join(name)).unwrap();
        }
    }
}

#[test]
fn repo_assets_load() {
    let dir = assets().join("pets/slime");
    let pack = load_pack(&dir).expect("slime pack");
    assert_eq!(pack.id, "slime");
    assert_eq!(pack.name, "Slime");
    assert_eq!(pack.scale, 2);
    assert_eq!(pack.base_palette[0], 0x061412);
    assert_eq!(pack.agent_palettes.len(), 8);
    assert_eq!(pack.agent_palettes[1][4], 0x4796e6);
    // 메뉴바 점과 이름표 점의 색: 본체 단계(4, pet.toml).
    assert_eq!(pack.body_color(1), Some(0x4796e6));
    assert_eq!(pack.body_color(0), Some(0x47c752));
    assert_eq!(pack.body_color(8), None);

    assert_eq!(PetAnim::ALL.len(), 17);
    for anim in PetAnim::ALL {
        let (sheet, _effect) = pack.resolve(anim);
        assert!(
            sheet.color_png.is_file(),
            "{anim:?}: {}",
            sheet.color_png.display()
        );
    }
    assert_eq!(pack.sheets.len(), 17, "slime은 17개 상태 모두 시트가 있다");
    for (anim, sheet) in &pack.sheets {
        assert_eq!(sheet.color_png, dir.join(format!("{}.png", anim.name())));
        assert_eq!(sheet.glow_png.len(), 8, "{anim:?}");
        for (c, glow) in sheet.glow_png.iter().enumerate() {
            let expected = dir.join(format!("{}.glow.p{c}.png", anim.name()));
            assert_eq!(glow.as_deref(), Some(expected.as_path()), "{anim:?} p{c}");
            assert!(expected.is_file());
        }
        assert!(!sheet.meta.frames.is_empty());
    }
    // 시트가 모두 있으면 fallback을 쓰지 않는다.
    assert_eq!(pack.resolve(PetAnim::Thinking).1, None);
    assert_eq!(
        pack.fallback.get(&PetAnim::Thinking),
        Some(&(PetAnim::Idle, "think-bubble".to_string()))
    );

    // 계획 3이 더한 meta 필드와 시트마다 다른 frameSize·pivot·anchors.
    let s = |a| &pack.sheets[&a].meta;
    assert_eq!(s(PetAnim::Idle).size, (480, 480));
    assert_eq!(
        (s(PetAnim::Idle).frame_w, s(PetAnim::Idle).frame_h),
        (96, 80)
    );
    assert_eq!(s(PetAnim::Idle).pivot, (48, 72));
    assert_eq!(s(PetAnim::Idle).frames.len(), 30);
    assert_eq!(s(PetAnim::Idle).fps, 12);
    assert!(s(PetAnim::Idle).looped);
    assert!(!s(PetAnim::Exit).looped);
    assert_eq!(s(PetAnim::Enter).feet_frame, Some(12));
    assert_eq!(s(PetAnim::Exit).pop_frame, Some(15));
    assert_eq!(s(PetAnim::Idle).feet_frame, None);
    assert_eq!(s(PetAnim::Conducting).beat_frames, vec![0, 6, 12, 18]);
    assert_eq!(s(PetAnim::Mini).beat_frames, vec![0, 6, 12, 18]);
    assert_eq!(
        (s(PetAnim::Mini).frame_w, s(PetAnim::Mini).frame_h),
        (48, 44)
    );
    assert_eq!(s(PetAnim::Mini).pivot, (24, 38));
    assert_eq!(s(PetAnim::Mini).anchors.get("head"), Some(&(0, -17)));
    assert_eq!(s(PetAnim::Error).anchors.get("head"), Some(&(0, -23)));
    assert_eq!(s(PetAnim::Glare).anchors.get("head"), Some(&(0, -33)));
    assert_eq!(s(PetAnim::Walk).stride_px, Some(14));
    assert_eq!(s(PetAnim::Idle).stride_px, None);
    let r = s(PetAnim::Idle).frames[5];
    assert_eq!((r.x, r.y, r.w, r.h), (0, 80, 96, 80));

    let effects = load_effects(&assets().join("effects")).expect("effects");
    assert_eq!(effects.map.len(), 8);
    let (meta, png, anchor) = &effects.map["fight-cloud"];
    assert_eq!(*anchor, Anchor::Between);
    assert_eq!((meta.frame_w, meta.frame_h), (112, 72));
    assert_eq!(meta.pivot, (56, 68));
    assert_eq!(meta.fps, 24);
    assert!(png.is_file());
    assert_eq!(effects.map["poof"].2, Anchor::Feet);
    assert_eq!(effects.map["vein"].2, Anchor::Head);
    for (_, png, _) in effects.map.values() {
        assert!(png.is_file(), "{}", png.display());
    }
}

#[test]
fn missing_state_uses_fallback() {
    let tmp = tempfile::tempdir().unwrap();
    copy_pack(tmp.path());
    fs::remove_file(tmp.path().join("thinking.json")).unwrap();
    fs::remove_file(tmp.path().join("thinking.png")).unwrap();
    let pack = load_pack(tmp.path()).expect("pack without thinking");
    assert!(!pack.sheets.contains_key(&PetAnim::Thinking));
    let (sheet, effect) = pack.resolve(PetAnim::Thinking);
    assert_eq!(sheet.color_png, tmp.path().join("idle.png"));
    assert_eq!(effect, Some("think-bubble"));
}

#[test]
fn missing_glow_layer_is_none() {
    let tmp = tempfile::tempdir().unwrap();
    copy_pack(tmp.path());
    fs::remove_file(tmp.path().join("typing.glow.p3.png")).unwrap();
    let pack = load_pack(tmp.path()).expect("pack without one glow layer");
    let glow = &pack.sheets[&PetAnim::Typing].glow_png;
    assert_eq!(glow.len(), 8);
    assert_eq!(glow[3], None);
    assert!(glow[2].is_some() && glow[4].is_some());
}

#[test]
fn broken_json_is_error_not_panic() {
    let tmp = tempfile::tempdir().unwrap();
    copy_pack(tmp.path());
    fs::write(tmp.path().join("idle.json"), b"{\"frames\": [").unwrap();
    assert!(load_pack(tmp.path()).is_err());
    assert!(load_meta(&tmp.path().join("idle.json")).is_err());

    // 형식은 맞지만 필드가 빠진 JSON도 오류다.
    fs::write(
        tmp.path().join("walk.json"),
        b"{\"frames\": [], \"meta\": {}}",
    )
    .unwrap();
    assert!(load_meta(&tmp.path().join("walk.json")).is_err());

    // 깨진 pet.toml과 effects.toml도 오류다.
    fs::write(tmp.path().join("pet.toml"), b"id = [").unwrap();
    assert!(load_pack(tmp.path()).is_err());
    let fx = tempfile::tempdir().unwrap();
    fs::write(fx.path().join("effects.toml"), b"[effects.poof]\nsheet = 3").unwrap();
    assert!(load_effects(fx.path()).is_err());
    assert!(load_effects(&tmp.path().join("nowhere")).is_err());
}
