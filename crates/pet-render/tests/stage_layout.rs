//! 계획 4 Task 4: 무대 배치와 이동. 저장소의 `assets/pets/slime`과 `assets/effects`를 직접 읽는다.

use std::path::{Path, PathBuf};

use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{PetState, SessionInfo};
use pet_core::view::{SessionView, Snapshot};
use pet_core::warning::ConflictView;
use pet_render::stage::{
    AnimSet, IDLE_EVENT_MIN_MS, MIN_PET_GAP_PT, PET_W_PX, Sprite, Stage, WANDER_PT, free_spot,
};
use pet_render::{PetAnim, load_effects, load_pack};

const STEP_MS: u64 = 10;
/// enter(49프레임, 30fps) 1.63초가 끝나고 첫 산책(8초 이후) 전.
const SETTLE_MS: u64 = 2_000;

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn anims() -> AnimSet {
    let pack = load_pack(&assets().join("pets/slime")).unwrap();
    let effects = load_effects(&assets().join("effects")).unwrap();
    AnimSet::new(&pack, &effects)
}

fn stage(band_w: u32) -> Stage {
    Stage::new(band_w, 200, 2, anims())
}

fn key(id: &str) -> SessionKey {
    SessionKey {
        agent: AgentId::Claude,
        id: id.to_string(),
    }
}

fn view(id: &str, state: PetState) -> SessionView {
    tagged(id, state, id)
}

fn tagged(id: &str, state: PetState, tag: &str) -> SessionView {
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
        tag: tag.to_string(),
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

/// `from`부터 `to`까지 `STEP_MS`마다 step한다. 매 step 뒤 `check`를 부른다.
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

fn pet_w() -> f64 {
    (PET_W_PX * 2) as f64
}

#[test]
fn new_pets_take_free_spots_and_never_push_others() {
    // 정해진 자리가 없다(2026-12-17 사용자 결정): 새 펫은 세션 키 순으로 가장 넓은 빈틈 가운데에 들어선다.
    let ids = ["a", "b", "c"];
    let mut st = stage(1200);
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        0,
    );
    st.step(0);
    run(&mut st, 0, SETTLE_MS, |_, _| {});
    let sp = st.sprites();
    for (id, want) in [("a", 600.0), ("b", 300.0), ("c", 900.0)] {
        let x = sprite(&sp, id).x;
        assert!((x - want).abs() < 1e-6, "{id}: {x} != {want}");
    }

    // 순서를 섞은 snapshot에도 같은 자리.
    let mut other = stage(1200);
    other.update(
        &snap(
            ["c", "a", "b"]
                .iter()
                .map(|i| view(i, PetState::Idle))
                .collect(),
            vec![],
        ),
        0,
    );
    other.step(0);
    run(&mut other, 0, SETTLE_MS, |_, _| {});
    let sp2 = other.sprites();
    for id in ids {
        assert_eq!(sprite(&sp, id).x, sprite(&sp2, id).x);
    }
    // 같은 무대에 섞인 순서로 다시 주어도 자리가 바뀌지 않는다.
    st.update(
        &snap(
            ["b", "c", "a"]
                .iter()
                .map(|i| view(i, PetState::Idle))
                .collect(),
            vec![],
        ),
        SETTLE_MS,
    );
    st.step(SETTLE_MS + STEP_MS);
    let sp3 = st.sprites();
    for id in ids {
        assert_eq!(sprite(&sp, id).x, sprite(&sp3, id).x);
    }

    // 넷째 펫: 틈(0–300, 300–600, …)이 모두 같으면 왼쪽 틈 가운데. 있던 펫은 밀려나지 않는다(첫 산책 8초 전까지
    // 제자리).
    let mut views: Vec<SessionView> = ids.iter().map(|i| view(i, PetState::Idle)).collect();
    views.push(view("d", PetState::Idle));
    st.update(&snap(views, vec![]), SETTLE_MS + STEP_MS);
    run(&mut st, SETTLE_MS + STEP_MS, 7_000, |st, _| {
        let sp4 = st.sprites();
        for id in ids {
            assert_eq!(sprite(&sp4, id).x, sprite(&sp, id).x, "{id}가 밀렸다");
        }
        assert!((sprite(&sp4, "d").x - 150.0).abs() < 1e-6);
    });
}

#[test]
fn free_spot_is_the_middle_of_the_widest_gap() {
    assert_eq!(free_spot(&[], 800.0, 40.0), 400.0);
    assert_eq!(free_spot(&[400.0], 800.0, 40.0), 200.0);
    assert_eq!(free_spot(&[200.0, 400.0], 800.0, 40.0), 600.0);
    // 끝 틈이 가장 넓어도 띠 안쪽(반폭)으로 맞춘다.
    assert_eq!(free_spot(&[30.0, 40.0], 100.0, 40.0), 60.0);
    // 띠가 펫보다 좁으면 가운데.
    assert_eq!(free_spot(&[10.0], 50.0, 40.0), 25.0);
}

#[test]
fn new_session_enters_and_ended_exits() {
    let mut st = stage(800);
    st.update(&snap(vec![view("a", PetState::Idle)], vec![]), 1_000);
    st.step(1_000);
    let sp = st.sprites();
    assert_eq!(sp.len(), 1);
    assert_eq!(sp[0].anim, PetAnim::Enter);
    assert_eq!(sp[0].frame, 0);
    let now = run(&mut st, 1_000, 1_000 + SETTLE_MS, |_, _| {});
    assert_eq!(st.sprites()[0].anim, PetAnim::Idle);

    // 끝난 세션: exit, pop_frame(15)부터 poof를 feet 자리에, 끝나면 사라진다.
    st.update(&snap(vec![], vec![]), now);
    st.step(now);
    let sp = st.sprites();
    assert_eq!(sp[0].anim, PetAnim::Exit);
    assert!(sp[0].overlays.is_empty(), "pop 전에는 poof가 없다");
    assert!(sp[0].tag.is_none(), "나가는 펫은 이름표가 없다");
    let pop_ms = 15 * 1000 / 30;
    let mut saw_poof = false;
    run(&mut st, now, now + 3_000, |st, t| {
        if let Some(s) = st.sprites().first()
            && let Some(p) = s.overlays.iter().find(|o| o.0 == "poof")
        {
            assert!(t - now >= pop_ms, "poof가 pop_frame보다 먼저 나왔다");
            assert_eq!((p.2, p.3), (s.x, s.y), "poof는 feet 자리");
            saw_poof = true;
        }
    });
    assert!(saw_poof);
    assert!(st.sprites().is_empty());
    assert_eq!(st.next_wake_ms(), None);
}

#[test]
fn invisible_session_is_not_staged() {
    let mut st = stage(800);
    let mut v = view("a", PetState::Idle);
    v.info.visible = false;
    st.update(&snap(vec![v, view("b", PetState::Idle)], vec![]), 0);
    st.step(0);
    let sp = st.sprites();
    assert_eq!(sp.len(), 1);
    assert_eq!(sp[0].key, key("b"));
}

#[test]
fn waiting_pet_walks_toward_cursor_within_band() {
    // 띠 오른쪽 끝 펫: 커서가 띠 밖(폭 + 100)이면 띠 안 끝에서 멈춘다.
    let band = 900u32;
    let ids = ["a", "b", "c"];
    let mut st = stage(band);
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        0,
    );
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.set_cursor_x(Some(band as i32 + 100));
    st.update(
        &snap(
            vec![
                view("a", PetState::Idle),
                view("b", PetState::Idle),
                view("c", PetState::Waiting),
            ],
            vec![],
        ),
        now,
    );
    run(&mut st, now, now + 15_000, |_, _| {});
    let c = sprite(&st.sprites(), "c").clone();
    assert!(
        c.x <= band as f64 - pet_w() / 2.0 + 1e-6,
        "띠 밖으로 나갔다: {}",
        c.x
    );
    assert!(c.x > 820.0, "띠 끝까지 가지 않았다: {}", c.x);
    assert_eq!(c.anim, PetAnim::Waiting, "멈추면 waiting");

    // 가운데 펫(a 450, 왼쪽 b 225, 오른쪽 c 675)이 기다리면 가는 길의 오른쪽 펫과 겹치지 않고 그 옆에서 멈춘다.
    let mut st = stage(band);
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        0,
    );
    let mut now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.set_cursor_x(Some(band as i32 + 100));
    st.update(
        &snap(
            vec![
                view("a", PetState::Waiting),
                view("b", PetState::Idle),
                view("c", PetState::Idle),
            ],
            vec![],
        ),
        now,
    );
    let mut walked = false;
    now = run(&mut st, now, now + 6_000, |st, _| {
        let sp = st.sprites();
        let (a, b, c) = (sprite(&sp, "a"), sprite(&sp, "b"), sprite(&sp, "c"));
        assert!(
            c.x - a.x >= pet_w() + MIN_PET_GAP_PT - 1e-6,
            "겹침: a {} c {}",
            a.x,
            c.x
        );
        assert!(a.x - b.x >= pet_w() + MIN_PET_GAP_PT - 1e-6);
        if a.anim == PetAnim::Walk {
            walked = true;
            assert!(
                a.overlays.iter().any(|o| o.0 == "exclaim"),
                "걷는 동안 exclaim"
            );
        }
    });
    assert!(walked);
    let sp = st.sprites();
    let (a, c) = (sprite(&sp, "a"), sprite(&sp, "c"));
    assert!((c.x - a.x - (pet_w() + MIN_PET_GAP_PT)).abs() < 1e-6);
    assert_eq!(a.anim, PetAnim::Waiting);
    assert!(!a.flip, "오른쪽으로 걸었다");

    // 대기가 끝나면 그 자리에 머문다(정해진 자리가 없다, 2026-12-17 사용자 결정). 다음 산책은 8초 뒤부터다.
    let stopped = a.x;
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        now,
    );
    run(&mut st, now, now + 7_000, |st, _| {
        assert_eq!(sprite(&st.sprites(), "a").x, stopped, "돌아가지 않는다");
    });
}

#[test]
fn conflict_pair_meets_in_middle_facing_each_other() {
    // 자리: a 600, b 300, c 900. a와 c가 둘의 가운데(750)에서 만난다.
    let ids = ["a", "b", "c"];
    let mut st = stage(1200);
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        0,
    );
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    let (xa, xc) = (600.0, 900.0);
    st.update(
        &snap(
            vec![
                view("a", PetState::Conflict { level: 1 }),
                view("b", PetState::Idle),
                view("c", PetState::Conflict { level: 1 }),
            ],
            vec![conflict("a", "c", 1)],
        ),
        now,
    );
    run(&mut st, now, now + 10_000, |_, _| {});
    let sp = st.sprites();
    let (a, c) = (sprite(&sp, "a"), sprite(&sp, "c"));
    assert!(((a.x + c.x) / 2.0 - (xa + xc) / 2.0).abs() < 1e-6);
    assert!(a.x < c.x && c.x - a.x < xc - xa, "가까이 왔다");
    assert!(!a.flip, "왼쪽 펫은 오른쪽을 본다");
    assert!(c.flip, "오른쪽 펫은 왼쪽을 본다");
    assert_eq!(a.anim, PetAnim::Glare);
    assert_eq!(c.anim, PetAnim::Glare);
    assert!(
        (sprite(&sp, "b").x - 300.0).abs() <= WANDER_PT + 1e-6,
        "b는 자리 근처"
    );

    // 한 펫이 여러 충돌에 걸리면 가장 높은 단계의 상대에게만 간다.
    let mut st = stage(1200);
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        0,
    );
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.update(
        &snap(
            vec![
                view("a", PetState::Conflict { level: 2 }),
                view("b", PetState::Conflict { level: 1 }),
                view("c", PetState::Conflict { level: 2 }),
            ],
            vec![conflict("a", "b", 1), conflict("a", "c", 2)],
        ),
        now,
    );
    run(&mut st, now, now + 10_000, |_, _| {});
    let sp = st.sprites();
    let (a, b, c) = (sprite(&sp, "a"), sprite(&sp, "b"), sprite(&sp, "c"));
    assert!(((a.x + c.x) / 2.0 - 750.0).abs() < 1e-6, "a는 c에게 간다");
    assert!((b.x - 300.0).abs() < 1e-6, "b는 선 자리에 남는다");
    assert_eq!((a.anim, c.anim), (PetAnim::Fight, PetAnim::Fight));
    assert!(!a.flip && c.flip);
}

/// 정해진 자리가 없어 충돌한 두 펫 사이에 다른 펫이 서 있을 수 있다: 쌍은 그 펫을 지나쳐 가운데에서 만난다.
#[test]
fn conflict_pair_meets_past_a_pet_in_between() {
    // a 600(가운데), b 300, c 900. b와 c가 a 자리(600)에서 만난다.
    let ids = ["a", "b", "c"];
    let mut st = stage(1200);
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Typing)).collect(),
            vec![],
        ),
        0,
    );
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.update(
        &snap(
            vec![
                view("a", PetState::Typing),
                view("b", PetState::Conflict { level: 3 }),
                view("c", PetState::Conflict { level: 3 }),
            ],
            vec![conflict("b", "c", 3)],
        ),
        now,
    );
    run(&mut st, now, now + 10_000, |_, _| {});
    let sp = st.sprites();
    let (a, b, c) = (sprite(&sp, "a"), sprite(&sp, "b"), sprite(&sp, "c"));
    assert!(((b.x + c.x) / 2.0 - 600.0).abs() < 1e-6, "{} {}", b.x, c.x);
    assert!((c.x - b.x - 56.0 * 2.0).abs() < 1e-6);
    assert_eq!((b.anim, c.anim), (PetAnim::Shocked, PetAnim::Shocked));
    assert_eq!(a.x, 600.0, "사이의 펫은 밀리지 않는다");
}

#[test]
fn conflict_resolution_stays_where_the_scene_was() {
    // a 600, b 300: 2단계 장면은 가운데 450에서 88pt(44px × 2) 떨어져 선다.
    let ids = ["a", "b"];
    let mut st = stage(1200);
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        0,
    );
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.update(
        &snap(
            ids.iter()
                .map(|i| view(i, PetState::Conflict { level: 2 }))
                .collect(),
            vec![conflict("a", "b", 2)],
        ),
        now,
    );
    let now = run(&mut st, now, now + 10_000, |_, _| {});
    let sp = st.sprites();
    let (a, b) = (sprite(&sp, "a").x, sprite(&sp, "b").x);
    assert!(
        (a - 494.0).abs() < 1e-6 && (b - 406.0).abs() < 1e-6,
        "{a} {b}"
    );
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        now,
    );
    // 장면이 끝나도 돌아가지 않는다(다음 산책은 8초 뒤부터).
    run(&mut st, now, now + 7_000, |st, _| {
        let sp = st.sprites();
        assert_eq!((sprite(&sp, "a").x, sprite(&sp, "b").x), (a, b));
    });
    let sp = st.sprites();
    assert_eq!(sprite(&sp, "a").anim, PetAnim::Idle);
    assert!(sprite(&sp, "a").overlays.is_empty());
}

/// 산책(2026-12-17 사용자 결정): Idle 펫은 띠 안에서, 서로 겹치지 않게, 지금 자리에서 가까운 곳으로 가끔 걷는다.
/// 산책과 idle-hop 사이는 6–15초이고, 무대 난수는 세션 키로 시드해 같은 입력이면 같은 길을 걷는다.
#[test]
fn idle_pets_wander_inside_band_with_gaps_and_deterministically() {
    let band = 800u32;
    let ids = ["a", "b", "c", "d"];
    let trace = || {
        let mut st = stage(band);
        st.update(
            &snap(
                ids.iter().map(|i| view(i, PetState::Idle)).collect(),
                vec![],
            ),
            0,
        );
        let mut path: Vec<Vec<f64>> = Vec::new();
        // 펫마다 마지막으로 선 자리, 마지막 산책을 시작한 시각, 걷는 중인지.
        let mut rest: Vec<f64> = vec![f64::NAN; ids.len()];
        let mut started: Vec<Option<u64>> = vec![None; ids.len()];
        let mut was_walking = vec![false; ids.len()];
        let mut walks = vec![0; ids.len()];
        run(&mut st, 0, 180_000, |st, t| {
            let sp = st.sprites();
            let xs: Vec<f64> = ids.iter().map(|i| sprite(&sp, i).x).collect();
            for (n, x) in xs.iter().enumerate() {
                assert!(
                    *x >= pet_w() / 2.0 - 1e-6 && *x <= band as f64 - pet_w() / 2.0 + 1e-6,
                    "띠 밖: {x}"
                );
                for y in &xs[n + 1..] {
                    assert!(
                        (x - y).abs() >= pet_w() + MIN_PET_GAP_PT - 1e-6,
                        "겹침 {x} {y} at {t}"
                    );
                }
                let walking = sprite(&sp, ids[n]).anim == PetAnim::Walk;
                if walking && !was_walking[n] {
                    // 산책 사이는 Idle 행동 최소 간격 이상이다(지금보다 자주 깨우지 않는다).
                    if let Some(s0) = started[n] {
                        assert!(t - s0 >= IDLE_EVENT_MIN_MS, "{t} {s0}");
                    }
                    started[n] = Some(t);
                }
                if !walking && was_walking[n] {
                    // 한 번 산책은 가까운 곳까지다.
                    assert!(
                        (x - rest[n]).abs() <= WANDER_PT + 1e-6,
                        "{} -> {x}",
                        rest[n]
                    );
                    walks[n] += 1;
                }
                if !walking {
                    rest[n] = *x;
                }
                was_walking[n] = walking;
            }
            path.push(xs);
        });
        (path, walks)
    };
    let (p1, walks) = trace();
    assert!(
        walks.iter().all(|w| *w >= 1),
        "모두 한 번은 걸었다 {walks:?}"
    );
    let (p2, _) = trace();
    assert_eq!(p1, p2, "같은 입력이면 같은 길");
}

/// 놓은 Idle 펫은 내려앉은 자리에 머물다가 거기서 산책을 이어 간다(옛 자리로 걸어 돌아가지 않는다).
#[test]
fn dropped_idle_pet_stays_and_wanders_from_there() {
    let mut st = stage(1200);
    st.update(&snap(vec![view("a", PetState::Idle)], vec![]), 0);
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    let start = sprite(&st.sprites(), "a").clone();
    assert!((start.x - 600.0).abs() < 1e-6);
    st.grab(&key("a"), (start.x, start.y - 10.0), now);
    st.drag_to(&key("a"), (1000.0, start.y - 70.0));
    st.release(&key("a"), now);
    let now = run(&mut st, now, now + 1_000, |_, _| {});
    let landed = sprite(&st.sprites(), "a").x;
    assert!((landed - 1000.0).abs() < 1e-6);
    let mut rests = vec![landed];
    run(&mut st, now, now + 120_000, |st, _| {
        let s = sprite(&st.sprites(), "a").clone();
        if s.anim != PetAnim::Walk && (s.x - rests[rests.len() - 1]).abs() > 1e-9 {
            rests.push(s.x);
        }
    });
    assert!(rests.len() >= 3, "산책을 이어 간다 {rests:?}");
    for w in rests.windows(2) {
        assert!((w[1] - w[0]).abs() <= WANDER_PT + 1e-6, "{rests:?}");
    }
    // 첫 산책은 놓은 자리에서 시작하고 옛 자리(600)로 가지 않는다.
    assert!((rests[1] - 600.0).abs() > (landed - 600.0).abs() - WANDER_PT - 1e-6);
}

/// Galmuri11 12px 이름표와 비슷한 폭(영문 8px, 그 밖 12px, 여백·점 17px, 높이 16px).
fn galmuri_like(s: &str) -> (u32, u32) {
    let w: u32 = s.chars().map(|c| if c.is_ascii() { 8 } else { 12 }).sum();
    (w + 17, 16)
}

fn tag_rects(st: &Stage, measure: fn(&str) -> (u32, u32)) -> Vec<(f64, f64, f64, f64)> {
    st.sprites()
        .iter()
        .filter_map(|s| s.tag.as_ref())
        .map(|(text, cx, bottom)| {
            let (w, h) = measure(text);
            let (w, h) = ((w * 2) as f64, (h * 2) as f64);
            (cx - w / 2.0, bottom - h, cx + w / 2.0, *bottom)
        })
        .collect()
}

fn assert_no_overlap(rects: &[(f64, f64, f64, f64)], band_w: f64) {
    for (i, r) in rects.iter().enumerate() {
        assert!(
            r.0 >= -1e-6 && r.2 <= band_w + 1e-6 && r.1 >= -1e-6,
            "띠 밖: {r:?}"
        );
        for q in &rects[i + 1..] {
            let overlap = r.0 < q.2 && q.0 < r.2 && r.1 < q.3 && q.1 < r.3;
            assert!(!overlap, "이름표가 겹친다: {r:?} {q:?}");
        }
    }
}

#[test]
fn many_pets_fit_without_tag_overlap() {
    for (band, n) in [(1512u32, 7usize), (1512, 12), (800, 12), (800, 20)] {
        let mut st = stage(band);
        st.set_tag_measure(galmuri_like);
        let views: Vec<SessionView> = (0..n)
            .map(|i| {
                let id = format!("s{i:02}");
                // 20자 이름표
                let tag = format!("repo-{i:02} › feat-login");
                assert_eq!(tag.chars().count(), 20);
                tagged(&id, PetState::Idle, &tag)
            })
            .collect();
        st.update(&snap(views, vec![]), 0);
        run(&mut st, 0, SETTLE_MS, |st, _| {
            assert_no_overlap(&tag_rects(st, galmuri_like), band as f64);
        });
        let sp = st.sprites();
        assert!(
            sp.iter().all(|s| s.tag.is_some()),
            "{band}/{n}: 이름표가 빠졌다"
        );
        let mut rows: Vec<i64> = sp
            .iter()
            .map(|s| s.tag.as_ref().unwrap().2.round() as i64)
            .collect();
        rows.sort();
        rows.dedup();
        assert!(rows.len() <= 3, "최대 3줄: {rows:?}");
        if n == 7 {
            assert!(
                sp.iter().all(|s| !s.tag.as_ref().unwrap().0.ends_with('…')),
                "여유 있는 띠에서는 자르지 않는다"
            );
        }
        if n == 20 {
            assert!(
                sp.iter().any(|s| s.tag.as_ref().unwrap().0.ends_with('…')),
                "3줄로 모자라면 말줄임"
            );
        }
    }
}

#[test]
fn name_tags_can_be_turned_off() {
    let mut st = stage(800);
    st.update(&snap(vec![view("a", PetState::Idle)], vec![]), 0);
    run(&mut st, 0, SETTLE_MS, |_, _| {});
    assert!(st.sprites()[0].tag.is_some());
    st.set_name_tags(false);
    assert!(st.sprites()[0].tag.is_none());
}

#[test]
fn pet_and_text_scales_are_separate() {
    // 펫 배율은 발 자리와 펫 폭, 글자 배율은 이름표 줄 높이를 정한다(2026-12-16 사용자 결정).
    let band_h = 300.0;
    for (pet, text) in [(1u32, 3u32), (3, 1), (2, 2)] {
        let mut st = Stage::new(1512, band_h as u32, 2, anims());
        st.set_tag_measure(galmuri_like);
        st.set_scales(pet, text);
        let views: Vec<SessionView> = (0..12)
            .map(|i| {
                tagged(
                    &format!("s{i:02}"),
                    PetState::Idle,
                    &format!("repo-{i:02} › feat-login"),
                )
            })
            .collect();
        st.update(&snap(views, vec![]), 0);
        run(&mut st, 0, SETTLE_MS, |_, _| {});
        let sp = st.sprites();
        // idle 발 아래 8px.
        assert!(
            (sp[0].y - (band_h - 8.0 * pet as f64)).abs() < 1e-6,
            "pet {pet}"
        );
        let mut rows: Vec<f64> = sp
            .iter()
            .filter_map(|s| s.tag.as_ref())
            .map(|t| t.2)
            .collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup();
        // 가장 낮은 줄은 머리(31px) 위 4pt, 줄 사이는 이름표 높이(16px × 글자 배율) + 4pt.
        let base = band_h - (8.0 + 31.0) * pet as f64 - 4.0;
        assert!(
            (rows[rows.len() - 1] - base).abs() < 1e-6,
            "pet {pet} text {text}: {rows:?}"
        );
        assert!(rows.len() >= 2, "{rows:?}");
        let step = rows[rows.len() - 1] - rows[rows.len() - 2];
        assert!(
            (step - (16.0 * text as f64 + 4.0)).abs() < 1e-6,
            "pet {pet} text {text}: {rows:?}"
        );
    }
}

#[test]
fn walk_speed_matches_stride() {
    let mut st = stage(2000);
    st.update(&snap(vec![view("a", PetState::Idle)], vec![]), 0);
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.set_cursor_x(Some(1900));
    st.update(&snap(vec![view("a", PetState::Waiting)], vec![]), now);
    let now = run(&mut st, now, now + 200, |_, _| {});
    let x0 = st.sprites()[0].x;
    assert_eq!(st.sprites()[0].anim, PetAnim::Walk);
    // walk 한 주기: 18프레임 / 24fps = 750ms
    run(&mut st, now, now + 750, |_, _| {});
    let moved = st.sprites()[0].x - x0;
    assert!((moved - 14.0 * 2.0).abs() < 1e-6, "한 주기 이동 {moved}");
}

#[test]
fn resize_keeps_pets_inside_band() {
    let mut st = stage(1512);
    st.set_tag_measure(galmuri_like);
    let views: Vec<SessionView> = (0..6)
        .map(|i| tagged(&format!("s{i}"), PetState::Idle, "api-server › feat-login"))
        .collect();
    st.update(&snap(views, vec![]), 0);
    let now = run(&mut st, 0, SETTLE_MS, |_, _| {});
    st.resize(600, 200);
    let check = |st: &Stage| {
        for s in st.sprites() {
            assert!(
                s.x >= pet_w() / 2.0 && s.x <= 600.0 - pet_w() / 2.0,
                "펫이 띠 밖: {}",
                s.x
            );
        }
        assert_no_overlap(&tag_rects(st, galmuri_like), 600.0);
    };
    check(&st);
    run(&mut st, now, now + 5_000, |st, _| check(st));
}

/// 자세마다 머리 높이(`anchors.head`)가 다른 팩의 무대.
fn stage_with_heads(band_w: u32, band_h: u32, heads: &[(PetAnim, i32)]) -> Stage {
    let mut pack = load_pack(&assets().join("pets/slime")).unwrap();
    for (anim, y) in heads {
        let sheet = pack.sheets.get_mut(anim).unwrap();
        sheet.meta.anchors.insert("head".into(), (0, *y));
    }
    let effects = load_effects(&assets().join("effects")).unwrap();
    let mut st = Stage::new(band_w, band_h, 2, AnimSet::new(&pack, &effects));
    st.set_tag_measure(galmuri_like);
    st
}

fn tag_bottom(st: &Stage, id: &str) -> f64 {
    let sprites = st.sprites();
    let sp = sprites.iter().find(|s| s.key == key(id)).unwrap();
    sp.tag.as_ref().unwrap().2
}

#[test]
fn name_tag_follows_the_height_of_the_pose() {
    let mut st = stage_with_heads(1512, 300, &[(PetAnim::Idle, -31), (PetAnim::Typing, -50)]);
    st.update(&snap(vec![view("a", PetState::Idle)], vec![]), 0);
    let t = run(&mut st, 0, SETTLE_MS, |_, _| {});
    let idle = tag_bottom(&st, "a");
    st.update(&snap(vec![view("a", PetState::Typing)], vec![]), t);
    run(&mut st, t, t + 100, |_, _| {});
    // 19px 더 큰 자세, 2배율.
    assert_eq!(idle - tag_bottom(&st, "a"), 38.0);
}

#[test]
fn name_tag_does_not_sink_below_the_idle_height() {
    let mut st = stage_with_heads(1512, 300, &[(PetAnim::Idle, -31), (PetAnim::Error, -19)]);
    st.update(&snap(vec![view("a", PetState::Idle)], vec![]), 0);
    let t = run(&mut st, 0, SETTLE_MS, |_, _| {});
    let idle = tag_bottom(&st, "a");
    st.update(&snap(vec![view("a", PetState::Error)], vec![]), t);
    run(&mut st, t, t + 100, |_, _| {});
    assert_eq!(st.sprites()[0].anim, PetAnim::Error);
    assert_eq!(tag_bottom(&st, "a"), idle);
}

#[test]
fn tags_of_different_heights_do_not_overlap() {
    for (band, n) in [(1512u32, 7usize), (1512, 12), (800, 20)] {
        let heads = [(PetAnim::Idle, -31), (PetAnim::Typing, -50)];
        let mut st = stage_with_heads(band, 300, &heads);
        let views: Vec<SessionView> = (0..n)
            .map(|i| {
                let state = [PetState::Idle, PetState::Typing][i % 2];
                tagged(
                    &format!("s{i:02}"),
                    state,
                    &format!("repo-{i:02} › feat-login"),
                )
            })
            .collect();
        st.update(&snap(views, vec![]), 0);
        run(&mut st, 0, SETTLE_MS, |st, _| {
            assert_no_overlap(&tag_rects(st, galmuri_like), band as f64);
        });
        assert!(st.sprites().iter().all(|s| s.tag.is_some()), "{band}/{n}");
    }
}
