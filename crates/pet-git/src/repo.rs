//! 레포 정보: 루트, 공유 git 디렉터리(worktree 공통), 레포 이름, 브랜치와 경로 정규화.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;

use crate::git_command;

/// 레포 정보 캐시 유지 시간. 브랜치가 바뀔 수 있어 짧게 둔다.
const CACHE_MS: u64 = 5_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoInfo {
    /// 작업 트리 루트(정규 경로).
    pub root: PathBuf,
    /// worktree들이 공유하는 git 디렉터리(정규 경로).
    pub common_dir: PathBuf,
    /// `common_dir`의 정규 경로 문자열. 같은 레포의 worktree는 같은 값이다.
    pub repo_id: String,
    /// 원래 레포 폴더 이름(linked worktree 폴더 이름이 아니다).
    pub repo_name: String,
    /// 현재 브랜치. detached HEAD면 None.
    pub branch: Option<String>,
}

/// `cwd`가 속한 레포 정보. git 저장소가 아니거나 git을 실행하지 못하면 None.
pub fn repo_info(cwd: &Path) -> Option<RepoInfo> {
    let out = git_command(cwd)
        .args([
            "rev-parse",
            "--path-format=absolute",
            "--show-toplevel",
            "--git-common-dir",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    let mut lines = text.lines();
    let root = Path::new(lines.next()?).canonicalize().ok()?;
    let common_dir = Path::new(lines.next()?).canonicalize().ok()?;
    let repo_name = repo_name(&common_dir)?;
    Some(RepoInfo {
        repo_id: common_dir.to_string_lossy().into_owned(),
        root,
        common_dir,
        repo_name,
        branch: branch(cwd),
    })
}

// 일반 레포는 `<폴더>/.git`이므로 폴더 이름, bare 레포는 `<이름>.git`에서 `.git`을 뗀 이름.
fn repo_name(common_dir: &Path) -> Option<String> {
    let name = common_dir.file_name()?.to_string_lossy();
    if name == ".git" {
        return Some(
            common_dir
                .parent()?
                .file_name()?
                .to_string_lossy()
                .into_owned(),
        );
    }
    Some(name.strip_suffix(".git").unwrap_or(&name).to_string())
}

fn branch(cwd: &Path) -> Option<String> {
    let out = git_command(cwd)
        .args(["symbolic-ref", "--short", "-q", "HEAD"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let name = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// `file`의 레포 루트 기준 상대 경로(`/` 구분). symlink, `.`, `..`를 풀고, 상대 경로는 `root` 기준으로 본다.
/// 아직 없는 파일은 존재하는 가장 가까운 상위 폴더를 정규화하고 나머지를 붙인다. 레포 밖이거나 루트 자신이면 None.
pub fn relative_path(root: &Path, file: &Path) -> Option<String> {
    let root = root.canonicalize().ok()?;
    let file = if file.is_absolute() {
        file.to_path_buf()
    } else {
        root.join(file)
    };
    let file = resolve(&file)?;
    let rel = file.strip_prefix(&root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

// 존재하는 가장 긴 앞부분을 canonicalize하고, 남은 부분은 `.`/`..`를 글자 그대로 푼다.
fn resolve(path: &Path) -> Option<PathBuf> {
    let comps: Vec<Component> = path.components().collect();
    for split in (1..=comps.len()).rev() {
        let head: PathBuf = comps[..split].iter().collect();
        if let Ok(mut base) = head.canonicalize() {
            for c in &comps[split..] {
                match c {
                    Component::CurDir => {}
                    Component::ParentDir => {
                        if !base.pop() {
                            return None;
                        }
                    }
                    Component::Normal(n) => base.push(n),
                    Component::RootDir | Component::Prefix(_) => return None,
                }
            }
            return Some(base);
        }
    }
    None
}

/// `rel`(레포 루트 기준)이 `.gitignore` 등에 걸리는지(`git check-ignore -q`). 판단할 수 없으면 false.
pub fn is_ignored(root: &Path, rel: &str) -> bool {
    git_command(root)
        .args(["check-ignore", "-q", "--", rel])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// cwd별 레포 정보 캐시. 레포가 아니라는 결과(None)도 같은 시간 동안 기억한다.
#[derive(Debug, Default)]
pub struct RepoCache {
    entries: HashMap<PathBuf, (u64, Option<RepoInfo>)>,
}

impl RepoCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// 마지막 조회에서 5,000ms 안이면 캐시된 값, 아니면 다시 조회한다.
    pub fn get(&mut self, cwd: &Path, now_ms: u64) -> Option<RepoInfo> {
        if let Some((at, info)) = self.entries.get(cwd)
            && now_ms.saturating_sub(*at) < CACHE_MS
        {
            return info.clone();
        }
        let info = repo_info(cwd);
        self.entries
            .insert(cwd.to_path_buf(), (now_ms, info.clone()));
        info
    }
}
