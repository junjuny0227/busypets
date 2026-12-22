//! 충돌 재계산: 되돌린 수정과 머지된 수정을 빼고 머지 충돌(3단계)을 확인한다.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pet_core::conflict::{IgnoreRules, Touch, comparable, detect};
use pet_core::event::SessionKey;
use pet_git::{file_matches_head, head_commit, head_contains};

use super::state::{PairFile, TouchId, touch_id};
use super::{Engine, lock};

/// (a, b, a의 worktree, b의 worktree)
type PairWorktrees = (SessionKey, SessionKey, PathBuf, PathBuf);

#[derive(Default)]
pub(super) struct Sched {
    pub(super) due_ms: Option<u64>,
    pub(super) stop: bool,
}

impl Engine {
    /// 충돌을 다시 계산한다. 먼저 에이전트 밖에서 되돌린 수정(파일이 다시 HEAD와 같고 HEAD는 그대로)의
    /// Touch를 지우고, 이미 상대 worktree에 머지된 수정을 겹침에서 뺀다. 서로 다른 브랜치(detached HEAD면 서로 다른 HEAD 커밋)의 겹친 쌍만
    /// 머지 확인으로 3단계를 확인한다. git이 머지 확인을 지원하지 않으면 2단계까지만 낸다.
    pub fn recompute(&self, now_ms: u64) {
        let _gate = lock(&self.recompute_gate);
        let _ = now_ms;
        let (mut touches, ignore, slow, edited, edit_heads) = {
            let mut st = lock(&self.state);
            let edited = std::mem::take(&mut st.edited_repos);
            (
                st.touches.all().to_vec(),
                st.ignore.clone(),
                st.slow_repos.clone(),
                edited,
                st.edit_heads.clone(),
            )
        };

        // worktree → HEAD 커밋(이번 재계산 안에서 한 번).
        let mut heads: HashMap<PathBuf, Option<String>> = HashMap::new();
        let reverted = Self::reverted_touches(&touches, &edit_heads, &mut heads);
        touches.retain(|t| !reverted.contains(t));
        Self::mark_merged(&mut touches, &ignore, &mut heads);

        // (a, b, a의 worktree, b의 worktree) → 레포, 겹친 파일
        let mut pairs: BTreeMap<PairWorktrees, (String, BTreeSet<String>)> = BTreeMap::new();
        for c in detect(&touches, &ignore, &HashSet::new()) {
            let find = |k: &SessionKey| touches.iter().find(|t| &t.key == k && t.file == c.file);
            let (Some(ta), Some(tb)) = (find(&c.a), find(&c.b)) else {
                continue;
            };
            if !self.merge_available {
                continue;
            }
            match (&ta.branch, &tb.branch) {
                (Some(x), Some(y)) if x == y => continue,
                (Some(_), Some(_)) => {}
                // 한쪽이라도 detached HEAD면 브랜치 이름 대신 HEAD 커밋을 비교한다.
                _ => {
                    let mut head = |w: &PathBuf| {
                        heads
                            .entry(w.clone())
                            .or_insert_with(|| head_commit(w))
                            .clone()
                    };
                    let (ha, hb) = (head(&ta.worktree), head(&tb.worktree));
                    if ha.is_some() && ha == hb {
                        continue;
                    }
                }
            }
            pairs
                .entry((
                    c.a.clone(),
                    c.b.clone(),
                    ta.worktree.clone(),
                    tb.worktree.clone(),
                ))
                .or_insert_with(|| (ta.repo_id.clone(), BTreeSet::new()))
                .1
                .insert(c.file.clone());
        }

        let mut found: HashSet<PairFile> = HashSet::new();
        let mut checked: HashSet<(SessionKey, SessionKey)> = HashSet::new();
        let mut newly_slow: HashSet<String> = HashSet::new();
        for ((a, b, wa, wb), (repo_id, files)) in pairs {
            // 느린 레포는 그 레포의 수정이 끝난 뒤에만 확인한다.
            if (slow.contains(&repo_id) || newly_slow.contains(&repo_id))
                && !edited.contains(&repo_id)
            {
                continue;
            }
            let started = Instant::now();
            let result = (self.merge_check)(&wa, &wb);
            if started.elapsed() > Duration::from_millis(self.merge_slow_ms) {
                newly_slow.insert(repo_id.clone());
            }
            // Err(merge-tree 오류 등)는 "판단 못 함": 단계를 올리지도 내리지도 않는다.
            if let Ok(conflicted) = result {
                for f in conflicted {
                    // 이미 겹친 파일만 확정한다(스펙 8-1).
                    if files.contains(&f) {
                        found.insert((a.clone(), b.clone(), f));
                    }
                }
                checked.insert((a, b));
            }
        }

        {
            let mut st = lock(&self.state);
            // 되돌린 Touch를 지운다. 그 사이 다시 기록된 Touch(시각이 다르다)는 남는다.
            st.touches.retain(|t| !reverted.contains(t));
            st.touches.set_merged(&touches);
            st.confirmed.retain(|(a, b, f)| {
                !reverted
                    .iter()
                    .any(|t| (&t.key == a || &t.key == b) && &t.file == f)
            });
            st.prune_edit_heads();
            st.slow_repos.extend(newly_slow);
            st.confirmed
                .retain(|(a, b, _)| !checked.contains(&(a.clone(), b.clone())));
            st.confirmed.extend(found);
            st.refresh_conflicts();
        }
        if !reverted.is_empty() {
            self.prune_functions();
        }
        self.publish();
    }

    /// 에이전트 밖에서 되돌린 수정의 Touch(잠금 없이 git을 부른다). 파일이 HEAD와 같고, 수정을 기록할 때의
    /// HEAD가 지금과 같아야 한다(HEAD가 바뀌었으면 커밋이나 브랜치 이동이라 되돌린 것이 아니다).
    /// 판단하지 못하면(`Err`, HEAD를 모름) 남긴다.
    fn reverted_touches(
        touches: &[Touch],
        edit_heads: &HashMap<TouchId, Option<String>>,
        heads: &mut HashMap<PathBuf, Option<String>>,
    ) -> Vec<Touch> {
        // (worktree, 파일) → HEAD와 같은가
        let mut same: HashMap<(PathBuf, String), bool> = HashMap::new();
        let mut reverted = Vec::new();
        for t in touches {
            let Some(Some(base)) = edit_heads.get(&touch_id(t)) else {
                continue;
            };
            let head = heads
                .entry(t.worktree.clone())
                .or_insert_with(|| head_commit(&t.worktree));
            if head.as_ref() != Some(base) {
                continue;
            }
            let matches = *same
                .entry((t.worktree.clone(), t.file.clone()))
                .or_insert_with(|| matches!(file_matches_head(&t.worktree, &t.file), Ok(true)));
            if matches {
                reverted.push(t.clone());
            }
        }
        reverted
    }

    /// 겹친 Touch마다 상대 worktree의 HEAD에 이미 들어갔는지 정한다(`Touch::merged_into`, 잠금 없이 git을 부른다).
    /// 파일에 커밋하지 않은 변경이 없고, 그 HEAD의 작업이 상대 HEAD에 있어야 한다(`head_contains`).
    /// 판단하지 못하면(git 오류, HEAD를 모름) 앞의 결과를 그대로 둔다.
    fn mark_merged(
        touches: &mut [Touch],
        ignore: &IgnoreRules,
        heads: &mut HashMap<PathBuf, Option<String>>,
    ) {
        let before: Vec<Vec<PathBuf>> = touches
            .iter_mut()
            .map(|t| std::mem::take(&mut t.merged_into))
            .collect();
        // (수정한 worktree, 상대 worktree, 파일) → 들어갔는가
        let mut known: HashMap<(PathBuf, PathBuf, String), Option<bool>> = HashMap::new();
        let mut after: Vec<Vec<PathBuf>> = Vec::with_capacity(touches.len());
        for (t, before) in touches.iter().zip(before) {
            let others: BTreeSet<&PathBuf> = touches
                .iter()
                .filter(|o| comparable(t, o))
                .map(|o| &o.worktree)
                .collect();
            if others.is_empty() || ignore.is_ignored(&t.file) {
                after.push(before);
                continue;
            }
            let mut merged = Vec::new();
            for other in others {
                let found = *known
                    .entry((t.worktree.clone(), other.clone(), t.file.clone()))
                    .or_insert_with(|| Self::merged_into(&t.worktree, other, &t.file, heads));
                if found.unwrap_or_else(|| before.contains(other)) {
                    merged.push(other.clone());
                }
            }
            after.push(merged);
        }
        for (t, merged) in touches.iter_mut().zip(after) {
            t.merged_into = merged;
        }
    }

    /// `worktree`의 `file` 작업이 모두 커밋되어 `other`의 HEAD에 들어갔는가. 모르면 None.
    fn merged_into(
        worktree: &Path,
        other: &Path,
        file: &str,
        heads: &mut HashMap<PathBuf, Option<String>>,
    ) -> Option<bool> {
        let mut head = |w: &Path| {
            heads
                .entry(w.to_path_buf())
                .or_insert_with(|| head_commit(w))
                .clone()
        };
        let (from, into) = (head(worktree)?, head(other)?);
        if from != into && !head_contains(worktree, &from, &into, file).ok()? {
            return Some(false);
        }
        file_matches_head(worktree, file).ok()
    }

    /// 재계산 작업 스레드 본체. `stop_worker`까지 돈다.
    pub(crate) fn run_worker(&self, now: impl Fn() -> u64) {
        let mut last_run = now();
        let mut s = lock(&self.sched);
        loop {
            if s.stop {
                return;
            }
            let t = now();
            let periodic = last_run.saturating_add(self.recompute_ms);
            let next = s.due_ms.map_or(periodic, |d| d.min(periodic));
            if t >= next {
                s.due_ms = None;
                drop(s);
                self.recompute(t);
                last_run = now();
                s = lock(&self.sched);
                continue;
            }
            s = self
                .sched_cv
                .wait_timeout(s, Duration::from_millis(next - t))
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    pub(crate) fn stop_worker(&self) {
        lock(&self.sched).stop = true;
        self.sched_cv.notify_all();
    }

    /// 수정이 끝난 뒤 재계산을 예약한다(디바운스: 마지막 수정에서 `recompute_ms` 뒤).
    pub(super) fn schedule_recompute(&self, now_ms: u64) {
        lock(&self.sched).due_ms = Some(now_ms.saturating_add(self.recompute_ms));
        self.sched_cv.notify_all();
    }
}
