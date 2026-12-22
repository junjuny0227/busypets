//! 사용자를 부르는 일의 판단(2026-12-22 설계): 소리를 낼지, "기다리는 에이전트로 가기"가 어디로 갈지.
//! OS와 무관하다. 소리 재생과 앞 앱 조회는 `platform::macos::sound`에 있다.

use std::collections::HashSet;

use pet_core::session::SessionInfo;
use pet_core::view::{SessionView, Snapshot};
use pet_engine::{ActiveApp, runs_in};

/// 소리 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chime {
    /// 승인 대기를 시작했다.
    Waiting,
    /// 턴을 마쳤다(확인 전 완료).
    Done,
}

/// 새로 시작된 승인 대기와 완료를 찾는다.
///
/// 앞 snapshot과 시작 시각으로 비교한다: 상태는 충돌에 가려질 수 있고, 세션 키는 `/clear`로 바뀐다.
pub struct ChimeWatch {
    started_ms: u64,
    seen: HashSet<(Chime, u64)>,
}

impl ChimeWatch {
    /// `started_ms`는 앱을 켠 시각이다. 그 전에 시작된 것(되살린 세션)에는 소리를 내지 않는다.
    pub fn new(started_ms: u64) -> ChimeWatch {
        ChimeWatch {
            started_ms,
            seen: HashSet::new(),
        }
    }

    /// 새 snapshot에 낼 소리 하나. 승인 대기가 완료보다 먼저다. `silent`(소리 끔, 방해 금지)인 동안 시작된
    /// 것은 나중에도 울리지 않는다. `front`(맨 앞 앱)는 낼 소리가 있을 때만 부른다.
    pub fn on_snapshot(
        &mut self,
        snap: &Snapshot,
        silent: bool,
        front: impl FnOnce() -> Option<ActiveApp>,
    ) -> Option<Chime> {
        let now: Vec<(Chime, u64, &SessionInfo)> = visible(snap)
            .flat_map(|s| {
                let i = &s.info;
                [
                    i.waiting_since_ms.map(|t| (Chime::Waiting, t, i)),
                    i.done_since_ms.map(|t| (Chime::Done, t, i)),
                ]
            })
            .flatten()
            .collect();
        let next = now.iter().map(|&(c, t, _)| (c, t)).collect();
        let seen = std::mem::replace(&mut self.seen, next);
        if silent {
            return None;
        }
        let fresh: Vec<(Chime, &SessionInfo)> = now
            .into_iter()
            .filter(|&(c, t, _)| t >= self.started_ms && !seen.contains(&(c, t)))
            .map(|(c, _, i)| (c, i))
            .collect();
        if fresh.is_empty() {
            return None;
        }
        // 맨 앞 앱에서 도는 세션이 하나뿐이면 사용자가 보고 있는 것으로 친다. 여럿이면 어느 탭인지 모른다.
        let front = front();
        let watched = front.as_ref().and_then(|app| {
            let mut here = visible(snap).filter(|s| runs_in(&s.info, app));
            let first = here.next()?;
            here.next().is_none().then_some(&first.info.key)
        });
        let heard = |want: Chime| {
            fresh
                .iter()
                .any(|(c, i)| *c == want && Some(&i.key) != watched)
        };
        [Chime::Waiting, Chime::Done]
            .into_iter()
            .find(|&c| heard(c))
    }
}

/// "기다리는 에이전트로 가기"가 갈 세션: 가장 오래 승인을 기다린 세션, 없으면 가장 오래된 확인 전 완료.
pub fn jump_target(snap: &Snapshot) -> Option<&SessionView> {
    let oldest = |since: fn(&SessionInfo) -> Option<u64>| {
        visible(snap)
            .filter_map(|s| since(&s.info).map(|t| (t, s)))
            .min_by_key(|&(t, _)| t)
            .map(|(_, s)| s)
    };
    oldest(|i| i.waiting_since_ms).or_else(|| oldest(|i| i.done_since_ms))
}

fn visible(snap: &Snapshot) -> impl Iterator<Item = &SessionView> {
    snap.sessions.iter().filter(|s| s.info.visible)
}
