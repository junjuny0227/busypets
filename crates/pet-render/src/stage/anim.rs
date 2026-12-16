//! 상태→애니메이션 대응과 프레임 시간(계획 4 Task 5).
//!
//! 프레임은 경과 시간으로 고른다(`frame_at`). 그래서 깨우는 주기(12·30fps)와 시트 fps(24fps 등)가 달라도
//! 맞게 재생된다. 깨우는 주기는 `Stage::next_wake_ms`가 정한다.

use std::collections::HashMap;

use pet_core::session::PetState;

use crate::pack::{Anchor, Effects, PetAnim, PetPack};
use crate::sheet::SheetMeta;

/// 차분한 상태의 깨우기 fps.
pub const CALM_FPS: u32 = 12;
/// 이동이나 12fps보다 빠른 시트(walk, enter, error, 이펙트 등)가 있을 때의 깨우기 fps.
pub const MOTION_FPS: u32 = 30;

/// 무대가 쓰는 시트 메타데이터. 펫 상태는 `PetPack::resolve`로 해결한 시트와 대체 이펙트를 들고 있다.
#[derive(Clone, Debug)]
pub struct AnimSet {
    pets: HashMap<PetAnim, (SheetMeta, Option<String>)>,
    effects: HashMap<String, (SheetMeta, Anchor)>,
}

impl AnimSet {
    /// 팩과 이펙트의 메타데이터만 복사한다(픽셀은 읽지 않는다).
    pub fn new(pack: &PetPack, effects: &Effects) -> AnimSet {
        let pets = PetAnim::ALL
            .iter()
            .map(|&anim| {
                let (sheet, fx) = pack.resolve(anim);
                (anim, (sheet.meta.clone(), fx.map(str::to_string)))
            })
            .collect();
        let effects = effects
            .map
            .iter()
            .map(|(name, (meta, _, anchor))| (name.clone(), (meta.clone(), *anchor)))
            .collect();
        AnimSet { pets, effects }
    }

    /// 그 애니메이션을 그릴 시트(없으면 fallback의 base 시트)의 메타데이터.
    pub fn sheet(&self, anim: PetAnim) -> &SheetMeta {
        &self.pets[&anim].0
    }

    /// 시트가 없어 fallback을 쓸 때 얹을 이펙트 이름.
    pub fn fallback_effect(&self, anim: PetAnim) -> Option<&str> {
        self.pets[&anim].1.as_deref()
    }

    /// 이펙트 메타데이터와 기준 자리. 이펙트 목록에 없으면 None(그리지 않는다).
    pub fn effect(&self, name: &str) -> Option<&(SheetMeta, Anchor)> {
        self.effects.get(name)
    }
}

/// 멈춰 있을 때 상태의 애니메이션(표 Task 5). Done은 한 번 재생(`PetAnim::Done`)을 무대가 따로 다루고,
/// 그 뒤로는 idle이다. Waiting이 움직이는 동안의 walk도 무대가 정한다.
pub fn state_anim(state: PetState) -> PetAnim {
    match state {
        PetState::Idle | PetState::Done => PetAnim::Idle,
        PetState::Thinking => PetAnim::Thinking,
        PetState::Typing => PetAnim::Typing,
        PetState::Building => PetAnim::Building,
        PetState::Juggling => PetAnim::Juggling,
        PetState::Conducting { .. } => PetAnim::Conducting,
        PetState::Waiting => PetAnim::Waiting,
        PetState::Error => PetAnim::Error,
        PetState::Conflict { level } => conflict_anim(level),
    }
}

/// 충돌 단계의 애니메이션. 0이면 idle, 3 이상은 shocked.
pub fn conflict_anim(level: u8) -> PetAnim {
    match level {
        0 => PetAnim::Idle,
        1 => PetAnim::Glare,
        2 => PetAnim::Fight,
        _ => PetAnim::Shocked,
    }
}

/// 충돌 단계의 이펙트. 2·3단계는 두 펫 사이(fight-cloud, lightning). 1단계(glare)는 시트에 화난 표시가 이미
/// 있어 이펙트가 없다(vein을 얹으면 표시가 둘로 보였다, 계획 4 Task 7 화면 확인).
pub fn conflict_effect(level: u8) -> Option<&'static str> {
    match level {
        0 | 1 => None,
        2 => Some("fight-cloud"),
        _ => Some("lightning"),
    }
}

/// 시작한 지 `elapsed_ms` 뒤의 프레임. 반복 시트는 돌고, 한 번 시트는 마지막 프레임에 머문다.
pub fn frame_at(meta: &SheetMeta, elapsed_ms: u64) -> usize {
    let n = meta.frames.len().max(1) as u64;
    let i = elapsed_ms * meta.fps.max(1) as u64 / 1000;
    (if meta.looped { i % n } else { i.min(n - 1) }) as usize
}

/// 한 번 재생 시트가 끝나는 시간(마지막 프레임까지 보인 뒤). `frame_at`이 프레임 수에 닿는 첫 ms.
pub fn duration_ms(meta: &SheetMeta) -> u64 {
    frame_ms(meta, meta.frames.len() as u64)
}

/// `frame`번 프레임이 시작되는 ms(`frame_at`이 그 프레임에 닿는 첫 ms).
pub fn frame_ms(meta: &SheetMeta, frame: u64) -> u64 {
    (frame * 1000).div_ceil(meta.fps.max(1) as u64)
}

/// `now_ms` 다음의 `fps` 경계(절대 시각 기준).
pub fn next_boundary(now_ms: u64, fps: u32) -> u64 {
    let fps = fps.max(1) as u64;
    let k = now_ms * fps / 1000 + 1;
    (k * 1000).div_ceil(fps)
}
