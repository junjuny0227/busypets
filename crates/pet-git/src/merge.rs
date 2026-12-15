//! 커밋하지 않은 변경까지 넣은 머지 충돌 확인(충돌 3단계). 계획 1 질문 9, 스펙 6.4.

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{GitError, git_command};

/// 임시 index 이름의 프로세스 안 순번. 앱 안에서 계산이 겹쳐도 이름이 겹치지 않는다.
static TEMP_INDEX_SEQ: AtomicU64 = AtomicU64::new(0);

const SNAPSHOT_MESSAGE: &str = "busypets snapshot";
const SNAPSHOT_NAME: &str = "busypets";
const SNAPSHOT_EMAIL: &str = "busypets@example.invalid";

/// 두 worktree의 커밋하지 않은 변경(새 파일 포함)을 합쳤을 때 충돌하는 파일(레포 루트 기준).
/// 깨끗하면 빈 목록. git 오류(`merge-tree` 종료 코드 2 이상 포함)는 충돌이 아니라 `Err`다.
/// 사용자의 실제 index와 작업 파일은 바꾸지 않는다.
pub fn merge_conflict_files(wt_a: &Path, wt_b: &Path) -> Result<Vec<String>, GitError> {
    // 1–2. worktree마다 임시 index로 스냅샷 커밋
    let (commit_a, head_a) = snapshot(wt_a)?;
    let (commit_b, head_b) = snapshot(wt_b)?;
    // 3. 두 HEAD의 merge-base
    let base = stdout(run(wt_a, &["merge-base", &head_a, &head_b], None)?)?;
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

/// worktree 상태를 HEAD 위의 임시 커밋으로 만든다. (스냅샷 커밋, HEAD)를 돌려준다.
fn snapshot(wt: &Path) -> Result<(String, String), GitError> {
    let not_repo = |_| GitError::NotRepo(wt.to_path_buf());
    let head = stdout(run(wt, &["rev-parse", "--verify", "HEAD"], None)?).map_err(not_repo)?;
    let index = stdout(run(
        wt,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
        None,
    )?)
    .map_err(not_repo)?;
    let index = PathBuf::from(index);

    // 실제 index 옆에 pid + 순번 이름으로 복사한다
    let seq = TEMP_INDEX_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = format!("busypets-index-{}-{seq}", std::process::id());
    let temp = TempIndex(index.with_file_name(name));
    std::fs::copy(&index, &temp.0)?;

    stdout(run(wt, &["add", "-A"], Some(&temp.0))?)?;
    let tree = stdout(run(wt, &["write-tree"], Some(&temp.0))?)?;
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
    )?)?;
    Ok((commit, head))
}

/// git을 실행한다. 실행 자체가 실패할 때만 `Err`이고 종료 코드는 호출한 쪽이 본다.
fn run(dir: &Path, args: &[&str], index: Option<&Path>) -> Result<Output, GitError> {
    let mut cmd = git_command(dir);
    cmd.args(args)
        .env("GIT_AUTHOR_NAME", SNAPSHOT_NAME)
        .env("GIT_AUTHOR_EMAIL", SNAPSHOT_EMAIL)
        .env("GIT_COMMITTER_NAME", SNAPSHOT_NAME)
        .env("GIT_COMMITTER_EMAIL", SNAPSHOT_EMAIL);
    if let Some(index) = index {
        cmd.env("GIT_INDEX_FILE", index);
    }
    Ok(cmd.output()?)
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
