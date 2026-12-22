//! 펫 이동(계획 4 Task 4): 걷기 속도, 막힘, 결정적 난수(세션 키로 시드, 테스트에서 같은 순서로 움직인다).

use pet_core::event::SessionKey;

use crate::sheet::SheetMeta;

/// Idle 펫이 한 번 산책할 때 지금 자리에서 걷는 거리(pt)의 최대와 최소(2026-12-17 사용자 결정: 정해진 자리
/// 없이 띠를 돌아다닌다). 최소보다 짧게밖에 못 가면(띠 끝, 다른 펫) 반대쪽으로, 그것도 안 되면 idle-hop을 한다.
/// 더 자주, 더 멀리 걷게 16–40pt에서 늘렸다(2026-12-22 사용자 결정). 걷는 동안은 30fps로 깨우므로 이 값과 아래
/// 간격이 Idle CPU를 정한다(계획 4 "변경 기록"의 측정값).
pub const WANDER_PT: f64 = 80.0;
pub const WANDER_MIN_PT: f64 = 20.0;
/// Idle 펫이 가끔 하는 행동(산책 또는 idle-hop) 사이 간격(ms).
pub const IDLE_EVENT_MIN_MS: u64 = 6_000;
pub const IDLE_EVENT_MAX_MS: u64 = 15_000;
/// 이 거리(pt) 안이면 도착으로 본다.
pub const ARRIVE_EPS: f64 = 1e-6;
/// 충돌 장면에서 두 펫 pivot 사이 거리(1배율 픽셀). 계획 3 `review.mjs --scene`의 간격(확인용 추정).
pub const SCENE_GAP_PX: [u32; 3] = [64, 44, 56];

/// 충돌 단계의 두 펫 pivot 사이 거리(1배율 픽셀).
pub fn scene_gap_px(level: u8) -> u32 {
    SCENE_GAP_PX[(level.clamp(1, 3) - 1) as usize]
}

/// walk 시트로 정한 걷기 속도(pt/ms): 한 주기(프레임 수 / fps) 동안 `stride_px × scale`.
/// 프레임을 경과 시간으로 고르므로 이 속도면 발이 미끄러지지 않는다.
pub fn walk_speed(walk: &SheetMeta, scale: u32) -> f64 {
    let stride = walk.stride_px.unwrap_or(walk.frame_w / 4) as f64 * scale as f64;
    let cycle_ms = walk.frames.len().max(1) as f64 * 1000.0 / walk.fps.max(1) as f64;
    stride / cycle_ms
}

/// 놓은 펫이 떨어지는 중력(1배율 픽셀/초²). 배율을 곱해 쓰므로 펫 크기와 관계없이 같은 시간에 떨어진다
/// (띠 높이도 배율에 비례). 보통 크기 띠 꼭대기에서 약 0.4초.
pub const GRAVITY_PX_S2: f64 = 1_500.0;

/// 배율 `scale`의 중력(pt/ms²).
pub fn gravity_pt_ms2(scale: u32) -> f64 {
    GRAVITY_PX_S2 * scale.max(1) as f64 / 1_000_000.0
}

/// `from_y`에서 멈춰 있다가 놓인 펫의 `elapsed_ms` 뒤 y(아래로 커진다). `ground_y`를 넘지 않는다.
pub fn fall_y(from_y: f64, ground_y: f64, elapsed_ms: u64, gravity: f64) -> f64 {
    let t = elapsed_ms as f64;
    (from_y + 0.5 * gravity * t * t).min(ground_y.max(from_y))
}

/// `height`(pt)를 떨어지는 데 걸리는 시간(ms, 올림). 이 시간이 지나면 [`fall_y`]가 바닥이다.
pub fn fall_ms(height: f64, gravity: f64) -> u64 {
    if height <= 0.0 || gravity <= 0.0 {
        return 0;
    }
    (2.0 * height / gravity).sqrt().ceil() as u64
}

/// 세션 키로 시드한 결정적 난수(splitmix64). 같은 세션은 실행마다 같은 순서로 움직인다.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn for_key(key: &SessionKey) -> Rng {
        // FNV-1a: 표준 해셔는 버전마다 값이 바뀔 수 있다.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in key.agent.as_str().bytes().chain([0]).chain(key.id.bytes()) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        Rng(h)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// `lo..=hi` 안의 정수.
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.next_u64() % (hi - lo + 1)
    }
}

/// `x`에서 `target`으로 가려 할 때 다른 펫(`others`의 x)을 뚫지 않고 갈 수 있는 곳.
/// 가는 쪽에 있는 가장 가까운 펫 옆(`min_gap`)에서 멈춘다. 이미 그보다 가까우면 그 쪽으로는 움직이지 않는다.
/// 같은 x에 겹친 펫은 막지 않는다(둘 다 영영 못 움직이지 않게).
pub fn allowed_target(x: f64, target: f64, others: impl Iterator<Item = f64>, min_gap: f64) -> f64 {
    let d = target - x;
    if d.abs() <= ARRIVE_EPS {
        return target;
    }
    let mut allowed = target;
    for o in others {
        let ahead = (o - x) * d.signum();
        if ahead <= ARRIVE_EPS {
            continue;
        }
        if d > 0.0 {
            allowed = allowed.min(o - min_gap);
        } else {
            allowed = allowed.max(o + min_gap);
        }
    }
    // 막힌 곳이 지금 자리보다 뒤면 그 자리에 선다(뒤로 물러나지 않는다).
    if (allowed - x) * d.signum() < 0.0 {
        x
    } else {
        allowed
    }
}
