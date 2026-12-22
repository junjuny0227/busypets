//! 레포 정보: 루트, 공유 git 디렉터리(worktree 공통), 레포 이름, 브랜치와 경로 정규화.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use crate::{GitError, git_command, query};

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
    let mut cmd = git_command(cwd);
    cmd.args([
        "rev-parse",
        "--path-format=absolute",
        "--show-toplevel",
        "--git-common-dir",
    ]);
    let out = query(cmd).ok()?;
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
    let mut cmd = git_command(cwd);
    cmd.args(["symbolic-ref", "--short", "-q", "HEAD"]);
    let out = query(cmd).ok()?;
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
    let mut cmd = git_command(root);
    cmd.args(["check-ignore", "-q", "--", rel]);
    query(cmd).is_ok_and(|o| o.status.success())
}

/// worktree의 HEAD 커밋. 저장소가 아니거나 HEAD가 없거나 git이 실패하면 None.
pub fn head_commit(worktree: &Path) -> Option<String> {
    let mut cmd = git_command(worktree);
    cmd.args(["rev-parse", "--verify", "-q", "HEAD"]);
    let out = query(cmd).ok().filter(|o| o.status.success())?;
    let head = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!head.is_empty()).then_some(head)
}

/// 커밋 `from`에 있는 `rel`(레포 루트 기준)의 작업이 커밋 `into`에 이미 들어 있는가(머지 찾기).
/// `from`이 `into`의 조상이거나(머지, fast-forward), 두 커밋의 파일 내용이 같으면(스쿼시, 체리픽) true.
/// git이 실패하면 `Err`(판단 못 함).
pub fn head_contains(dir: &Path, from: &str, into: &str, rel: &str) -> Result<bool, GitError> {
    let yes_no = |args: &[&str]| {
        let mut cmd = git_command(dir);
        cmd.args(["--no-optional-locks", "--literal-pathspecs"])
            .args(args);
        let out = query(cmd)?;
        match out.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(exit_error(&out)),
        }
    };
    Ok(yes_no(&["merge-base", "--is-ancestor", from, into])?
        || yes_no(&["diff-tree", "-r", "--quiet", from, into, "--", rel])?)
}

/// worktree의 `rel`(레포 루트 기준) 파일이 HEAD와 같은 상태인가(되돌린 수정 찾기).
/// - HEAD에 있는 파일: 작업 파일 내용(clean 필터를 거친 blob 해시)이 HEAD의 blob과 같으면 true.
///   stage만 한 변경도 다르다고 본다. 지운 추적 파일은 HEAD와 다르다(false).
/// - HEAD에 없는 파일(새 파일): 작업 폴더에도 없으면 true, 있으면 false.
///
/// 읽기만 한다(`ls-tree`, `-w` 없는 `hash-object`, `--no-optional-locks`): 사용자 index와 objects를 바꾸지 않는다.
/// 저장소가 아니거나 HEAD가 없거나 git이 실패하면 `Err`(판단 못 함, 되돌렸다고 보지 않는다).
pub fn file_matches_head(worktree: &Path, rel: &str) -> Result<bool, GitError> {
    // HEAD의 blob 해시(없으면 None). `--full-tree`로 경로를 루트 기준으로 본다.
    let mut cmd = git_command(worktree);
    cmd.args([
        "--no-optional-locks",
        "--literal-pathspecs",
        "ls-tree",
        "-z",
        "--full-tree",
        "HEAD",
        "--",
        rel,
    ]);
    let out = query(cmd)?;
    if !out.status.success() {
        return Err(exit_error(&out));
    }
    let listing = String::from_utf8_lossy(&out.stdout);
    let mut in_head = false;
    let mut head_blob = None;
    for entry in listing.split('\0') {
        // `<mode> <type> <oid>\t<path>`
        let Some((meta, path)) = entry.split_once('\t') else {
            continue;
        };
        if path != rel {
            continue;
        }
        in_head = true;
        let mut parts = meta.split(' ');
        if let (Some(_mode), Some("blob"), Some(oid)) = (parts.next(), parts.next(), parts.next()) {
            head_blob = Some(oid.to_string());
        }
    }

    let path = worktree.join(rel);
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(!in_head),
        Err(e) => return Err(GitError::Io(e)),
        Ok(meta) if !meta.is_file() => return Ok(false),
        Ok(_) => {}
    }
    let Some(head_blob) = head_blob else {
        // 새 파일이 아직 있거나, HEAD에서는 파일이 아니었다(폴더, 서브모듈).
        return Ok(false);
    };
    let mut cmd = git_command(worktree);
    cmd.arg("--no-optional-locks")
        .arg("hash-object")
        .arg(format!("--path={rel}"))
        .arg("--")
        .arg(&path);
    let out = query(cmd)?;
    if !out.status.success() {
        return Err(exit_error(&out));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim() == head_blob)
}

fn exit_error(out: &std::process::Output) -> GitError {
    GitError::Exit {
        code: out.status.code(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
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
