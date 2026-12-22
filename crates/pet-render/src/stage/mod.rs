//! 무대: 펫 배치·이동·이름표(계획 4 Task 4)와 상태별 연출·프레임 시간(Task 5).
//!
//! 좌표는 띠 왼쪽 위 원점, y는 아래로 커지는 pt다. 펫 위치는 pivot(발) 자리이고 맞추기 전 값이다
//! (표시 계층이 `snap_to_pixel`·`frame_origin`으로 맞춘다). 시각은 `now_ms` 인자로만 받는다.

pub mod anim;
pub mod layout;
pub mod motion;

use std::collections::{BTreeMap, HashMap};

use pet_core::event::SessionKey;
use pet_core::session::PetState;
use pet_core::view::Snapshot;

use crate::pack::{Anchor, PetAnim};
use crate::sheet::SheetMeta;

pub use anim::{
    AnimSet, CALM_FPS, MOTION_FPS, conflict_anim, conflict_effect, duration_ms, frame_at, frame_ms,
    next_boundary, state_anim,
};
pub use layout::{
    ELLIPSIS, MIN_PET_GAP_PT, PET_W_PX, TAG_GAP_PT, TAG_HEAD_GAP_PT, TAG_MAX_ROWS, TAG_ROW_GAP_PT,
    clamp_x, free_spot,
};
pub use motion::{
    GRAVITY_PX_S2, IDLE_EVENT_MAX_MS, IDLE_EVENT_MIN_MS, SCENE_GAP_PX, WANDER_MIN_PT, WANDER_PT,
    fall_ms, fall_y, gravity_pt_ms2, scene_gap_px, walk_speed,
};

use layout::{PlacedTag, TagMetrics, layout_tags};
use motion::{ARRIVE_EPS, Rng, allowed_target};

/// 잡혀 있거나 떨어지는 펫의 애니메이션(2026-12-17 사용자 결정: 매달려 늘어진 `held`). `held` 시트가 없는 팩은
/// idle로 그린다(`PetAnim::OPTIONAL`).
pub const HELD_ANIM: PetAnim = PetAnim::Held;

/// 확인 전 완료(done 한 번 뒤)에 idle 위로 얹는 이펙트(스펙 6.3 "완료 확인").
pub const HELD_DONE_FX: &str = "sparkle";
/// 확인 전 완료의 반짝임 fps. `CALM_FPS`보다 낮아 Idle보다 자주 깨우지 않는다.
pub const HELD_DONE_FPS: u32 = 6;
/// 확인 전 완료에 되풀이하는 반짝임 프레임(첫 번쩍임 뒤 흩어진 별들, 2초 한 바퀴). 시트가 짧으면 있는 만큼.
pub const HELD_DONE_FRAMES: std::ops::Range<usize> = 6..18;

/// Conducting에서 그리는 mini 최대 수.
pub const MAX_MINIS: u8 = 4;
/// 첫 mini의 지휘자 pivot에서의 거리(1배율 픽셀). conducting 팔·지휘봉이 +38까지 나간다(계획 3).
pub const MINI_FIRST_PX: u32 = 30;
/// mini 사이 거리(1배율 픽셀). 계획 3 `review.mjs --with-minis`의 값(확인용 추정).
pub const MINI_GAP_PX: u32 = 20;

/// 그릴 펫 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Sprite {
    pub key: SessionKey,
    /// 상태 애니메이션. 시트가 없으면 `PetPack::resolve(anim)`의 base 시트로 그리고 `frame`도 그 시트 기준이다
    /// (대체 이펙트는 `overlays`에 들어 있다).
    pub anim: PetAnim,
    pub frame: usize,
    /// pivot 자리(pt, 맞추기 전).
    pub x: f64,
    pub y: f64,
    /// 시트는 오른쪽을 보고 그렸다. true면 왼쪽을 본다(pivot 축으로 뒤집기).
    pub flip: bool,
    pub color: u8,
    /// (이펙트 이름, 프레임, 이펙트 pivot을 놓을 x, y). 위 순서대로 펫 위에 그린다.
    pub overlays: Vec<(String, usize, f64, f64)>,
    /// mini 수(Conducting, 최대 4).
    pub minis: u8,
    /// mini 시트의 프레임(conducting과 같은 박자).
    pub mini_frame: usize,
    /// mini마다의 pivot x(pt). y는 펫과 같고 뒤집기도 펫과 같다.
    pub mini_xs: Vec<f64>,
    /// (이름표 글자, 가운데 x, 아래 y). 이름표가 꺼져 있거나 자리가 없으면 None.
    pub tag: Option<(String, f64, f64)>,
    /// 이 펫이 멈춰 서서 `anim` 시트를 이 시각(ms)부터 재생하고 있고, 무대의 다음 일까지 자리·시트가 그대로다.
    /// 그동안의 프레임은 `frame_at(시트, now - loop_since)`다: 반복 시트는 돌고, 한 번 재생(idle-hop, done)은 마지막
    /// 프레임에 머문다. 표시 계층이 재생을 스스로 한다고 했을 때([`Stage::set_loops_offloaded`])만 채운다.
    /// 이펙트·mini가 있으면 None이다.
    pub loop_since: Option<u64>,
}

#[derive(Clone, Debug)]
struct Pet {
    color: u8,
    state: PetState,
    tag_text: String,
    x: f64,
    flip: bool,
    rng: Rng,
    /// enter 시작 시각(재생 중일 때만).
    enter_ms: Option<u64>,
    /// exit 시작 시각(끝난 세션).
    exit_ms: Option<u64>,
    /// 한 번 재생(done, idle-hop)과 시작 시각.
    oneshot: Option<(PetAnim, u64)>,
    /// Done이 되었고 done을 아직 재생하지 않았다.
    pending_done: bool,
    /// 멈춰 있을 때의 애니메이션과 시작 시각.
    calm: (PetAnim, u64),
    /// 걷기 시작 시각(걷는 중일 때만).
    walk_ms: Option<u64>,
    /// Idle 산책으로 가려는 x(pt). 닿거나 막혀 멈추면 지운다(그 뒤로는 선 자리에 머문다). 정해진 자리는 없다
    /// (2026-12-17 사용자 결정).
    goal: Option<f64>,
    next_idle_ms: u64,
    tag: Option<PlacedTag>,
    /// 사용자가 잡고 있거나 놓아서 떨어지는 중(바닥이 아닌 곳에 있다).
    air: Option<Air>,
}

/// 끌어 옮기는 펫(2026-12-16 사용자 결정). 잡으면 커서를 따라가고, 놓으면 그 자리에서 바닥으로 떨어진다.
#[derive(Clone, Copy, Debug)]
struct Air {
    /// 잡은 시각([`HELD_ANIM`]을 이 시각부터 재생한다).
    since: u64,
    /// 잡은 점 - pivot(pt). 끄는 동안 잡은 점이 커서 아래에 머문다.
    grip: (f64, f64),
    /// 잡고 있는 동안의 pivot y, 떨어지는 중이면 떨어지기 시작한 y.
    y: f64,
    /// 놓은 시각. None이면 아직 잡고 있다.
    fall: Option<u64>,
}

/// 충돌 장면 한 쌍. `left`가 왼쪽 펫이다.
#[derive(Clone, Debug)]
struct Pair {
    left: SessionKey,
    right: SessionKey,
    level: u8,
    /// 두 펫이 만나는 가운데 x. 짝지은 때의 두 펫 가운데이고 장면이 끝날 때까지 그대로다.
    meet: f64,
    /// 두 펫이 모두 멈춘 시각. 장면 애니메이션과 이펙트가 이 시각에 프레임 0부터 함께 시작한다.
    start: Option<u64>,
}

/// 이름표 크기 재기(1배율 픽셀, 이름표 이미지 전체). 앱은 `render_tag`와 같은 크기를 돌려주는 함수를 넣는다.
pub type TagMeasure = Box<dyn Fn(&str) -> (u32, u32)>;

/// 이름표 크기 기본 추정(Galmuri11 12px: 영문 8px, 그 밖 12px, 여백·점 17px, 높이 16px).
pub fn estimate_tag_size(s: &str) -> (u32, u32) {
    let w: u32 = s.chars().map(|c| if c.is_ascii() { 8 } else { 12 }).sum();
    (w + 17, 16)
}

/// 화면 아래 띠의 펫들.
pub struct Stage {
    band_w: f64,
    band_h: f64,
    /// 펫 배율(시트 1픽셀 = `scale`pt).
    scale: u32,
    /// 이름표 배율(이름표 이미지 1픽셀 = `text_scale`pt). 펫 배율과 따로다.
    text_scale: u32,
    anims: AnimSet,
    pets: BTreeMap<SessionKey, Pet>,
    pairs: Vec<Pair>,
    cursor_x: Option<i32>,
    hidden: bool,
    name_tags: bool,
    now: u64,
    last_step: Option<u64>,
    measure: TagMeasure,
    tag_cache: HashMap<String, TagMetrics>,
    /// 표시 계층이 멈춘 펫의 반복 시트를 스스로 돌린다([`Stage::set_loops_offloaded`]).
    loops_offloaded: bool,
    /// 지난 `step` 뒤 모든 펫이 반복만 돌았다(그동안 프레임마다 `step`하지 않았다).
    all_looping: bool,
    /// 잡은 펫을 띠 위 끝(y = 0)보다 더 올릴 수 있는 높이(pt). 표시 계층이 화면 높이로 준다([`Stage::set_lift_room`]).
    lift_room: f64,
}

impl Stage {
    /// 띠 크기(pt)와 펫 배율, 시트 메타데이터(`AnimSet::new(pack, effects)`). 이름표 배율은 펫 배율과 같게
    /// 시작한다([`Stage::set_scales`]로 바꾼다).
    pub fn new(band_w: u32, band_h: u32, scale: u32, anims: AnimSet) -> Stage {
        Stage {
            band_w: band_w as f64,
            band_h: band_h as f64,
            scale: scale.max(1),
            text_scale: scale.max(1),
            anims,
            pets: BTreeMap::new(),
            pairs: Vec::new(),
            cursor_x: None,
            hidden: false,
            name_tags: true,
            now: 0,
            last_step: None,
            measure: Box::new(estimate_tag_size),
            tag_cache: HashMap::new(),
            loops_offloaded: false,
            all_looping: false,
            lift_room: 0.0,
        }
    }

    /// 잡은 펫을 띠 위 끝보다 `room_pt`만큼 더 올릴 수 있게 한다(2026-12-17 사용자 결정: 화면 어디로든 끌기).
    /// 표시 계층은 끄는 동안 창을 그만큼 위로 키운다. 기본 0(띠 안).
    pub fn set_lift_room(&mut self, room_pt: f64) {
        self.lift_room = room_pt.max(0.0);
    }

    /// 잡혀 있거나 떨어지는 펫이 있다(표시 계층은 그동안 키운 창을 줄이지 않는다).
    pub fn aloft(&self) -> bool {
        self.pets.values().any(|p| p.air.is_some())
    }

    /// 표시 계층이 멈춘 펫의 시트 재생(반복, 한 번 재생)을 스스로(예: Core Animation) 하는지. 켜면 그런 펫의
    /// 스프라이트에 [`Sprite::loop_since`]가 붙고, 모든 펫이 그렇게 돌 때 [`Stage::next_wake_ms`]는 프레임마다가
    /// 아니라 다음 Idle 행동이나 한 번 재생이 끝나는 시각에만 깨운다. 그림은 같다(같은 프레임을 같은 시각에
    /// 보인다). 기본은 꺼짐이다.
    pub fn set_loops_offloaded(&mut self, on: bool) {
        self.loops_offloaded = on;
        self.all_looping = false;
    }

    /// 이름표 크기를 재는 함수(1배율 픽셀)를 바꾼다. 기본은 `estimate_tag_size`.
    pub fn set_tag_measure(&mut self, measure: impl Fn(&str) -> (u32, u32) + 'static) {
        self.measure = Box::new(measure);
        self.tag_cache.clear();
        self.layout_tags();
    }

    /// 화면 구성이 바뀌었을 때. 펫은 새 띠 안으로 바로 옮긴다.
    pub fn resize(&mut self, band_w: u32, band_h: u32) {
        self.band_w = band_w as f64;
        self.band_h = band_h as f64;
        let (w, half) = (self.band_w, self.half());
        for pet in self.pets.values_mut() {
            pet.x = clamp_x(pet.x, w, half);
        }
        self.layout_tags();
    }

    /// 펫 배율과 이름표 배율(메뉴의 펫 크기·글자 크기)을 바꾼다. 띠 높이는 표시 계층이 [`Stage::resize`]로
    /// 따로 준다. 펫은 새 폭으로 띠 안에 다시 놓는다.
    pub fn set_scales(&mut self, pet: u32, text: u32) {
        self.scale = pet.max(1);
        self.text_scale = text.max(1);
        let (w, h) = (self.band_w as u32, self.band_h as u32);
        self.resize(w, h);
    }

    /// 엔진 snapshot을 반영한다. 보이지 않는 세션(`visible == false`)은 올리지 않는다.
    pub fn update(&mut self, snap: &Snapshot, now_ms: u64) {
        let now = now_ms.max(self.now);
        self.now = now;
        let visible: BTreeMap<&SessionKey, _> = snap
            .sessions
            .iter()
            .filter(|s| s.info.visible)
            .map(|s| (&s.info.key, s))
            .collect();

        for (key, view) in &visible {
            let info = &view.info;
            let pet = self.pets.entry((*key).clone()).or_insert_with(|| {
                let mut rng = Rng::for_key(key);
                let next_idle_ms = now + rng.range(IDLE_EVENT_MIN_MS, IDLE_EVENT_MAX_MS);
                Pet {
                    color: info.color,
                    state: info.state,
                    tag_text: String::new(),
                    x: f64::NAN,
                    flip: false,
                    rng,
                    enter_ms: Some(now),
                    exit_ms: None,
                    oneshot: None,
                    pending_done: info.state == PetState::Done,
                    calm: (state_anim(info.state), now),
                    walk_ms: None,
                    goal: None,
                    next_idle_ms,
                    tag: None,
                    air: None,
                }
            });
            if pet.exit_ms.take().is_some() {
                // 나가던 세션이 돌아왔다: 다시 들어온다.
                pet.enter_ms = Some(now);
            }
            pet.color = info.color;
            pet.tag_text = view.tag.clone();
            if pet.state != info.state {
                let old = pet.state;
                pet.state = info.state;
                pet.pending_done = info.state == PetState::Done;
                pet.oneshot = None;
                if info.state == PetState::Idle {
                    pet.next_idle_ms = now + pet.rng.range(IDLE_EVENT_MIN_MS, IDLE_EVENT_MAX_MS);
                } else {
                    // Idle이 아닌 상태는 그 자리에 선다(산책 중이면 멈춘다).
                    pet.goal = None;
                }
                if state_anim(old) != state_anim(info.state) {
                    pet.calm = (state_anim(info.state), now);
                }
            }
        }
        for (key, pet) in &mut self.pets {
            if pet.exit_ms.is_none() && !visible.contains_key(key) {
                pet.exit_ms = Some(now);
                pet.enter_ms = None;
                pet.walk_ms = None;
                pet.oneshot = None;
                pet.pending_done = false;
                pet.tag = None;
                // 잡고 있던 펫의 세션이 끝나면 그 자리에서 떨어지며 나간다.
                if let Some(air) = &mut pet.air
                    && air.fall.is_none()
                {
                    air.fall = Some(now);
                }
            }
        }

        self.place_new();
        self.pair_up(snap);
        self.layout_tags();
    }

    /// 커서 x(띠 기준 pt). 띠 밖 값도 받는다(기다리는 펫은 띠 끝에서 멈춘다). None이면 기다리는 펫이 그 자리에 선다.
    pub fn set_cursor_x(&mut self, x: Option<i32>) {
        self.cursor_x = x;
    }

    /// 펫 숨기기·방해 금지. 숨기면 `sprites`가 비고 `next_wake_ms`가 None이다.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    /// 이름표 켜기/끄기.
    pub fn set_name_tags(&mut self, on: bool) {
        self.name_tags = on;
    }

    /// 펫을 잡는다(끌기 시작). `at`은 잡은 점(띠 기준 pt)이다. 그 펫이 없거나 나가는 중이면 false.
    /// 잡는 동안 걷기·idle-hop·done 재생은 멈추고(done은 내려앉은 뒤 재생) [`HELD_ANIM`]을 보인다.
    pub fn grab(&mut self, key: &SessionKey, at: (f64, f64), now_ms: u64) -> bool {
        let now = now_ms.max(self.now);
        let ground = self.ground_y();
        let Some(pet) = self.pets.get_mut(key) else {
            return false;
        };
        if pet.exit_ms.is_some() {
            return false;
        }
        let y = Self::air_y(pet.air, ground, self.scale, now);
        pet.enter_ms = None;
        pet.walk_ms = None;
        pet.goal = None;
        if let Some((a, _)) = pet.oneshot.take()
            && a == PetAnim::Done
        {
            pet.pending_done = true;
        }
        pet.air = Some(Air {
            since: now,
            grip: (at.0 - pet.x, at.1 - y),
            y,
            fall: None,
        });
        self.layout_tags();
        true
    }

    /// 잡은 펫을 커서 `at`(띠 기준 pt, 띠 밖 값도 받는다)으로 옮긴다. 잡은 점이 커서 아래에 오게 하되 몸은 띠
    /// 폭 안, 발은 바닥 위, 머리 위 이름표는 띠 위 끝에서 [`Stage::set_lift_room`]만큼 위까지 둔다. 잡지 않은
    /// 펫이면 아무것도 하지 않는다.
    pub fn drag_to(&mut self, key: &SessionKey, at: (f64, f64)) {
        let (w, half, ground) = (self.band_w, self.half(), self.ground_y());
        let top = self.lift_top(key) - self.lift_room;
        let Some(pet) = self.pets.get_mut(key) else {
            return;
        };
        let Some(air) = &mut pet.air else {
            return;
        };
        if air.fall.is_some() {
            return;
        }
        pet.x = clamp_x(at.0 - air.grip.0, w, half);
        air.y = (at.1 - air.grip.1).clamp(top.min(ground), ground);
        self.layout_tags();
    }

    /// 잡은 펫을 놓는다: 그 자리에서 바닥으로 떨어지고, 내려앉으면 그 x에서 평소대로 지낸다.
    pub fn release(&mut self, key: &SessionKey, now_ms: u64) {
        let now = now_ms.max(self.now);
        if let Some(air) = self.pets.get_mut(key).and_then(|p| p.air.as_mut())
            && air.fall.is_none()
        {
            air.fall = Some(now);
        }
    }

    /// 시간을 `now_ms`로 진행한다: 한 번 재생 끝, 나간 펫 지우기, 내려앉기, Idle 행동, 이동, 충돌 장면 시작, 이름표.
    pub fn step(&mut self, now_ms: u64) {
        let now = now_ms.max(self.now);
        // 모두 반복만 돌던 동안은 프레임마다 `step`하지 않았다: 그 사이에 걸은 것으로 치지 않고 지금부터 걷는다
        // (그러지 않으면 Idle 행동이나 새 자리로 가는 첫 `step`에서 펫이 목표로 순간 이동한다).
        let prev = if self.all_looping {
            now
        } else {
            self.last_step.unwrap_or(now).min(now)
        };
        self.now = now;
        self.last_step = Some(now);

        self.finish_timed(now);
        self.land(now);
        self.idle_events(now);
        self.move_pets(prev, now);
        self.start_done(now);
        self.start_scenes(now);
        self.layout_tags();
        self.all_looping = self.loops_offloaded
            && self
                .pets
                .iter()
                .all(|(key, pet)| self.sprite(key, pet).loop_since.is_some());
    }

    /// 지금 그릴 펫들(세션 키 순).
    pub fn sprites(&self) -> Vec<Sprite> {
        if self.hidden {
            return Vec::new();
        }
        self.pets
            .iter()
            .map(|(key, pet)| self.sprite(key, pet))
            .collect()
    }

    /// 다음에 그려야 하는 시각. 펫이 없거나 숨김이면 None.
    /// 이동 중이거나 12fps보다 빠른 시트·이펙트가 보이면 다음 30fps 경계, 아니면 다음 12fps 경계다.
    /// 확인 전 완료의 반짝임은 [`HELD_DONE_FPS`]로 돌므로 시트 fps와 상관없이 빠르게 깨우지 않는다.
    /// 재생을 표시 계층이 하고([`Stage::set_loops_offloaded`]) 모든 펫이 그렇게 돌면 다음 Idle 행동이나 한 번
    /// 재생이 끝나는 시각이다(둘 다 없으면 None: 다음 `update`나 입력이 깨운다).
    pub fn next_wake_ms(&self) -> Option<u64> {
        if self.hidden || self.pets.is_empty() {
            return None;
        }
        if self.loops_offloaded
            && self
                .pets
                .iter()
                .all(|(key, pet)| self.sprite(key, pet).loop_since.is_some())
        {
            let idle = self
                .pets
                .values()
                .filter(|p| p.state == PetState::Idle && p.oneshot.is_none())
                .map(|p| p.next_idle_ms);
            let ends = self
                .pets
                .values()
                .filter_map(|p| p.oneshot)
                .map(|(a, t)| t + duration_ms(self.anims.sheet(a)));
            return idle.chain(ends).min();
        }
        let targets = self.allowed_targets();
        let moving = self.pets.iter().any(|(key, pet)| {
            pet.walk_ms.is_some()
                || pet.air.is_some_and(|a| a.fall.is_some())
                || (targets[key] - pet.x).abs() > ARRIVE_EPS
        });
        let fast = moving
            || self.pets.iter().any(|(key, pet)| {
                let s = self.sprite(key, pet);
                let held = self.held_done(key, pet);
                self.anims.sheet(s.anim).fps > CALM_FPS
                    || s.overlays.iter().any(|o| {
                        !(held && o.0 == HELD_DONE_FX)
                            && self
                                .anims
                                .effect(&o.0)
                                .is_some_and(|(m, _)| m.fps > CALM_FPS)
                    })
            });
        let fps = if fast { MOTION_FPS } else { CALM_FPS };
        Some(next_boundary(self.now, fps))
    }

    // ---- 내부 ----

    fn s(&self) -> f64 {
        self.scale as f64
    }

    fn half(&self) -> f64 {
        (PET_W_PX * self.scale) as f64 / 2.0
    }

    fn min_gap(&self) -> f64 {
        (PET_W_PX * self.scale) as f64 + MIN_PET_GAP_PT
    }

    /// 펫 pivot의 y: idle 시트 프레임 아래 끝이 띠 아래 끝에 닿는 자리.
    fn ground_y(&self) -> f64 {
        let idle = self.anims.sheet(PetAnim::Idle);
        self.band_h - (idle.frame_h as i64 - idle.pivot.1 as i64) as f64 * self.s()
    }

    /// 공중 펫의 pivot y(지금 시각 `now`). 바닥에 있으면 `ground`.
    fn air_y(air: Option<Air>, ground: f64, scale: u32, now: u64) -> f64 {
        match air {
            None => ground,
            Some(Air { y, fall: None, .. }) => y.min(ground),
            Some(Air {
                y, fall: Some(t), ..
            }) => fall_y(y, ground, now.saturating_sub(t), gravity_pt_ms2(scale)),
        }
    }

    fn pet_y(&self, pet: &Pet) -> f64 {
        Self::air_y(pet.air, self.ground_y(), self.scale, self.now)
    }

    /// 잡은 펫을 들어 올릴 수 있는 가장 높은 pivot y: 머리(잡힌 모습 시트의 `head`)가, 이름표가 있으면 그 위 끝이
    /// 띠 위 끝(0) 아래에 남는 자리. 프레임 위쪽 빈자리(이펙트 여유)는 띠 밖으로 나가도 된다.
    fn lift_top(&self, key: &SessionKey) -> f64 {
        let s = self.s();
        let head = -(self.tag_head(HELD_ANIM) as f64) * s;
        let tag = self
            .pets
            .get(key)
            .and_then(|p| self.tag_cache.get(&p.tag_text))
            .filter(|_| self.name_tags)
            .map_or(0.0, |m| {
                TAG_HEAD_GAP_PT + m.h as f64 * self.text_scale as f64
            });
        head + tag
    }

    /// 이름표를 얹을 머리 높이(pivot 기준 1배율 px): 그 자세의 머리. 웅크린 자세에서는 머리 위 이펙트를
    /// 가리지 않게 idle 머리보다 낮추지 않는다.
    fn tag_head(&self, anim: PetAnim) -> i32 {
        let head = |a| Self::head(self.anims.sheet(a)).1;
        head(anim).min(head(PetAnim::Idle))
    }

    fn head(meta: &SheetMeta) -> (i32, i32) {
        meta.anchors
            .get("head")
            .copied()
            .unwrap_or((0, -(meta.frame_h as i32 / 2)))
    }

    /// 새 펫(아직 자리가 없는 펫)을 세션 키 순으로 빈 자리([`free_spot`])에 둔다. 있던 펫은 옮기지 않는다
    /// (2026-12-17 사용자 결정: 정해진 자리가 없다).
    fn place_new(&mut self) {
        let (w, half) = (self.band_w, self.half());
        let new: Vec<SessionKey> = self
            .pets
            .iter()
            .filter(|(_, p)| p.x.is_nan())
            .map(|(k, _)| k.clone())
            .collect();
        for key in new {
            let xs: Vec<f64> = self
                .pets
                .values()
                .filter(|p| p.exit_ms.is_none() && !p.x.is_nan())
                .map(|p| p.x)
                .collect();
            let x = free_spot(&xs, w, half);
            self.pets.get_mut(&key).unwrap().x = x;
        }
    }

    /// 충돌 쌍: 높은 단계부터, 두 펫이 모두 아직 짝이 없을 때만 짝짓는다(한 펫은 가장 높은 단계의 상대에게만).
    fn pair_up(&mut self, snap: &Snapshot) {
        let mut conflicts: Vec<_> = snap
            .conflicts
            .iter()
            .filter(|c| c.level > 0 && c.a != c.b)
            .collect();
        conflicts.sort_by(|x, y| {
            y.level
                .cmp(&x.level)
                .then_with(|| (&x.a, &x.b).cmp(&(&y.a, &y.b)))
        });
        let live = |k: &SessionKey| self.pets.get(k).is_some_and(|p| p.exit_ms.is_none());
        let mut taken: Vec<&SessionKey> = Vec::new();
        let mut pairs = Vec::new();
        for c in conflicts {
            if !live(&c.a) || !live(&c.b) || taken.contains(&&c.a) || taken.contains(&&c.b) {
                continue;
            }
            taken.push(&c.a);
            taken.push(&c.b);
            // 이미 있던 쌍은 왼쪽·오른쪽과 만나는 자리를 그대로 둔다(걷는 동안 순서가 바뀌어도 흔들리지 않게).
            let old = self
                .pairs
                .iter()
                .find(|p| (p.left == c.a && p.right == c.b) || (p.left == c.b && p.right == c.a));
            let (left, right, meet, start) = match old {
                Some(p) => (
                    p.left.clone(),
                    p.right.clone(),
                    p.meet,
                    p.start.filter(|_| p.level == c.level),
                ),
                None => {
                    let (xa, xb) = (self.pets[&c.a].x, self.pets[&c.b].x);
                    let (left, right) = if (xa, &c.a) <= (xb, &c.b) {
                        (c.a.clone(), c.b.clone())
                    } else {
                        (c.b.clone(), c.a.clone())
                    };
                    (left, right, (xa + xb) / 2.0, None)
                }
            };
            pairs.push(Pair {
                left,
                right,
                level: c.level,
                meet,
                start,
            });
        }
        self.pairs = pairs;
    }

    /// 그 펫의 충돌 쌍과 왼쪽 펫인지.
    fn pair_of(&self, key: &SessionKey) -> Option<(&Pair, bool)> {
        self.pairs.iter().find_map(|p| {
            if &p.left == key {
                Some((p, true))
            } else if &p.right == key {
                Some((p, false))
            } else {
                None
            }
        })
    }

    /// 막힘을 보기 전 가려는 곳.
    fn target(&self, key: &SessionKey, pet: &Pet) -> f64 {
        let (w, half) = (self.band_w, self.half());
        // 들어오고 나가는 동안과 done을 재생하는 동안은 그 자리에 선다.
        let done = pet.pending_done || matches!(pet.oneshot, Some((PetAnim::Done, _)));
        if pet.exit_ms.is_some() || pet.enter_ms.is_some() || done || pet.air.is_some() {
            return pet.x;
        }
        if let Some((pair, left)) = self.pair_of(key) {
            let mid = pair.meet;
            let gap = scene_gap_px(pair.level) as f64 * self.s();
            let mid = if w > 2.0 * half + gap {
                mid.clamp(half + gap / 2.0, w - half - gap / 2.0)
            } else {
                w / 2.0
            };
            return if left {
                mid - gap / 2.0
            } else {
                mid + gap / 2.0
            };
        }
        match pet.state {
            PetState::Waiting => match self.cursor_x {
                Some(c) => clamp_x(c as f64, w, half),
                None => pet.x,
            },
            PetState::Idle => clamp_x(pet.goal.unwrap_or(pet.x), w, half),
            // 그 밖의 상태는 선 자리에 머문다(정해진 자리가 없다, 2026-12-17 사용자 결정).
            _ => pet.x,
        }
    }

    /// 다른 펫(나가는 펫과 공중 펫은 빼고)을 뚫지 않고 갈 수 있는 곳. 지금 위치 기준. 충돌 쌍은 막히지 않는다.
    fn allowed_targets(&self) -> HashMap<SessionKey, f64> {
        let xs: BTreeMap<&SessionKey, f64> = self.pets.iter().map(|(k, p)| (k, p.x)).collect();
        self.pets
            .iter()
            .map(|(key, pet)| {
                let t = self.target(key, pet);
                (key.clone(), self.allowed(key, pet.x, t, &xs))
            })
            .collect()
    }

    fn allowed(
        &self,
        key: &SessionKey,
        x: f64,
        target: f64,
        xs: &BTreeMap<&SessionKey, f64>,
    ) -> f64 {
        // 충돌 쌍은 사이에 선 펫을 지나쳐 서로에게 간다(정해진 자리가 없어 둘 사이에 다른 펫이 있을 수 있다).
        // 둘은 가운데 양쪽에 서므로 서로 겹치지 않는다.
        if self.pair_of(key).is_some() {
            return target;
        }
        let others = xs
            .iter()
            .filter(|(k, _)| **k != key)
            .filter(|(k, _)| self.pets[**k].exit_ms.is_none() && self.pets[**k].air.is_none())
            .map(|(_, x)| *x);
        allowed_target(x, target, others, self.min_gap())
    }

    fn finish_timed(&mut self, now: u64) {
        let enter = duration_ms(self.anims.sheet(PetAnim::Enter));
        let exit_meta = self.anims.sheet(PetAnim::Exit);
        let exit_end = match self.anims.effect("poof") {
            Some((poof, _)) => {
                let pop = frame_ms(exit_meta, exit_meta.pop_frame.unwrap_or(0) as u64);
                duration_ms(exit_meta).max(pop + duration_ms(poof))
            }
            None => duration_ms(exit_meta),
        };
        let durs: HashMap<PetAnim, u64> = [PetAnim::Done, PetAnim::IdleHop]
            .into_iter()
            .map(|a| (a, duration_ms(self.anims.sheet(a))))
            .collect();
        self.pets
            .retain(|_, pet| pet.exit_ms.is_none_or(|t| now < t + exit_end));
        for pet in self.pets.values_mut() {
            // 한 번 재생이 끝나면 idle 첫 프레임(= 끝 프레임)으로 이어진다(계획 3 ⑥).
            if let Some(t) = pet.enter_ms
                && now >= t + enter
            {
                pet.enter_ms = None;
                pet.calm = (state_anim(pet.state), t + enter);
            }
            if let Some((a, t)) = pet.oneshot
                && now >= t + durs[&a]
            {
                pet.oneshot = None;
                pet.calm = (state_anim(pet.state), t + durs[&a]);
            }
        }
    }

    /// 떨어지던 펫이 바닥에 닿으면 내려앉는다: 그 x에서 상태 애니메이션으로 돌아가 평소대로 지낸다.
    fn land(&mut self, now: u64) {
        let (ground, scale) = (self.ground_y(), self.scale);
        for pet in self.pets.values_mut() {
            let Some(air) = pet.air else {
                continue;
            };
            if air.fall.is_some() && Self::air_y(Some(air), ground, scale, now) >= ground {
                pet.air = None;
                pet.calm = (state_anim(pet.state), now);
            }
        }
    }

    /// Idle 펫은 6–15초마다 지금 자리에서 [`WANDER_MIN_PT`]–[`WANDER_PT`] 떨어진 곳(띠 안, 다른 펫에 막히지
    /// 않는 쪽)으로 걷거나 idle-hop을 한 번 한다. 양쪽 다 막혀 그만큼 갈 수 없으면 idle-hop을 한다.
    fn idle_events(&mut self, now: u64) {
        let paired: Vec<SessionKey> = self
            .pairs
            .iter()
            .flat_map(|p| [p.left.clone(), p.right.clone()])
            .collect();
        let (w, half, gap) = (self.band_w, self.half(), self.min_gap());
        let xs: Vec<(SessionKey, f64)> = self
            .pets
            .iter()
            .filter(|(_, p)| p.exit_ms.is_none() && p.air.is_none())
            .map(|(k, p)| (k.clone(), p.x))
            .collect();
        for (key, pet) in &mut self.pets {
            let calm = pet.state == PetState::Idle
                && pet.enter_ms.is_none()
                && pet.exit_ms.is_none()
                && pet.walk_ms.is_none()
                && pet.oneshot.is_none()
                && pet.air.is_none()
                && !paired.contains(key);
            if !calm || now < pet.next_idle_ms {
                continue;
            }
            pet.next_idle_ms = now + pet.rng.range(IDLE_EVENT_MIN_MS, IDLE_EVENT_MAX_MS);
            let goal = if pet.rng.next_u64() % 2 == 0 {
                let d = pet.rng.range(WANDER_MIN_PT as u64, WANDER_PT as u64) as f64;
                let first = if pet.rng.next_u64() % 2 == 0 {
                    1.0
                } else {
                    -1.0
                };
                let x = pet.x;
                let others = || xs.iter().filter(|(k, _)| k != key).map(|(_, x)| *x);
                [first, -first]
                    .into_iter()
                    .map(|dir| allowed_target(x, clamp_x(x + dir * d, w, half), others(), gap))
                    .find(|t| (t - x).abs() >= WANDER_MIN_PT - ARRIVE_EPS)
            } else {
                None
            };
            match goal {
                Some(t) => pet.goal = Some(t),
                None => pet.oneshot = Some((PetAnim::IdleHop, now)),
            }
        }
    }

    /// 세션 키 순으로 한 마리씩 옮긴다. 앞서 옮긴 펫의 새 위치를 보고 막히므로 서로 뚫고 지나가지 않는다.
    fn move_pets(&mut self, prev: u64, now: u64) {
        let speed = walk_speed(self.anims.sheet(PetAnim::Walk), self.scale);
        let dt = (now - prev) as f64;
        let keys: Vec<SessionKey> = self.pets.keys().cloned().collect();
        let targets: HashMap<SessionKey, f64> = keys
            .iter()
            .map(|k| (k.clone(), self.target(k, &self.pets[k])))
            .collect();
        let mut xs: BTreeMap<SessionKey, f64> =
            self.pets.iter().map(|(k, p)| (k.clone(), p.x)).collect();
        for key in &keys {
            let pet = &self.pets[key];
            if pet.air.is_some() {
                // 잡혀 있거나 떨어지는 펫은 걷지 않는다(x는 끌기가 정한다).
                continue;
            }
            let x = pet.x;
            let view: BTreeMap<&SessionKey, f64> = xs.iter().map(|(k, v)| (k, *v)).collect();
            let allowed = self.allowed(key, x, targets[key], &view);
            let facing = self.pair_of(key).map(|(_, left)| !left);
            let pet = self.pets.get_mut(key).unwrap();
            if (allowed - x).abs() > ARRIVE_EPS {
                if pet.walk_ms.is_none() {
                    pet.walk_ms = Some(prev);
                    // 걷는 동안 idle-hop·done은 멈춘다(done은 멈춘 뒤 다시 재생).
                    if let Some((a, _)) = pet.oneshot.take()
                        && a == PetAnim::Done
                    {
                        pet.pending_done = true;
                    }
                }
                pet.flip = allowed < x;
                let d = (speed * dt).min((allowed - x).abs());
                pet.x = if (allowed - x).abs() - d <= ARRIVE_EPS {
                    allowed
                } else {
                    x + d * (allowed - x).signum()
                };
            }
            if (allowed - pet.x).abs() <= ARRIVE_EPS {
                pet.x = allowed;
                // 산책은 닿거나 막혀 멈추면 끝난다: 그 자리에 머물고 다음 Idle 행동을 기다린다.
                pet.goal = None;
                if pet.walk_ms.take().is_some() {
                    pet.calm.1 = now;
                }
                if let Some(face_left) = facing {
                    pet.flip = face_left;
                }
            }
            xs.insert(key.clone(), pet.x);
        }
    }

    /// Done이 된 펫은 멈춰 있으면(들어오는 중·걷는 중이 아니면) done을 한 번 재생한다.
    fn start_done(&mut self, now: u64) {
        for pet in self.pets.values_mut() {
            if pet.pending_done
                && pet.enter_ms.is_none()
                && pet.exit_ms.is_none()
                && pet.walk_ms.is_none()
                && pet.air.is_none()
            {
                pet.pending_done = false;
                pet.oneshot = Some((PetAnim::Done, now));
            }
        }
    }

    fn start_scenes(&mut self, now: u64) {
        let pets = &self.pets;
        let stopped = |k: &SessionKey| {
            pets.get(k)
                .is_some_and(|p| p.walk_ms.is_none() && p.enter_ms.is_none() && p.air.is_none())
        };
        for pair in &mut self.pairs {
            if pair.start.is_none() && stopped(&pair.left) && stopped(&pair.right) {
                pair.start = Some(now);
            }
        }
    }

    fn layout_tags(&mut self) {
        let now = self.now;
        let enter = self.anims.sheet(PetAnim::Enter);
        let feet = frame_ms(enter, enter.feet_frame.unwrap_or(0) as u64);
        let shown: Vec<SessionKey> = self
            .pets
            .iter()
            .filter(|(_, p)| {
                p.exit_ms.is_none()
                    && p.enter_ms.is_none_or(|t| now >= t + feet)
                    && !p.tag_text.is_empty()
            })
            .map(|(k, _)| k.clone())
            .collect();
        // 공중 펫의 이름표는 줄 배치에 끼지 않고 그 펫 머리 위를 따라간다.
        let (shown, aloft): (Vec<SessionKey>, Vec<SessionKey>) =
            shown.into_iter().partition(|k| self.pets[k].air.is_none());
        self.tag_cache
            .retain(|text, _| self.pets.values().any(|p| &p.tag_text == text));
        for key in shown.iter().chain(&aloft) {
            let text = &self.pets[key].tag_text;
            if !self.tag_cache.contains_key(text) {
                let m = TagMetrics::new(text, &*self.measure);
                self.tag_cache.insert(text.clone(), m);
            }
        }
        let above_head = |k: &SessionKey, p: &Pet| {
            self.pet_y(p) + self.tag_head(self.shown(k, p).0) as f64 * self.s() - TAG_HEAD_GAP_PT
        };
        let items: Vec<(f64, f64, &TagMetrics)> = shown
            .iter()
            .map(|k| {
                let p = &self.pets[k];
                (p.x, above_head(k, p), &self.tag_cache[&p.tag_text])
            })
            .collect();
        let placed = layout_tags(&items, self.band_w, self.text_scale as f64);
        let mut placed: HashMap<SessionKey, Option<PlacedTag>> =
            shown.into_iter().zip(placed).collect();
        for key in aloft {
            let pet = &self.pets[&key];
            let w = self.tag_cache[&pet.tag_text].full_w as f64 * self.text_scale as f64;
            let cx = clamp_x(pet.x, self.band_w, w / 2.0);
            let bottom = above_head(&key, pet);
            placed.insert(key, Some((pet.tag_text.clone(), cx, bottom)));
        }
        for (key, pet) in &mut self.pets {
            pet.tag = placed.get(key).cloned().flatten();
        }
    }

    /// 확인 전 완료를 들고 있는지: 상태가 Done이고 done 한 번 재생이 끝나 멈춰 있다.
    fn held_done(&self, key: &SessionKey, pet: &Pet) -> bool {
        pet.state == PetState::Done
            && !pet.pending_done
            && pet.oneshot.is_none()
            && pet.enter_ms.is_none()
            && pet.exit_ms.is_none()
            && pet.walk_ms.is_none()
            && pet.air.is_none()
            && self.pair_of(key).is_none()
    }

    /// 멈춰 서서 상태 애니메이션이나 한 번 재생(idle-hop, done)만 하고 있다: 시간만으로 바뀌는 일이 Idle
    /// 행동([`Stage::idle_events`])과 한 번 재생의 끝뿐이다. 기다리는 펫은 커서를 따라가므로 넣지 않는다.
    fn steady(&self, key: &SessionKey, pet: &Pet) -> bool {
        pet.exit_ms.is_none()
            && pet.enter_ms.is_none()
            && pet.air.is_none()
            && pet.walk_ms.is_none()
            && !pet.pending_done
            && pet.state != PetState::Waiting
            && self.pair_of(key).is_none()
            && (self.target(key, pet) - pet.x).abs() <= ARRIVE_EPS
    }

    /// 보이는 애니메이션과 그 시작 시각.
    fn shown(&self, key: &SessionKey, pet: &Pet) -> (PetAnim, u64) {
        if let Some(t) = pet.exit_ms {
            return (PetAnim::Exit, t);
        }
        if let Some(t) = pet.enter_ms {
            return (PetAnim::Enter, t);
        }
        if let Some(air) = pet.air {
            return (HELD_ANIM, air.since);
        }
        if let Some(t) = pet.walk_ms {
            return (PetAnim::Walk, t);
        }
        if let Some((pair, _)) = self.pair_of(key) {
            return match pair.start {
                Some(t) => (conflict_anim(pair.level), t),
                // 상대가 아직 오는 중: 장면은 둘이 모두 멈춘 시각에 함께 시작한다.
                None => (PetAnim::Idle, pet.calm.1),
            };
        }
        if let Some(o) = pet.oneshot {
            return o;
        }
        pet.calm
    }

    fn sprite(&self, key: &SessionKey, pet: &Pet) -> Sprite {
        let now = self.now;
        let s = self.s();
        let (anim, start) = self.shown(key, pet);
        let meta = self.anims.sheet(anim);
        let y = self.pet_y(pet);
        let dir = if pet.flip { -1.0 } else { 1.0 };
        let head = Self::head(meta);
        let head_at = (pet.x + head.0 as f64 * s * dir, y + head.1 as f64 * s);
        let pair = self.pair_of(key);
        let between = pair.map(|(p, _)| (self.pets[&p.left].x + self.pets[&p.right].x) / 2.0);

        let mut overlays = Vec::new();
        let mut add = |name: &str, since: u64| {
            let Some((fx, anchor)) = self.anims.effect(name) else {
                return;
            };
            let el = now.saturating_sub(since);
            if !fx.looped && el >= duration_ms(fx) && name == "poof" {
                return;
            }
            let (ex, ey) = match anchor {
                Anchor::Head => head_at,
                Anchor::Feet => (pet.x, y),
                Anchor::Between => (between.unwrap_or(pet.x), y),
            };
            overlays.push((name.to_string(), frame_at(fx, el), ex, ey));
        };
        if let Some(fx) = self.anims.fallback_effect(anim) {
            add(fx, start);
        }
        match anim {
            PetAnim::Walk if pet.state == PetState::Waiting => add("exclaim", start),
            // glare 시트에 화난 표시가 이미 그려져 있어 vein 이펙트를 얹지 않는다(얹으면 둘로 보인다, Task 7 화면 확인).
            PetAnim::Fight | PetAnim::Shocked => {
                if let Some((p, true)) = pair
                    && p.start.is_some()
                    && let Some(fx) = conflict_effect(p.level)
                {
                    add(fx, start);
                }
            }
            PetAnim::Exit => {
                let pop = start + frame_ms(meta, meta.pop_frame.unwrap_or(0) as u64);
                if now >= pop {
                    add("poof", pop);
                }
            }
            _ => {}
        }
        if self.held_done(key, pet)
            && let Some((fx, _)) = self.anims.effect(HELD_DONE_FX)
        {
            // 반짝임 시트를 한 번 재생하지 않고 흩어진 별 구간을 낮은 fps로 되풀이한다.
            let n = fx.frames.len();
            let lo = HELD_DONE_FRAMES.start.min(n.saturating_sub(1));
            let hi = HELD_DONE_FRAMES.end.clamp(lo + 1, n.max(1));
            let step = now.saturating_sub(start) * HELD_DONE_FPS as u64 / 1000;
            let frame = lo + (step % (hi - lo) as u64) as usize;
            overlays.push((HELD_DONE_FX.to_string(), frame, head_at.0, head_at.1));
        }

        let (minis, mini_frame, mini_xs) = match (anim, pet.state) {
            (PetAnim::Conducting, PetState::Conducting { n }) => {
                let m = n.min(MAX_MINIS);
                let xs = (0..m as u32)
                    .map(|i| pet.x + dir * ((MINI_FIRST_PX + MINI_GAP_PX * i) as f64 * s))
                    .collect();
                let mini = self.anims.sheet(PetAnim::Mini);
                (m, frame_at(mini, now.saturating_sub(start)), xs)
            }
            _ => (0, 0, Vec::new()),
        };
        let loop_since = (self.loops_offloaded
            && (meta.looped || pet.oneshot.is_some())
            && overlays.is_empty()
            && minis == 0
            && self.steady(key, pet))
        .then_some(start);

        Sprite {
            key: key.clone(),
            anim,
            frame: frame_at(meta, now.saturating_sub(start)),
            x: pet.x,
            y,
            flip: pet.flip,
            color: pet.color,
            overlays,
            minis,
            mini_frame,
            mini_xs,
            tag: if self.name_tags {
                pet.tag.clone()
            } else {
                None
            },
            loop_since,
        }
    }
}
