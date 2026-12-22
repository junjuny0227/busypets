//! 커밋하지 않은 변경까지 넣은 머지 충돌 확인(충돌 3단계). 계획 1 질문 9, 스펙 6.4.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::{GitError, git_command, query, run_with_deadline};

/// 스냅샷·머지 명령 하나의 마감. 큰 레포의 `add -A`는 조회보다 오래 걸린다.
const MERGE_LIMIT: Duration = Duration::from_secs(30);

/// 임시 index·object 폴더 이름의 프로세스 안 순번. 앱 안에서 계산이 겹쳐도 이름이 겹치지 않는다.
static TEMP_INDEX_SEQ: AtomicU64 = AtomicU64::new(0);

const SNAPSHOT_MESSAGE: &str = "busypets snapshot";
const SNAPSHOT_NAME: &str = "busypets";
const SNAPSHOT_EMAIL: &str = "busypets@example.invalid";
/// 스냅샷 커밋의 고정 시각(1970-01-01 UTC). 같은 상태는 같은 커밋 해시가 된다.
const SNAPSHOT_DATE: &str = "@0 +0000";

/// `merge-tree --write-tree --merge-base`가 생긴 git 버전.
const MIN_GIT: (u32, u32) = (2, 40);

/// `git version` 출력(끝 공백 제외). 실행하지 못하면 None. 프로세스에서 한 번만 묻는다.
fn git_version_text() -> Option<&'static str> {
    static VERSION: OnceLock<Option<String>> = OnceLock::new();
    VERSION
        .get_or_init(|| {
            let mut cmd = Command::new("git");
            cmd.arg("version");
            let out = query(cmd).ok()?;
            out.status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        })
        .as_deref()
}

/// `git version 2.39.5 (Apple Git-154)` → (2, 39).
fn parse_git_version(text: &str) -> Option<(u32, u32)> {
    let ver = text
        .strip_prefix("git version ")?
        .split_whitespace()
        .next()?;
    let mut parts = ver.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

/// 설치된 git으로 머지 확인(`merge_conflict_files`)을 할 수 있는지. git 2.40 이상이어야 한다.
/// git을 실행하지 못하거나 버전을 읽지 못하면 false. 결과는 프로세스 안에서 캐시한다.
pub fn merge_supported() -> bool {
    git_version_text()
        .and_then(parse_git_version)
        .is_some_and(|v| v >= MIN_GIT)
}

/// 두 worktree의 커밋하지 않은 변경(새 파일 포함)을 합쳤을 때 충돌하는 파일(레포 루트 기준).
/// 깨끗하면 빈 목록. git 오류(`merge-tree` 종료 코드 2 이상 포함)는 충돌이 아니라 `Err`다.
/// 사용자의 실제 index와 작업 파일은 바꾸지 않는다.
pub fn merge_conflict_files(wt_a: &Path, wt_b: &Path) -> Result<Vec<String>, GitError> {
    if !merge_supported() {
        return Err(GitError::Unsupported(format!(
            "merge check needs git >= {}.{} (`merge-tree --write-tree --merge-base`), found: {}",
            MIN_GIT.0,
            MIN_GIT.1,
            git_version_text().unwrap_or("unknown"),
        )));
    }
    // 0. 새 객체는 임시 object 폴더에만 쓰고, 두 저장소의 실제 objects는 읽기만 한다
    let real_a = objects_dir(wt_a)?;
    let real_b = objects_dir(wt_b)?;
    let odb = TempObjects::new(&[real_a, real_b])?;
    // 1–2. worktree마다 임시 index로 스냅샷 커밋
    let (commit_a, head_a) = snapshot(wt_a, &odb)?;
    let (commit_b, head_b) = snapshot(wt_b, &odb)?;
    // 3. 두 HEAD의 merge-base
    let base = stdout(run(wt_a, &["merge-base", &head_a, &head_b], None, &odb)?)?;
    // 4. merge-tree: 0 깨끗함, 1 충돌, 그 밖은 오류
    let out = run(
        wt_a,
        &[
            "-c",
            "core.quotePath=false",
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--merge-base",
            &base,
            &commit_a,
            &commit_b,
        ],
        None,
        &odb,
    )?;
    match out.status.code() {
        Some(0) => Ok(Vec::new()),
        Some(1) => {
            // 첫 줄은 트리, 이어지는 줄(빈 줄 전까지)이 충돌 파일
            let text = String::from_utf8_lossy(&out.stdout);
            Ok(text
                .lines()
                .skip(1)
                .take_while(|l| !l.is_empty())
                .map(str::to_string)
                .collect())
        }
        code => Err(GitError::Exit {
            code,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }),
    }
}

/// 성공·실패와 상관없이 drop 때 지우는 임시 index.
struct TempIndex(PathBuf);

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// 한 번의 확인 동안만 쓰는 object 폴더(시스템 임시 폴더 아래). 스냅샷 blob·tree·commit과
/// merge-tree 결과 트리는 여기에만 쓰여 사용자 저장소의 object DB에 쌓이지 않는다.
/// 실제 objects는 alternates로 읽는다. 성공·실패와 상관없이 drop 때 통째로 지운다.
struct TempObjects {
    dir: PathBuf,
    alternates: String,
}

impl TempObjects {
    fn new(real: &[PathBuf]) -> Result<TempObjects, GitError> {
        let seq = TEMP_INDEX_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("busypets-objects-{}-{seq}", std::process::id()));
        // 같은 pid의 죽은 프로세스가 남긴 폴더가 있으면 지우고 새로 만든다
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let mut seen = Vec::new();
        for path in real {
            if !seen.contains(path) {
                seen.push(path.clone());
            }
        }
        // 항목은 C 방식으로 인용한다(경로의 `:`·`"`·`\` 안전)
        let alternates = seen
            .iter()
            .map(|p| {
                let s = p.to_string_lossy();
                format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
            })
            .collect::<Vec<_>>()
            .join(":");
        Ok(TempObjects { dir, alternates })
    }
}

impl Drop for TempObjects {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// worktree가 읽고 쓰는 실제 objects 폴더(linked worktree면 공통 폴더의 것).
fn objects_dir(wt: &Path) -> Result<PathBuf, GitError> {
    let mut cmd = git_command(wt);
    cmd.args([
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "objects",
    ]);
    let path = stdout(query(cmd)?).map_err(|_| GitError::NotRepo(wt.to_path_buf()))?;
    Ok(PathBuf::from(path))
}

/// worktree 상태를 HEAD 위의 임시 커밋으로 만든다. (스냅샷 커밋, HEAD)를 돌려준다.
fn snapshot(wt: &Path, odb: &TempObjects) -> Result<(String, String), GitError> {
    let not_repo = |_| GitError::NotRepo(wt.to_path_buf());
    let head = stdout(run(wt, &["rev-parse", "--verify", "HEAD"], None, odb)?).map_err(not_repo)?;
    let index = stdout(run(
        wt,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
        None,
        odb,
    )?)
    .map_err(not_repo)?;
    let index = PathBuf::from(index);

    // 실제 index 옆에 pid + 순번 이름으로 복사한다
    let seq = TEMP_INDEX_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = format!("busypets-index-{}-{seq}", std::process::id());
    let temp = TempIndex(index.with_file_name(name));
    std::fs::copy(&index, &temp.0)?;
    // 원본의 수정 시각을 지킨다(Linux의 복사는 새로 찍는다). git은 index보다 먼저 고친 파일만 크기와 시각으로
    // 비교하므로, 복사본이 더 새것이면 index를 쓴 바로 그 초에 같은 크기로 고친 파일을 놓친다.
    let written = std::fs::metadata(&index)?.modified()?;
    std::fs::File::options()
        .write(true)
        .open(&temp.0)?
        .set_modified(written)?;

    stdout(run(wt, &["add", "-A"], Some(&temp.0), odb)?)?;
    let tree = stdout(run(wt, &["write-tree"], Some(&temp.0), odb)?)?;
    let commit = stdout(run(
        wt,
        &[
            "commit-tree",
            "--no-gpg-sign",
            &tree,
            "-p",
            &head,
            "-m",
            SNAPSHOT_MESSAGE,
        ],
        None,
        odb,
    )?)?;
    Ok((commit, head))
}

/// git을 실행한다. 실행 자체가 실패할 때만 `Err`이고 종료 코드는 호출한 쪽이 본다.
/// 새 객체는 `odb`에만 쓴다. 날짜를 고정해 같은 상태는 같은 해시가 된다.
fn run(
    dir: &Path,
    args: &[&str],
    index: Option<&Path>,
    odb: &TempObjects,
) -> Result<Output, GitError> {
    let mut cmd = git_command(dir);
    cmd.args(args)
        .env("GIT_AUTHOR_NAME", SNAPSHOT_NAME)
        .env("GIT_AUTHOR_EMAIL", SNAPSHOT_EMAIL)
        .env("GIT_AUTHOR_DATE", SNAPSHOT_DATE)
        .env("GIT_COMMITTER_NAME", SNAPSHOT_NAME)
        .env("GIT_COMMITTER_EMAIL", SNAPSHOT_EMAIL)
        .env("GIT_COMMITTER_DATE", SNAPSHOT_DATE)
        .env("GIT_OBJECT_DIRECTORY", &odb.dir)
        .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &odb.alternates);
    if let Some(index) = index {
        cmd.env("GIT_INDEX_FILE", index);
    }
    Ok(run_with_deadline(cmd, MERGE_LIMIT)?)
}

/// 종료 코드 0이면 끝 공백을 뗀 stdout, 아니면 `GitError::Exit`.
fn stdout(out: Output) -> Result<String, GitError> {
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
    } else {
        Err(GitError::Exit {
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_version_parsed_and_compared() {
        let v = |t| parse_git_version(t);
        assert_eq!(v("git version 2.34.1"), Some((2, 34)));
        assert_eq!(v("git version 2.54.0 (Apple Git-157)"), Some((2, 54)));
        assert_eq!(v("git version 2.45.2.windows.1"), Some((2, 45)));
        assert_eq!(v("not git"), None);
        assert_eq!(v("git version x.y"), None);
        assert!(v("git version 2.39.5").unwrap() < MIN_GIT);
        assert!(v("git version 2.40.0").unwrap() >= MIN_GIT);
        assert!(v("git version 3.0.0").unwrap() >= MIN_GIT);
    }
}
