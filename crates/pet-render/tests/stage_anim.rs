//! 계획 4 Task 5: 상태별 연출과 프레임 시간. 저장소의 `assets/pets/slime`과 `assets/effects`를 직접 읽는다.

use std::path::{Path, PathBuf};

use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{PetState, SessionInfo};
use pet_core::view::{SessionView, Snapshot};
use pet_core::warning::ConflictView;
use pet_render::stage::{AnimSet, HELD_DONE_FPS, Sprite, Stage};
use pet_render::{PetAnim, load_effects, load_pack};

const STEP_MS: u64 = 10;
const SETTLE_MS: u64 = 2_000;

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn anims() -> AnimSet {
    let pack = load_pack(&assets().join("pets/slime")).unwrap();
    let effects = load_effects(&assets().join("effects")).unwrap();
    AnimSet::new(&pack, &effects)
}

fn stage() -> Stage {
    Stage::new(1200, 200, 2, anims())
}

fn key(id: &str) -> SessionKey {
    SessionKey {
        agent: AgentId::Codex,
        id: id.to_string(),
    }
}

fn view(id: &str, state: PetState) -> SessionView {
    SessionView {
        info: SessionInfo {
            key: key(id),
            cwd: PathBuf::from("/Users/dev/repo"),
            state,
            color: 1,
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

fn snap(sessions: Vec<SessionView>, conflicts: Vec<ConflictView>) -> Snapshot {
    Snapshot {
        sessions,
        conflicts,
    }
}

fn conflict(a: &str, b: &str, level: u8) -> ConflictView {
    ConflictView {
        a: key(a),
        b: key(b),
        file: "src/lib.rs".to_string(),
        function: None,
        level,
        warned_at_ms: None,
    }
}

fn run(stage: &mut Stage, from: u64, to: u64, mut check: impl FnMut(&Stage, u64)) -> u64 {
    let mut now = from;
    while now < to {
        now = (now + STEP_MS).min(to);
        stage.step(now);
        check(stage, now);
    }
    now
}

fn sprite<'a>(sprites: &'a [Sprite], id: &str) -> &'a Sprite {
    sprites.iter().find(|s| s.key == key(id)).unwrap()
}

fn effects(s: &Sprite) -> Vec<&str> {
    s.overlays.iter().map(|o| o.0.as_str()).collect()
}

/// 펫 하나를 그 상태로 두고 자리 잡을 때까지 돌린 무대.
fn settled(state: PetState) -> (Stage, u64) {
    let mut st = stage();
    st.update(&snap(vec![view("a", PetState::Idle)], vec![]), 0);
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.update(&snap(vec![view("a", state)], vec![]), now);
    let now = run(&mut st, now, now + 300, |_, _| {});
    (st, now)
}

/// 두 펫을 그 단계로 충돌시키고 장면이 시작될 때까지 돌린 무대.
fn scene(level: u8) -> (Stage, u64) {
    let mut st = stage();
    st.update(
        &snap(
            vec![view("a", PetState::Idle), view("b", PetState::Idle)],
            vec![],
        ),
        0,
    );
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.update(
        &snap(
            vec![
                view("a", PetState::Conflict { level }),
                view("b", PetState::Conflict { level }),
            ],
            vec![conflict("a", "b", level)],
        ),
        now,
    );
    let now = run(&mut st, now, now + 15_000, |_, _| {});
    (st, now)
}

#[test]
fn state_to_animation_table() {
    let rows: [(PetState, PetAnim, &[&str]); 8] = [
        (PetState::Idle, PetAnim::Idle, &[]),
        (PetState::Thinking, PetAnim::Thinking, &[]),
        (PetState::Typing, PetAnim::Typing, &[]),
        (PetState::Building, PetAnim::Building, &[]),
        (PetState::Juggling, PetAnim::Juggling, &[]),
        (PetState::Conducting { n: 2 }, PetAnim::Conducting, &[]),
        (PetState::Waiting, PetAnim::Waiting, &[]),
        (PetState::Error, PetAnim::Error, &[]),
    ];
    for (state, anim, fx) in rows {
        let (st, _) = settled(state);
        let s = st.sprites()[0].clone();
        assert_eq!(s.anim, anim, "{state:?}");
        assert_eq!(effects(&s), fx, "{state:?}");
        assert_eq!(s.color, 1);
    }
    // Waiting 이동 중: walk + exclaim
    let (mut st, now) = settled(PetState::Waiting);
    st.set_cursor_x(Some(1100));
    st.step(now + 100);
    let s = st.sprites()[0].clone();
    assert_eq!(s.anim, PetAnim::Walk);
    assert_eq!(effects(&s), ["exclaim"]);
    // Conflict 1: glare 시트에 화난 표시가 있어 vein을 얹지 않는다(Task 7 화면 확인).
    let (st, _) = scene(1);
    let sp = st.sprites();
    assert_eq!(sprite(&sp, "a").anim, PetAnim::Glare);
    assert_eq!(sprite(&sp, "b").anim, PetAnim::Glare);
    assert!(sp.iter().all(|s| effects(s).is_empty()), "{sp:?}");
    // Conflict 2·3
    for (level, anim, fx) in [
        (2, PetAnim::Fight, "fight-cloud"),
        (3, PetAnim::Shocked, "lightning"),
    ] {
        let (st, _) = scene(level);
        let sp = st.sprites();
        assert_eq!(sprite(&sp, "a").anim, anim);
        assert_eq!(sprite(&sp, "b").anim, anim);
        let all: Vec<&str> = sp.iter().flat_map(effects).collect();
        assert!(all.contains(&fx), "level {level}: {all:?}");
    }
}

#[test]
fn conducting_caps_minis_at_4() {
    let (st, _) = settled(PetState::Conducting { n: 7 });
    let s = st.sprites()[0].clone();
    assert_eq!(s.minis, 4);
    assert_eq!(s.mini_xs.len(), 4);
    // 첫 mini는 지휘자 pivot에서 +30px(배율 2면 60pt) 이상 떨어진다.
    assert!(s.mini_xs[0] - s.x >= 60.0, "{:?}", s.mini_xs);
    assert!(s.mini_xs.windows(2).all(|w| w[1] > w[0]));
    // mini는 conducting과 같은 박자 프레임.
    assert_eq!(s.mini_frame, s.frame);

    let (st, _) = settled(PetState::Conducting { n: 2 });
    assert_eq!(st.sprites()[0].minis, 2);
}

#[test]
fn minis_flip_with_conductor() {
    // 오른쪽으로 갔다가 왼쪽으로 걸어 집에 돌아온 지휘자는 뒤집힌 채이고, mini도 왼쪽(뒤집힌 쪽)에 선다.
    let (mut st, now) = settled(PetState::Waiting);
    st.set_cursor_x(Some(1100));
    let now = run(&mut st, now, now + 20_000, |_, _| {});
    assert!(!st.sprites()[0].flip);
    st.update(
        &snap(vec![view("a", PetState::Conducting { n: 3 })], vec![]),
        now,
    );
    run(&mut st, now, now + 20_000, |_, _| {});
    let s = st.sprites()[0].clone();
    assert_eq!(s.anim, PetAnim::Conducting);
    assert!(s.flip);
    assert_eq!(s.minis, 3);
    assert!(s.x - s.mini_xs[0] >= 60.0, "{} {:?}", s.x, s.mini_xs);
    assert!(s.mini_xs.windows(2).all(|w| w[1] < w[0]));
}

#[test]
fn done_plays_once_then_idle() {
    let (mut st, _) = settled(PetState::Idle);
    let t0 = 10_000;
    st.update(&snap(vec![view("a", PetState::Done)], vec![]), t0);
    st.step(t0);
    assert_eq!(st.sprites()[0].anim, PetAnim::Done);
    assert_eq!(st.sprites()[0].frame, 0);
    // done: 31프레임 / 30fps = 1033.3ms
    st.step(t0 + 1_000);
    assert_eq!(st.sprites()[0].anim, PetAnim::Done);
    assert_eq!(st.sprites()[0].frame, 30);
    st.step(t0 + 1_040);
    let s = st.sprites()[0].clone();
    assert_eq!(s.anim, PetAnim::Idle, "끝나면 idle");
    assert_eq!(s.frame, 0, "idle 프레임 0으로 이어진다");
    // 상태가 Done으로 남아 있어도 다시 재생하지 않는다. 확인 전이라 반짝임을 얹는다(스펙 6.3 "완료 확인").
    st.update(&snap(vec![view("a", PetState::Done)], vec![]), t0 + 2_000);
    run(&mut st, t0 + 1_040, t0 + 4_000, |st, _| {
        let s = st.sprites()[0].clone();
        assert_eq!(s.anim, PetAnim::Idle);
        assert_eq!(effects(&s), ["sparkle"]);
    });
    // 확인하면(Idle) 반짝임이 없다.
    st.update(&snap(vec![view("a", PetState::Idle)], vec![]), t0 + 4_000);
    st.step(t0 + 4_010);
    assert!(effects(&st.sprites()[0]).is_empty());
}

/// 확인 전 완료(done 한 번 뒤): idle + 반짝임. 반짝임은 낮은 fps로 돌아 Idle보다 자주 깨우지 않는다.
#[test]
fn held_done_uses_low_wake_rate() {
    let (mut st, now) = settled(PetState::Idle);
    st.update(&snap(vec![view("a", PetState::Done)], vec![]), now);
    let now = run(&mut st, now, now + 1_100, |_, _| {});
    let s = st.sprites()[0].clone();
    assert_eq!(s.anim, PetAnim::Idle);
    assert_eq!(effects(&s), ["sparkle"]);
    assert_eq!(
        st.next_wake_ms(),
        Some(boundary(now, 12)),
        "Idle과 같은 12fps"
    );
    // 반짝임 프레임은 낮은 fps(HELD_DONE_FPS)로 바뀐다: 12fps로 깨워도 대부분 같은 프레임이다.
    let mut frames = Vec::new();
    run(&mut st, now, now + 4_000, |st, _| {
        let f = st.sprites()[0].overlays[0].1;
        if frames.last() != Some(&f) {
            frames.push(f);
        }
    });
    let per_s = frames.len() as f64 / 4.0;
    assert!(per_s <= HELD_DONE_FPS as f64 + 1.0, "{per_s}/s {frames:?}");
    assert!(frames.len() >= 4, "반짝임이 움직인다 {frames:?}");
}

#[test]
fn done_while_walking_plays_in_place_then_goes_home() {
    let (mut st, now) = settled(PetState::Waiting);
    st.set_cursor_x(Some(1100));
    let now = run(&mut st, now, now + 3_000, |_, _| {});
    assert_eq!(st.sprites()[0].anim, PetAnim::Walk);
    let x = st.sprites()[0].x;
    st.update(&snap(vec![view("a", PetState::Done)], vec![]), now);
    st.step(now + STEP_MS);
    let s = st.sprites()[0].clone();
    assert_eq!((s.anim, s.frame), (PetAnim::Done, 0), "멈추고 바로 done");
    assert!((s.x - x).abs() < 1.0);
    let now = run(&mut st, now + STEP_MS, now + 1_000, |st, _| {
        assert_eq!(st.sprites()[0].anim, PetAnim::Done);
    });
    run(&mut st, now, now + 20_000, |_, _| {});
    assert!((st.sprites()[0].x - 600.0).abs() < 1e-6, "끝나면 집으로");
}

#[test]
fn enter_ends_at_idle_frame_0() {
    let mut st = stage();
    st.update(&snap(vec![view("a", PetState::Idle)], vec![]), 0);
    st.step(0);
    // enter: 49프레임 / 30fps = 1633.3ms, feet_frame 12 전에는 이름표가 없다.
    assert!(st.sprites()[0].tag.is_none());
    st.step(12 * 1000 / 30 + 1);
    assert!(st.sprites()[0].tag.is_some());
    st.step(1_634);
    let s = st.sprites()[0].clone();
    assert_eq!((s.anim, s.frame), (PetAnim::Idle, 0));
}

#[test]
fn conflict_level_2_has_cloud_between_pair() {
    let (st, _) = scene(2);
    let sp = st.sprites();
    let (a, b) = (sprite(&sp, "a"), sprite(&sp, "b"));
    let cloud: Vec<_> = sp
        .iter()
        .flat_map(|s| s.overlays.iter())
        .filter(|o| o.0 == "fight-cloud")
        .collect();
    assert_eq!(cloud.len(), 1, "구름은 하나");
    assert!((cloud[0].2 - (a.x + b.x) / 2.0).abs() < 1e-6);
    assert_eq!(cloud[0].3, a.y);
}

#[test]
fn shocked_and_lightning_start_together() {
    let mut st = stage();
    st.update(
        &snap(
            vec![view("a", PetState::Idle), view("b", PetState::Idle)],
            vec![],
        ),
        0,
    );
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.update(
        &snap(
            vec![
                view("a", PetState::Conflict { level: 3 }),
                view("b", PetState::Conflict { level: 3 }),
            ],
            vec![conflict("a", "b", 3)],
        ),
        now,
    );
    let mut started = None;
    run(&mut st, now, now + 15_000, |st, t| {
        let sp = st.sprites();
        let a = sprite(&sp, "a");
        if a.anim == PetAnim::Shocked && started.is_none() {
            started = Some(t);
            let b = sprite(&sp, "b");
            let bolt = sp
                .iter()
                .flat_map(|s| s.overlays.iter())
                .find(|o| o.0 == "lightning")
                .expect("lightning");
            assert_eq!((a.frame, b.frame, bolt.1), (0, 0, 0), "같은 시각 프레임 0");
        }
        if let Some(t0) = started {
            // shocked 24fps, lightning 30fps: 같은 시각부터의 경과로 고른다.
            let bolt = sp
                .iter()
                .flat_map(|s| s.overlays.iter())
                .find(|o| o.0 == "lightning")
                .unwrap();
            let el = t - t0;
            assert_eq!(a.frame as u64, (el * 24 / 1000) % 36);
            assert_eq!(bolt.1 as u64, (el * 30 / 1000) % 45);
        }
    });
    assert!(started.is_some());
}

fn boundary(now: u64, fps: u64) -> u64 {
    let k = now * fps / 1000 + 1;
    (k * 1000).div_ceil(fps)
}

#[test]
fn idle_only_wakes_at_12fps() {
    let (st, now) = settled(PetState::Idle);
    let wake = st.next_wake_ms().unwrap();
    assert_eq!(wake, boundary(now, 12));
    assert!(wake > now && wake - now <= 84);
}

#[test]
fn moving_wakes_at_30fps() {
    let (mut st, now) = settled(PetState::Waiting);
    st.set_cursor_x(Some(1100));
    assert_eq!(st.next_wake_ms(), Some(boundary(now, 30)), "걷기 시작 전");
    st.step(now + 50);
    assert_eq!(st.next_wake_ms(), Some(boundary(now + 50, 30)));
    // 24fps 시트(error)도 30fps로 깨운다.
    let (st, now) = settled(PetState::Error);
    assert_eq!(st.next_wake_ms(), Some(boundary(now, 30)));
}

#[test]
fn back_to_12fps_after_moving() {
    let (mut st, now) = settled(PetState::Waiting);
    st.set_cursor_x(Some(1100));
    let now = run(&mut st, now, now + 20_000, |_, _| {});
    assert_eq!(st.sprites()[0].anim, PetAnim::Waiting);
    assert_eq!(st.next_wake_ms(), Some(boundary(now, 12)));
}

#[test]
fn no_pets_never_wakes() {
    let st = stage();
    assert_eq!(st.next_wake_ms(), None);
    let mut st = stage();
    st.update(&snap(vec![], vec![]), 5);
    st.step(10);
    assert_eq!(st.next_wake_ms(), None);
}

#[test]
fn hidden_never_wakes() {
    let (mut st, now) = settled(PetState::Waiting);
    st.set_cursor_x(Some(1100));
    st.set_hidden(true);
    assert_eq!(st.next_wake_ms(), None);
    assert!(st.sprites().is_empty());
    st.set_hidden(false);
    assert_eq!(st.next_wake_ms(), Some(boundary(now, 30)));
}
