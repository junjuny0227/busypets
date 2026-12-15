//! 세션들이 수정한 범위(Touch) 저장소와 파일별 tree-sitter 결과 캐시.
//!
//! 수정 직전 경고는 hook 마감(90ms) 안에 답해야 하므로 git과 tree-sitter를 부르지 않는다.
//! 그래서 수정이 끝날 때(ToolEnd) 파일의 줄별 감싸는 함수를 미리 계산해 두고, 수정 직전에는
//! 이 캐시와 파일 읽기만으로 판단한다.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pet_core::conflict::Touch;
use pet_core::event::SessionKey;
use pet_git::{Enclosing, RepoInfo, enclosing_function};

/// 세션별 수정 범위. 같은 (세션, worktree, 파일, 함수)는 최근 것 하나만 둔다.
#[derive(Debug, Default)]
pub struct TouchStore {
    touches: Vec<Touch>,
}

impl TouchStore {
    pub fn record(&mut self, t: Touch) {
        self.touches.retain(|o| {
            !(o.key == t.key
                && o.worktree == t.worktree
                && o.file == t.file
                && o.function == t.function)
        });
        self.touches.push(t);
    }

    pub fn all(&self) -> &[Touch] {
        &self.touches
    }

    /// `keep`이 false인 세션의 Touch를 지운다. 지운 것이 있으면 true.
    pub fn retain_sessions(&mut self, keep: impl Fn(&SessionKey) -> bool) -> bool {
        let before = self.touches.len();
        self.touches.retain(|t| keep(&t.key));
        before != self.touches.len()
    }

    /// 이 레포에서 수정된 파일(레포 루트 기준 상대 경로).
    pub fn files_in_repo(&self, repo_id: &str) -> BTreeSet<String> {
        self.touches
            .iter()
            .filter(|t| t.repo_id == repo_id)
            .map(|t| t.file.clone())
            .collect()
    }
}

/// 줄별 감싸는 함수를 계산할 파일 크기 상한(줄). 지금 `pet-git`은 범위 하나씩만 답하므로
/// 줄마다 한 번 파싱한다. 큰 파일은 계산하지 않고 수정 직전 판단에서 함수 None(1단계)으로 본다.
pub const MAX_TABLE_LINES: usize = 1000;

/// 파일 하나의 tree-sitter 결과.
#[derive(Clone, Debug)]
pub struct FileFunctions {
    pub len: u64,
    pub modified: Option<SystemTime>,
    pub content: String,
    /// `lines[i]`는 i+1번째 줄을 감싸는 이름 있는 함수. 지원하지 않는 언어나 큰 파일은 None.
    pub lines: Option<Vec<Option<String>>>,
}

impl FileFunctions {
    /// 파일을 읽어 줄별 감싸는 함수를 계산한다(tree-sitter, 호출한 쪽이 잠금 밖에서 부른다).
    pub fn compute(path: &Path) -> Option<FileFunctions> {
        let meta = std::fs::metadata(path).ok()?;
        let content = std::fs::read_to_string(path).ok()?;
        let n = content.lines().count();
        let lines = if n == 0
            || n > MAX_TABLE_LINES
            || enclosing_function(path, &content, (1, 1)) == Enclosing::Unsupported
        {
            None
        } else {
            Some(
                (1..=n as u32)
                    .map(|l| match enclosing_function(path, &content, (l, l)) {
                        Enclosing::Function(name) => Some(name),
                        _ => None,
                    })
                    .collect(),
            )
        };
        Some(FileFunctions {
            len: meta.len(),
            modified: meta.modified().ok(),
            content,
            lines,
        })
    }

    /// `content`가 캐시한 내용과 같을 때만 `range`(1부터, 양끝 포함)의 함수를 답한다.
    /// 범위의 줄들이 이름 있는 함수 하나로만 모이면 그 이름, 둘 이상이거나 없으면 None(애매하면 낮은 단계).
    pub fn function_at(&self, content: &str, range: (u32, u32)) -> Option<String> {
        if self.content != content {
            return None;
        }
        let lines = self.lines.as_ref()?;
        let (s, e) = range;
        if s == 0 || e < s {
            return None;
        }
        let names: BTreeSet<&String> = lines
            .get(s as usize - 1..(e as usize).min(lines.len()))?
            .iter()
            .flatten()
            .collect();
        if names.len() == 1 {
            names.into_iter().next().cloned()
        } else {
            None
        }
    }
}

/// 절대 경로별 tree-sitter 결과 캐시.
#[derive(Debug, Default)]
pub struct FunctionCache {
    files: HashMap<PathBuf, FileFunctions>,
}

impl FunctionCache {
    /// 캐시가 없거나 파일 크기·수정 시각이 달라졌으면 true(다시 계산할 대상).
    pub fn is_stale(&self, path: &Path) -> bool {
        let Some(cached) = self.files.get(path) else {
            return true;
        };
        match std::fs::metadata(path) {
            Ok(meta) => meta.len() != cached.len || meta.modified().ok() != cached.modified,
            Err(_) => true,
        }
    }

    pub fn insert(&mut self, path: PathBuf, f: FileFunctions) {
        self.files.insert(path, f);
    }

    pub fn function_at(&self, path: &Path, content: &str, range: (u32, u32)) -> Option<String> {
        self.files.get(path)?.function_at(content, range)
    }

    /// `keep`이 false인 경로를 지운다.
    pub fn retain(&mut self, keep: impl Fn(&Path) -> bool) {
        self.files.retain(|p, _| keep(p));
    }
}

/// git을 실행하지 않고 파일만 읽어 레포 정보를 구한다(수정 직전 경로용).
/// `pet_git::repo_info`와 같은 `root`, `repo_id`(공유 git 디렉터리의 정규 경로), `repo_name`, `branch`를 낸다.
pub fn repo_info_from_files(cwd: &Path) -> Option<RepoInfo> {
    let cwd = cwd.canonicalize().ok()?;
    for dir in cwd.ancestors() {
        let dot_git = dir.join(".git");
        let Ok(meta) = std::fs::metadata(&dot_git) else {
            continue;
        };
        let git_dir = if meta.is_dir() {
            dot_git
        } else {
            // linked worktree: `.git` 파일의 `gitdir: <경로>`
            let text = std::fs::read_to_string(&dot_git).ok()?;
            let p = Path::new(text.trim().strip_prefix("gitdir:")?.trim());
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                dir.join(p)
            }
        };
        let common_dir = match std::fs::read_to_string(git_dir.join("commondir")) {
            Ok(rel) => {
                let p = Path::new(rel.trim());
                if p.is_absolute() {
                    p.to_path_buf()
                } else {
                    git_dir.join(p)
                }
            }
            Err(_) => git_dir.clone(),
        }
        .canonicalize()
        .ok()?;
        let name = common_dir.file_name()?.to_string_lossy().into_owned();
        let repo_name = if name == ".git" {
            common_dir
                .parent()?
                .file_name()?
                .to_string_lossy()
                .into_owned()
        } else {
            name.strip_suffix(".git").unwrap_or(&name).to_string()
        };
        let branch = std::fs::read_to_string(git_dir.join("HEAD"))
            .ok()
            .and_then(|h| {
                h.trim()
                    .strip_prefix("ref: refs/heads/")
                    .map(str::to_string)
            });
        return Some(RepoInfo {
            root: dir.to_path_buf(),
            repo_id: common_dir.to_string_lossy().into_owned(),
            common_dir,
            repo_name,
            branch,
        });
    }
    None
}
