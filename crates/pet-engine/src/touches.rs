//! 세션들이 수정한 범위(Touch) 저장소와 파일별 tree-sitter 결과 캐시.
//!
//! 수정 직전 경고는 hook 마감(90ms) 안에 답해야 하므로 git과 tree-sitter를 부르지 않는다.
//! 그래서 수정이 끝날 때(ToolEnd) 파일의 함수 범위를 미리 계산해 두고, 수정 직전에는
//! 이 캐시와 파일 읽기만으로 판단한다.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pet_core::conflict::Touch;
use pet_core::event::SessionKey;
use pet_git::{FunctionSpan, RepoInfo, function_spans, innermost_function, locate_lines};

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

    /// `keep`이 false인 Touch를 지운다.
    pub fn retain(&mut self, keep: impl Fn(&Touch) -> bool) {
        self.touches.retain(|t| keep(t));
    }

    /// `checked`의 `merged_into`를 옮긴다. 그 사이 다시 기록된 Touch(시각이 다르다)는 그대로 둔다.
    pub fn set_merged(&mut self, checked: &[Touch]) {
        for t in &mut self.touches {
            if let Some(c) = checked.iter().find(|c| {
                c.at_ms == t.at_ms
                    && c.key == t.key
                    && c.worktree == t.worktree
                    && c.file == t.file
                    && c.function == t.function
            }) {
                t.merged_into.clone_from(&c.merged_into);
            }
        }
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

/// 파일 하나의 tree-sitter 결과.
#[derive(Clone, Debug)]
pub struct FileFunctions {
    pub len: u64,
    pub modified: Option<SystemTime>,
    pub content: String,
    /// 이름 있는 함수의 줄 범위(`pet_git::function_spans`, 파싱 한 번). 지원하지 않는 언어는 None.
    pub spans: Option<Vec<FunctionSpan>>,
}

impl FileFunctions {
    /// 파일을 읽어 함수 범위를 계산한다(tree-sitter, 호출한 쪽이 잠금 밖에서 부른다). 줄 수 상한은 없다.
    pub fn compute(path: &Path) -> Option<FileFunctions> {
        let meta = std::fs::metadata(path).ok()?;
        let content = std::fs::read_to_string(path).ok()?;
        let spans = function_spans(path, &content);
        Some(FileFunctions {
            len: meta.len(),
            modified: meta.modified().ok(),
            content,
            spans,
        })
    }

    /// `content`가 캐시한 내용과 같을 때만 `range`(1부터, 양끝 포함)의 함수를 답한다.
    /// 범위의 줄마다 가장 안쪽의 이름 있는 함수를 골라, 하나로만 모이면 그 이름,
    /// 둘 이상이거나 없으면 None(애매하면 낮은 단계).
    pub fn function_at(&self, content: &str, range: (u32, u32)) -> Option<String> {
        if self.content != content {
            return None;
        }
        let spans = self.spans.as_ref()?;
        let (s, e) = range;
        if s == 0 || e < s {
            return None;
        }
        // 범위와 겹치는 span만 남긴다(문서 순서 유지: `innermost_function`의 전제).
        let near: Vec<FunctionSpan> = spans
            .iter()
            .filter(|sp| sp.end >= s && sp.start <= e)
            .cloned()
            .collect();
        let names: BTreeSet<&str> = (s..=e)
            .filter_map(|l| innermost_function(&near, (l, l)))
            .collect();
        if names.len() == 1 {
            names.into_iter().next().map(str::to_string)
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

    /// 캐시한 내용에서 `text`가 있는 줄의 함수(수정 뒤 경고용: 캐시는 보통 수정 전 내용이다).
    /// 캐시가 없거나 `text`가 캐시한 내용에 없으면 None.
    pub fn function_of_text(&self, path: &Path, text: &str) -> Option<String> {
        let f = self.files.get(path)?;
        let lines = locate_lines(&f.content, text)?;
        f.function_at(&f.content, lines)
    }

    /// `keep`이 false인 경로를 지운다.
    pub fn retain(&mut self, keep: impl Fn(&Path) -> bool) {
        self.files.retain(|p, _| keep(p));
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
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
