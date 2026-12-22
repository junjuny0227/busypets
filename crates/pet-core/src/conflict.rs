//! 충돌 판단. 세션들이 건드린 범위(`Touch`)를 비교해 단계(1–3)를 정한다(스펙 6.4, 8-1, 8-2).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::event::SessionKey;

/// 세션 하나가 수정한 범위 하나.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Touch {
    pub key: SessionKey,
    /// git common dir. 같은 값끼리만 비교한다.
    pub repo_id: String,
    pub worktree: PathBuf,
    pub branch: Option<String>,
    /// 레포 루트 기준 상대 경로.
    pub file: String,
    pub lines: Option<(u32, u32)>,
    pub function: Option<String>,
    pub at_ms: u64,
    /// 이 수정이 이미 HEAD에 들어간 worktree. 그 worktree의 수정과는 겹치지 않는다(스펙 6.4 "해제").
    #[serde(default)]
    pub merged_into: Vec<PathBuf>,
}

/// 기본 무시 목록. 어느 폴더에 있든 파일 이름으로 맞는다.
pub const DEFAULT_IGNORE: [&str; 10] = [
    "Cargo.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
    "go.sum",
    "poetry.lock",
    "uv.lock",
    "Gemfile.lock",
];

/// 충돌 판단에서 뺄 파일의 glob 목록.
///
/// `/`가 없는 glob은 파일 이름(마지막 경로 조각)에 맞추고, `/`가 있으면 레포 루트 기준 경로 전체에 맞춘다.
/// `*`와 `?`는 `/`를 넘지 않고, `**`는 넘는다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IgnoreRules {
    pub globs: Vec<String>,
}

impl Default for IgnoreRules {
    fn default() -> Self {
        Self {
            globs: DEFAULT_IGNORE.iter().map(|s| s.to_string()).collect(),
        }
    }
}

impl IgnoreRules {
    /// `file`(레포 루트 기준 상대 경로)이 무시 목록에 걸리는가.
    pub fn is_ignored(&self, file: &str) -> bool {
        let file = file.trim_start_matches("./");
        let name = file.rsplit('/').next().unwrap_or(file);
        self.globs.iter().any(|g| {
            let g = g.trim_start_matches("./").trim_start_matches('/');
            let subject = if g.contains('/') { file } else { name };
            glob_regex(g).is_some_and(|re| re.is_match(subject))
        })
    }
}

/// glob을 정규식으로 바꾼다. 잘못된 glob은 아무것도 맞추지 않는다.
fn glob_regex(glob: &str) -> Option<Regex> {
    let mut re = String::from("^");
    let chars: Vec<char> = glob.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '*' if chars.get(i + 1) == Some(&'*') => {
                // `**/`는 0개 이상의 폴더, 그 밖의 `**`는 무엇이든.
                if chars.get(i + 2) == Some(&'/') {
                    re.push_str("(?:.*/)?");
                    i += 3;
                } else {
                    re.push_str(".*");
                    i += 2;
                }
                continue;
            }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
        i += 1;
    }
    re.push('$');
    Regex::new(&re).ok()
}

/// 두 세션 사이의 파일 하나에 대한 충돌.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    pub a: SessionKey,
    /// 항상 `a < b`.
    pub b: SessionKey,
    pub file: String,
    /// 2단계 이상이고 같은 함수가 겹칠 때 그 함수.
    pub function: Option<String>,
    pub level: u8,
    pub same_worktree: bool,
}

/// 두 Touch(서로 다른 세션, 같은 레포, 같은 파일)의 단계와 겹친 함수.
/// 머지 충돌 확정(3단계)은 여기서 보지 않는다.
pub(crate) fn pair_level(x: &Touch, y: &Touch) -> (u8, Option<String>, bool) {
    let same_worktree = x.worktree == y.worktree;
    // 한쪽이라도 함수를 모르면 같은 함수로 보지 않는다(애매하면 낮은 단계).
    let shared = match (&x.function, &y.function) {
        (Some(f), Some(g)) if f == g => Some(f.clone()),
        _ => None,
    };
    let mut level = if shared.is_some() { 2 } else { 1 };
    if same_worktree {
        // 같은 폴더는 서로 덮어쓰므로 같은 파일만으로 최소 2단계.
        level = level.max(2);
    }
    (level, shared, same_worktree)
}

/// 두 Touch가 같은 범위를 비교할 대상인가(다른 세션, 같은 레포, 같은 파일, 아직 머지되지 않음).
pub fn comparable(x: &Touch, y: &Touch) -> bool {
    x.key != y.key
        && x.repo_id == y.repo_id
        && x.file == y.file
        && !x.merged_into.contains(&y.worktree)
        && !y.merged_into.contains(&x.worktree)
}

/// 모든 Touch 쌍을 비교해 (세션 쌍, 파일)마다 충돌 하나를 만든다. 결과는 (a, b, file) 순.
///
/// `confirmed`는 `git merge-tree`가 실제 충돌을 확인한 (a, b, file)이다(a < b). 겹친 파일이 여기 있으면 3단계.
pub fn detect(
    touches: &[Touch],
    ignore: &IgnoreRules,
    confirmed: &HashSet<(SessionKey, SessionKey, String)>,
) -> Vec<Conflict> {
    let mut found: BTreeMap<(SessionKey, SessionKey, String), Conflict> = BTreeMap::new();
    let mut ignored: HashMap<&str, bool> = HashMap::new();
    for (i, x) in touches.iter().enumerate() {
        for y in &touches[i + 1..] {
            if !comparable(x, y) {
                continue;
            }
            if *ignored
                .entry(x.file.as_str())
                .or_insert_with(|| ignore.is_ignored(&x.file))
            {
                continue;
            }
            let (a, b) = if x.key < y.key {
                (&x.key, &y.key)
            } else {
                (&y.key, &x.key)
            };
            let (mut level, function, same_worktree) = pair_level(x, y);
            let id = (a.clone(), b.clone(), x.file.clone());
            if confirmed.contains(&id) {
                level = 3;
            }
            let candidate = Conflict {
                a: a.clone(),
                b: b.clone(),
                file: x.file.clone(),
                function,
                level,
                same_worktree,
            };
            match found.get_mut(&id) {
                None => {
                    found.insert(id, candidate);
                }
                Some(cur) => {
                    let same_worktree = cur.same_worktree || candidate.same_worktree;
                    // 높은 단계를 남긴다. 같으면 함수 이름이 있는 쪽, 그다음 이름 순(결과가 입력 순서에 흔들리지 않게).
                    let better = (candidate.level, candidate.function.is_some())
                        > (cur.level, cur.function.is_some())
                        || (candidate.level == cur.level
                            && candidate.function.is_some()
                            && cur.function.is_some()
                            && candidate.function < cur.function);
                    if better {
                        *cur = candidate;
                    }
                    cur.same_worktree = same_worktree;
                }
            }
        }
    }
    found.into_values().collect()
}

/// 세션별 가장 높은 충돌 단계.
pub fn levels_by_session(conflicts: &[Conflict]) -> HashMap<SessionKey, u8> {
    let mut levels: HashMap<SessionKey, u8> = HashMap::new();
    for c in conflicts {
        for k in [&c.a, &c.b] {
            let l = levels.entry(k.clone()).or_insert(0);
            *l = (*l).max(c.level);
        }
    }
    levels
}
