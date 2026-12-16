//! 계획 4 Task 4: 무대 배치와 이동. 저장소의 `assets/pets/slime`과 `assets/effects`를 직접 읽는다.

use std::path::{Path, PathBuf};

use pet_core::event::{AgentId, SessionKey};
use pet_core::session::{PetState, SessionInfo};
use pet_core::view::{SessionView, Snapshot};
use pet_core::warning::ConflictView;
use pet_render::stage::{AnimSet, MIN_PET_GAP_PT, PET_W_PX, Sprite, Stage};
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
fn pets_spread_evenly_and_stably() {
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
    for (id, want) in [("a", 200.0), ("b", 600.0), ("c", 1000.0)] {
        let x = sprite(&sp, id).x;
        assert!((x - want).abs() < 1.0, "{id}: {x} != {want}");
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

    // 가운데 펫이 기다리면 가는 길의 오른쪽 펫과 겹치지 않고 그 옆에서 멈춘다.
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
                view("a", PetState::Idle),
                view("b", PetState::Waiting),
                view("c", PetState::Idle),
            ],
            vec![],
        ),
        now,
    );
    let mut walked = false;
    now = run(&mut st, now, now + 15_000, |st, _| {
        let sp = st.sprites();
        let (a, b, c) = (sprite(&sp, "a"), sprite(&sp, "b"), sprite(&sp, "c"));
        assert!(
            c.x - b.x >= pet_w() + MIN_PET_GAP_PT - 1e-6,
            "겹침: b {} c {}",
            b.x,
            c.x
        );
        assert!(b.x - a.x >= pet_w() + MIN_PET_GAP_PT - 1e-6);
        if b.anim == PetAnim::Walk {
            walked = true;
            assert!(
                b.overlays.iter().any(|o| o.0 == "exclaim"),
                "걷는 동안 exclaim"
            );
        }
    });
    assert!(walked);
    let sp = st.sprites();
    let (b, c) = (sprite(&sp, "b"), sprite(&sp, "c"));
    assert!((c.x - b.x - (pet_w() + MIN_PET_GAP_PT)).abs() < 1e-6);
    assert_eq!(b.anim, PetAnim::Waiting);
    assert!(!b.flip, "오른쪽으로 걸었다");

    // 대기가 끝나면 기본 자리로 돌아간다.
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        now,
    );
    run(&mut st, now, now + 10_000, |_, _| {});
    assert!((sprite(&st.sprites(), "b").x - 450.0).abs() < 1e-6);
}

#[test]
fn conflict_pair_meets_in_middle_facing_each_other() {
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
    let (ha, hb) = (200.0, 600.0);
    st.update(
        &snap(
            vec![
                view("a", PetState::Conflict { level: 1 }),
                view("b", PetState::Conflict { level: 1 }),
                view("c", PetState::Idle),
            ],
            vec![conflict("a", "b", 1)],
        ),
        now,
    );
    run(&mut st, now, now + 10_000, |_, _| {});
    let sp = st.sprites();
    let (a, b) = (sprite(&sp, "a"), sprite(&sp, "b"));
    assert!(((a.x + b.x) / 2.0 - (ha + hb) / 2.0).abs() < 1e-6);
    assert!(a.x < b.x && b.x - a.x < hb - ha, "가까이 왔다");
    assert!(!a.flip, "왼쪽 펫은 오른쪽을 본다");
    assert!(b.flip, "오른쪽 펫은 왼쪽을 본다");
    assert_eq!(a.anim, PetAnim::Glare);
    assert_eq!(b.anim, PetAnim::Glare);
    assert!(
        (sprite(&sp, "c").x - 1000.0).abs() <= 40.0 + 1e-6,
        "c는 자리 근처"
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
                view("a", PetState::Conflict { level: 1 }),
                view("b", PetState::Conflict { level: 2 }),
                view("c", PetState::Conflict { level: 2 }),
            ],
            vec![conflict("a", "b", 1), conflict("b", "c", 2)],
        ),
        now,
    );
    run(&mut st, now, now + 10_000, |_, _| {});
    let sp = st.sprites();
    let (a, b, c) = (sprite(&sp, "a"), sprite(&sp, "b"), sprite(&sp, "c"));
    assert!(((b.x + c.x) / 2.0 - 800.0).abs() < 1e-6, "b는 c에게 간다");
    assert!((a.x - 200.0).abs() < 1e-6, "a는 자리에 남는다");
    assert_eq!((b.anim, c.anim), (PetAnim::Fight, PetAnim::Fight));
    assert!(!b.flip && c.flip);
}

#[test]
fn conflict_resolution_returns_home() {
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
    assert!((sprite(&st.sprites(), "a").x - 300.0).abs() > 50.0);
    st.update(
        &snap(
            ids.iter().map(|i| view(i, PetState::Idle)).collect(),
            vec![],
        ),
        now,
    );
    run(&mut st, now, now + 10_000, |_, _| {});
    let sp = st.sprites();
    assert!((sprite(&sp, "a").x - 300.0).abs() < 1e-6);
    assert!((sprite(&sp, "b").x - 900.0).abs() < 1e-6);
    assert_eq!(sprite(&sp, "a").anim, PetAnim::Idle);
    assert!(sprite(&sp, "a").overlays.is_empty());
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
