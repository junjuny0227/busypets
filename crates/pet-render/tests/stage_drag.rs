//! 펫 끌어 옮기기(2026-12-16 사용자 결정): 잡고 끌면 따라오고, 놓으면 그 자리에서 바닥으로 떨어진 뒤 그 x에서
//! 평소대로 지낸다. 무대(`Stage`)의 순수 로직만 본다. 저장소의 `assets/pets/slime`과 `assets/effects`를 읽는다.

use std::path::{Path, PathBuf};

use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{PetState, SessionInfo};
use pet_core::view::{SessionView, Snapshot};
use pet_render::stage::{
    AnimSet, CALM_FPS, HELD_ANIM, Sprite, Stage, fall_ms, fall_y, gravity_pt_ms2, next_boundary,
};
use pet_render::{PetAnim, load_effects, load_pack};

/// 30fps 한 프레임.
const FRAME_MS: u64 = 33;
/// enter가 끝나고 첫 산책(8초 이후) 전.
const SETTLE_MS: u64 = 2_000;
const BAND_W: u32 = 800;
const BAND_H: u32 = 212;
const SCALE: u32 = 2;

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn stage() -> Stage {
    let pack = load_pack(&assets().join("pets/slime")).unwrap();
    let effects = load_effects(&assets().join("effects")).unwrap();
    Stage::new(BAND_W, BAND_H, SCALE, AnimSet::new(&pack, &effects))
}

fn key(id: &str) -> SessionKey {
    SessionKey {
        agent: AgentId::Claude,
        id: id.to_string(),
    }
}

fn view(id: &str, state: PetState) -> SessionView {
    SessionView {
        info: SessionInfo {
            key: key(id),
            cwd: PathBuf::from("/Users/dev/repo"),
            state,
            color: 0,
            subagents: 0,
            last_command: None,
            last_tool: None,
            waiting_since_ms: None,
            visible: true,
            last_event_ms: 0,
            window: None,
            done_since_ms: None,
        },
        tag: id.to_string(),
        repo: None,
        branch: None,
    }
}

fn snap(sessions: Vec<SessionView>) -> Snapshot {
    Snapshot {
        sessions,
        conflicts: vec![],
    }
}

fn sprite(st: &Stage, id: &str) -> Sprite {
    st.sprites().into_iter().find(|s| s.key == key(id)).unwrap()
}

/// 펫 하나(Idle)가 들어와 자리에 선 무대와 그 시각.
fn settled(state: PetState) -> (Stage, u64) {
    let mut st = stage();
    st.update(&snap(vec![view("a", state)]), 0);
    let mut now = 0;
    while now < SETTLE_MS {
        now += 10;
        st.step(now);
    }
    (st, now)
}

#[test]
fn fall_is_pure_gravity_and_bounded() {
    let g = gravity_pt_ms2(SCALE);
    assert!(g > 0.0);
    // 출발점에서 정지 상태로 떨어지고, 바닥을 넘지 않는다.
    assert_eq!(fall_y(50.0, 180.0, 0, g), 50.0);
    let mut last = 50.0;
    for t in (0..2_000).step_by(10) {
        let y = fall_y(50.0, 180.0, t, g);
        assert!(y >= last && y <= 180.0, "t={t}: {y}");
        last = y;
    }
    // 떨어지는 시간: 그 시간이면 바닥, 1ms 전에는 아직 공중.
    let ms = fall_ms(130.0, g);
    assert_eq!(fall_y(50.0, 180.0, ms, g), 180.0);
    assert!(fall_y(50.0, 180.0, ms - 1, g) < 180.0);
    assert_eq!(fall_ms(0.0, g), 0);
    // 띠 전체 높이에서 떨어져도 0.5초 안에 닿는다(배율이 커도 같은 시간: 중력이 배율에 비례).
    for s in 1..=3 {
        let h = BAND_H as f64 / 2.0 * s as f64;
        assert!(fall_ms(h, gravity_pt_ms2(s)) <= 500, "scale {s}");
    }
}

#[test]
fn held_pet_follows_cursor_with_grip_offset() {
    let (mut st, now) = settled(PetState::Idle);
    let rest = sprite(&st, "a");
    let grip = (rest.x + 3.0, rest.y - 20.0);
    assert!(st.grab(&key("a"), grip, now));
    st.drag_to(&key("a"), (rest.x - 100.0 + 3.0, rest.y - 60.0 - 20.0));
    st.step(now + FRAME_MS);
    let sp = sprite(&st, "a");
    assert_eq!(sp.anim, HELD_ANIM);
    assert!((sp.x - (rest.x - 100.0)).abs() < 1e-9, "{}", sp.x);
    assert!((sp.y - (rest.y - 60.0)).abs() < 1e-9, "{}", sp.y);
    // 잡고 있는 동안은 걷지도 떨어지지도 않는다.
    st.step(now + 3_000);
    let still = sprite(&st, "a");
    assert_eq!((still.x, still.y), (sp.x, sp.y));
    // 이름표가 펫을 따라 올라간다. 잡힌 모습은 idle보다 길어 그만큼 더 위다.
    let pack = load_pack(&assets().join("pets/slime")).unwrap();
    let head = |a| pack.resolve(a).0.meta.anchors["head"].1 as f64;
    let taller = (head(PetAnim::Idle) - head(HELD_ANIM)) * SCALE as f64;
    assert!(taller > 0.0);
    let rest_tag = rest.tag.clone().expect("이름표");
    let tag = still.tag.clone().expect("잡힌 펫도 이름표");
    assert!((tag.1 - still.x).abs() < 1e-9);
    assert!(
        (tag.2 - (rest_tag.2 - 60.0 - taller)).abs() < 1e-9,
        "{tag:?} vs {rest_tag:?}"
    );
    // 띠 밖으로 끌어도 띠 안에 남는다: 바닥 아래로, 띠 옆으로, 이름표가 잘릴 만큼 위로 나가지 않는다.
    st.drag_to(&key("a"), (-500.0, 900.0));
    st.step(now + 3_100);
    let low = sprite(&st, "a");
    assert!(
        (low.y - rest.y).abs() < 1e-9,
        "바닥 아래로 가지 않는다: {}",
        low.y
    );
    assert!(low.x > 0.0 && low.x < BAND_W as f64);
    st.drag_to(&key("a"), (5_000.0, -5_000.0));
    st.step(now + 3_200);
    let high = sprite(&st, "a");
    assert!(high.x < BAND_W as f64);
    let (_, _, tag_bottom) = high.tag.clone().unwrap();
    assert!(tag_bottom > 0.0 && high.y > 0.0 && high.y < rest.y);
}

#[test]
fn release_falls_to_floor_in_bounded_frames_and_stays_at_that_x() {
    let (mut st, now) = settled(PetState::Typing);
    let rest = sprite(&st, "a");
    assert!(st.grab(&key("a"), (rest.x, rest.y - 10.0), now));
    // 옆으로, 위로 끌어 놓는다.
    let drop_x = rest.x + 150.0;
    st.drag_to(&key("a"), (drop_x, rest.y - 10.0 - 120.0));
    st.step(now + FRAME_MS);
    let lifted = sprite(&st, "a").y;
    st.release(&key("a"), now + FRAME_MS);
    let g = gravity_pt_ms2(SCALE);
    let bound = fall_ms(rest.y - lifted, g).div_ceil(FRAME_MS) + 1;

    let mut t = now + FRAME_MS;
    let mut last_y = lifted;
    let mut frames = 0;
    loop {
        t += FRAME_MS;
        frames += 1;
        st.step(t);
        let sp = sprite(&st, "a");
        assert!(sp.y >= last_y, "떨어지는 동안 위로 가지 않는다");
        // 떨어지는 동안 x는 놓은 자리 그대로다.
        assert!((sp.x - drop_x).abs() < 1e-9 || sp.y == rest.y);
        last_y = sp.y;
        if sp.y == rest.y && sp.anim != HELD_ANIM {
            break;
        }
        assert!(frames <= bound, "{bound}프레임 안에 바닥에 닿는다");
    }
    // 내려앉은 뒤에도 놓은 x에 머문다(정해진 자리가 없다, 2026-12-17 사용자 결정). Typing은 걷지 않는다.
    for k in 1..=100 {
        st.step(t + k * 100);
        let sp = sprite(&st, "a");
        assert_eq!(sp.x, drop_x, "돌아가지 않는다");
        assert_eq!(sp.anim, PetAnim::Typing);
    }
}

/// 화면 어디로든 끌기(2026-12-17 사용자 결정): 표시 계층이 준 높이만큼 띠 위로 올릴 수 있고, 높은 곳에서 놓아도
/// 같은 중력으로 바닥까지 떨어져 그 x에 선다.
#[test]
fn lift_room_allows_dragging_above_band_and_drop_falls_to_floor() {
    let (mut st, now) = settled(PetState::Idle);
    let rest = sprite(&st, "a");
    // 기본(0)은 띠 안: 띠 위 끝보다 위로 가지 않는다.
    assert!(st.grab(&key("a"), (rest.x, rest.y - 10.0), now));
    st.drag_to(&key("a"), (rest.x, -400.0));
    st.step(now + FRAME_MS);
    let capped = sprite(&st, "a");
    assert!(capped.y > 0.0, "{}", capped.y);
    // 화면 높이만큼 올릴 수 있으면 커서를 따라 띠 위(음수 y)까지 간다.
    let room = 700.0;
    st.set_lift_room(room);
    st.drag_to(&key("a"), (rest.x + 200.0, -400.0 - 10.0));
    st.step(now + 2 * FRAME_MS);
    let high = sprite(&st, "a");
    assert_eq!(high.anim, HELD_ANIM);
    assert!((high.y - (-400.0)).abs() < 1e-9, "{}", high.y);
    assert!(st.aloft());
    // 그래도 이름표 위 끝은 화면 위 끝(띠 위 끝 - room) 아래다.
    st.drag_to(&key("a"), (rest.x + 200.0, -5_000.0));
    st.step(now + 3 * FRAME_MS);
    let top = sprite(&st, "a");
    let (text, _, tag_bottom) = top.tag.clone().expect("이름표");
    assert!(!text.is_empty());
    assert!(tag_bottom - 32.0 >= -room - 1e-9, "{tag_bottom}");
    assert!(top.y < -room + 200.0);
    // 놓으면 바닥까지 떨어지고(정해진 프레임 안), x는 그대로다.
    let drop_x = top.x;
    let t0 = now + 3 * FRAME_MS;
    st.release(&key("a"), t0);
    let bound = fall_ms(rest.y - top.y, gravity_pt_ms2(SCALE)).div_ceil(FRAME_MS) + 1;
    let mut t = t0;
    let mut last = top.y;
    for frame in 1.. {
        t += FRAME_MS;
        st.step(t);
        let sp = sprite(&st, "a");
        assert!(sp.y >= last);
        assert_eq!(sp.x, drop_x);
        last = sp.y;
        if !st.aloft() {
            assert_eq!(sp.y, rest.y);
            assert_eq!(sp.anim, PetAnim::Idle);
            break;
        }
        assert!(frame <= bound, "{bound}프레임 안에 바닥");
    }
    // 화면 위 끝에서도 1초 안에 닿는다.
    assert!(t - t0 <= 1_000, "{}", t - t0);
}

/// 잡힌 모습은 `held`다. `held` 시트가 없는 팩(예전 사용자 팩)은 idle 시트로 그리고 이펙트를 얹지 않는다.
#[test]
fn held_falls_back_to_idle_without_a_held_sheet() {
    let src = assets().join("pets/slime");
    let tmp = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("held.") {
            continue;
        }
        if name.ends_with(".png") {
            std::fs::write(tmp.path().join(&name), b"").unwrap();
        } else {
            std::fs::copy(&path, tmp.path().join(&name)).unwrap();
        }
    }
    let toml = std::fs::read_to_string(tmp.path().join("pet.toml")).unwrap();
    let toml: String = toml
        .lines()
        .filter(|l| !l.trim_start().starts_with("held"))
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(tmp.path().join("pet.toml"), toml).unwrap();
    let pack = load_pack(tmp.path()).unwrap();
    let effects = load_effects(&assets().join("effects")).unwrap();
    let anims = AnimSet::new(&pack, &effects);
    assert_eq!(anims.sheet(PetAnim::Held), anims.sheet(PetAnim::Idle));
    assert_eq!(anims.fallback_effect(PetAnim::Held), None);

    let mut st = Stage::new(BAND_W, BAND_H, SCALE, anims);
    st.update(&snap(vec![view("a", PetState::Idle)]), 0);
    let mut now = 0;
    while now < SETTLE_MS {
        now += 10;
        st.step(now);
    }
    let rest = sprite(&st, "a");
    assert!(st.grab(&key("a"), (rest.x, rest.y - 10.0), now));
    st.drag_to(&key("a"), (rest.x, rest.y - 60.0));
    st.step(now + FRAME_MS);
    let sp = sprite(&st, "a");
    assert_eq!(sp.anim, HELD_ANIM);
    assert_eq!(HELD_ANIM, PetAnim::Held);
    assert!(sp.overlays.is_empty(), "{:?}", sp.overlays);
}

#[test]
fn landing_stops_fast_frames() {
    let (mut st, now) = settled(PetState::Idle);
    let rest = sprite(&st, "a");
    // 제자리에서 들어 올렸다 놓는다(옆으로 걷지 않는다).
    st.grab(&key("a"), (rest.x, rest.y - 10.0), now);
    st.drag_to(&key("a"), (rest.x, rest.y - 90.0));
    st.release(&key("a"), now);
    st.step(now);
    // 떨어지는 동안은 30fps로 깨운다.
    let w = st.next_wake_ms().unwrap();
    assert!(w - now <= FRAME_MS + 1, "{}", w - now);
    let mut t = now;
    for _ in 0..40 {
        t += FRAME_MS;
        st.step(t);
    }
    let sp = sprite(&st, "a");
    assert_eq!((sp.x, sp.y), (rest.x, rest.y));
    assert_ne!(sp.anim, HELD_ANIM);
    // 내려앉으면 Idle과 같은 12fps로 돌아간다.
    assert_eq!(st.next_wake_ms(), Some(next_boundary(t, CALM_FPS)));
}

#[test]
fn grab_ignores_missing_and_leaving_pets_and_drag_needs_a_grab() {
    let (mut st, now) = settled(PetState::Idle);
    let rest = sprite(&st, "a");
    assert!(!st.grab(&key("nope"), (0.0, 0.0), now));
    // 잡지 않은 펫은 끌어도, 놓아도 그대로다.
    st.drag_to(&key("a"), (10.0, 10.0));
    st.release(&key("a"), now);
    st.step(now + FRAME_MS);
    let sp = sprite(&st, "a");
    assert_eq!((sp.x, sp.y), (rest.x, rest.y));
    // 들고 있는 펫의 세션이 끝나면 그 자리에서 떨어지며 나간다.
    st.grab(&key("a"), (rest.x, rest.y), now + FRAME_MS);
    st.drag_to(&key("a"), (rest.x, rest.y - 80.0));
    st.update(&snap(vec![]), now + 2 * FRAME_MS);
    st.step(now + 2 * FRAME_MS);
    assert!(!st.grab(&key("a"), (rest.x, rest.y), now + 2 * FRAME_MS));
    st.step(now + 4 * FRAME_MS);
    let leaving = sprite(&st, "a");
    assert!(
        leaving.y > rest.y - 80.0,
        "끝난 펫은 떨어진다: {}",
        leaving.y
    );
}
