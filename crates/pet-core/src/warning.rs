//! 에이전트 경고 정책. 지금 수정하려는 에이전트에게만, 2단계 이상(같은 worktree는 1단계부터) 경고한다(스펙 6.2, 8-2).

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::conflict::{Touch, comparable, pair_level};
use crate::event::SessionKey;

/// 같은 (세션 쌍, 파일, 함수)에 경고를 다시 보내기까지의 시간.
pub const WARN_DEDUPE_MS: u64 = 600_000;

/// 화면(메뉴)에 보이는 충돌 하나. `warned_at_ms`는 이 쌍·파일에 마지막으로 경고를 보낸 시각이다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictView {
    pub a: SessionKey,
    pub b: SessionKey,
    pub file: String,
    pub function: Option<String>,
    pub level: u8,
    pub warned_at_ms: Option<u64>,
}

/// 수정하려는 에이전트에게 보낼 경고.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    pub other: SessionKey,
    pub other_tag: String,
    pub other_worktree: PathBuf,
    pub file: String,
    pub function: Option<String>,
    pub level: u8,
    pub same_worktree: bool,
}

type PairFile = (SessionKey, SessionKey, String);

/// 경고 여부와 중복 억제 기록.
#[derive(Clone, Debug, Default)]
pub struct WarnPolicy {
    /// (a < b, file) → 함수별 마지막 경고 시각.
    sent: HashMap<PairFile, HashMap<Option<String>, u64>>,
}

fn ordered(x: &SessionKey, y: &SessionKey) -> (SessionKey, SessionKey) {
    if x < y {
        (x.clone(), y.clone())
    } else {
        (y.clone(), x.clone())
    }
}

impl WarnPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    /// `editor`가 `target`을 고치려 할 때 `others`(캐시된 다른 세션들의 Touch)와 비교해 경고를 정한다.
    /// 경고를 보내기로 하면 그 시각을 기록한다. 머지 충돌 확정(3단계)은 보지 않으므로 단계는 1–2다.
    pub fn decide(
        &mut self,
        editor: &SessionKey,
        target: &Touch,
        others: &[Touch],
        tags: &HashMap<SessionKey, String>,
        now_ms: u64,
    ) -> Option<Warning> {
        let mut target = target.clone();
        target.key = editor.clone();
        let mut candidates: Vec<(&Touch, u8, Option<String>, bool)> = others
            .iter()
            .filter(|o| comparable(&target, o))
            .map(|o| {
                let (level, function, same_worktree) = pair_level(&target, o);
                (o, level, function, same_worktree)
            })
            // 다른 worktree는 2단계(같은 함수)부터, 같은 worktree는 1단계부터.
            .filter(|(_, level, _, same_worktree)| *same_worktree || *level >= 2)
            .collect();
        // 높은 단계, 최근 기록 순으로 본다.
        candidates.sort_by(|x, y| {
            (y.1, y.0.at_ms)
                .cmp(&(x.1, x.0.at_ms))
                .then_with(|| x.0.key.cmp(&y.0.key))
        });
        for (o, level, function, same_worktree) in candidates {
            let pair = ordered(editor, &o.key);
            let id = (pair.0, pair.1, target.file.clone());
            let sent = self.sent.entry(id).or_default();
            if let Some(&last) = sent.get(&function)
                && now_ms.saturating_sub(last) < WARN_DEDUPE_MS
            {
                continue;
            }
            sent.insert(function.clone(), now_ms);
            return Some(Warning {
                other: o.key.clone(),
                other_tag: tags.get(&o.key).cloned().unwrap_or_default(),
                other_worktree: o.worktree.clone(),
                file: target.file.clone(),
                function,
                level,
                same_worktree,
            });
        }
        None
    }

    /// `keep`이 false인 세션이 낀 기록을 지운다(끝난 세션).
    pub fn retain_sessions(&mut self, keep: impl Fn(&SessionKey) -> bool) {
        self.sent.retain(|(a, b, _), _| keep(a) && keep(b));
    }

    /// 이 쌍·파일에 마지막으로 경고를 보낸 시각(함수와 상관없이 가장 최근). 쌍의 순서는 상관없다.
    pub fn last_warned(&self, a: &SessionKey, b: &SessionKey, file: &str) -> Option<u64> {
        let (a, b) = ordered(a, b);
        self.sent
            .get(&(a, b, file.to_string()))
            .and_then(|m| m.values().max().copied())
    }
}

/// 에이전트에게 넣을 경고 문구(영어). `app_name`은 머리글에 쓴다(`⚠ busypets:`).
pub fn warning_text(w: &Warning, app_name: &str) -> String {
    let agent = w.other.agent.as_str();
    let tag = &w.other_tag;
    let file = &w.file;
    if w.same_worktree {
        return format!(
            "⚠ {app_name}: Another agent is editing {file} in this same working directory ({agent} · {tag}). Your edits can overwrite each other. Re-read the file right before editing and keep changes small."
        );
    }
    let (first, likely) = if w.level >= 3 {
        // 이미 확정이므로 "가능성이 높다" 문장은 넣지 않는다.
        (
            "A merge conflict with another agent is already certain.",
            "",
        )
    } else {
        (
            "Another agent is editing the same function.",
            " A merge conflict is likely.",
        )
    };
    // 함수를 모르는 3단계(머지 충돌 확정)는 파일만 적는다.
    let what = match &w.function {
        Some(f) => format!("`{f}()` in {file}"),
        None => file.clone(),
    };
    format!(
        "⚠ {app_name}: {first} {agent} · {tag} is changing {what}.{likely} Narrow your change or check their work first: git -C {} diff -- {file}",
        w.other_worktree.display()
    )
}
