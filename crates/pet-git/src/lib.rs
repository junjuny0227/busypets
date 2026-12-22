//! pet-git: 레포 정보, 수정 범위, (Task 7) 감싸는 함수와 머지 충돌 확인.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

pub mod edit;
pub mod enclosing;
pub mod exec;
pub mod merge;
pub mod repo;

pub use edit::locate_lines;
pub use enclosing::{
    Enclosing, FunctionSpan, enclosing_function, function_spans, innermost_function,
};
pub use exec::run_with_deadline;
pub use merge::{merge_conflict_files, merge_supported};
pub use repo::{
    RepoCache, RepoInfo, file_matches_head, head_commit, head_contains, is_ignored, relative_path,
    repo_info,
};

/// 조회 명령(`rev-parse`, `ls-tree` 등) 하나의 마감.
const QUERY_LIMIT: Duration = Duration::from_secs(5);

/// 조회 명령을 [`QUERY_LIMIT`] 안에서 실행한다.
pub(crate) fn query(cmd: Command) -> std::io::Result<Output> {
    run_with_deadline(cmd, QUERY_LIMIT)
}

/// git 호출 오류. 충돌과 구별되는 "판단 못 함"이다.
#[derive(Debug)]
pub enum GitError {
    /// git을 실행하지 못했거나 파일 입출력이 실패했다.
    Io(std::io::Error),
    /// git이 실패 종료 코드로 끝났다. 시그널로 끝나면 `code`는 None이다.
    Exit { code: Option<i32>, stderr: String },
    /// git 저장소가 아니거나 HEAD가 없다.
    NotRepo(PathBuf),
    /// 설치된 git이 이 기능을 지원하지 않는다(머지 확인은 git 2.40 이상). 충돌이 아니다.
    Unsupported(String),
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::Io(e) => write!(f, "git io error: {e}"),
            GitError::Exit { code, stderr } => match code {
                Some(c) => write!(f, "git exited with code {c}: {}", stderr.trim()),
                None => write!(f, "git was killed by a signal: {}", stderr.trim()),
            },
            GitError::NotRepo(p) => write!(f, "not a git repository: {}", p.display()),
            GitError::Unsupported(why) => write!(f, "unsupported git: {why}"),
        }
    }
}

impl std::error::Error for GitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            GitError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for GitError {
    fn from(e: std::io::Error) -> Self {
        GitError::Io(e)
    }
}

/// `dir`에서 도는 git 명령. hook 환경에서 물려받은 저장소 지정 변수가 결과를 바꾸지 않게 지운다.
pub(crate) fn git_command(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir);
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_PREFIX",
    ] {
        cmd.env_remove(var);
    }
    cmd
}
