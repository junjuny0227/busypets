//! 에이전트 연결부의 공통 틀.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use pet_core::event::{AgentId, CommonEvent};
use pet_ipc::HookRequest;

/// 연결부가 해 줄 수 있는 수준(스펙 6.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capability {
    /// 상태와 수정 직전 경고 모두.
    Full,
    /// 경고를 수정 뒤 PostToolUse 응답으로 전달한다(Antigravity `overwriteResult`).
    PostEditWarning,
    /// 상태는 되지만 경고를 넣을 수 없다.
    NoWarning,
    /// 상태만.
    StateOnly,
}

/// 설치·제거 중 난 오류. 오류가 나면 설정 파일은 바뀌지 않는다.
#[derive(Debug)]
pub enum AgentError {
    /// 파일을 읽거나 쓰지 못했다.
    Io { path: PathBuf, source: io::Error },
    /// 설정 파일이 JSON이 아니거나 `hooks` 모양이 예상과 다르다. 사용자 파일을 덮어쓰지 않으려고 멈춘다.
    InvalidConfig { path: PathBuf, reason: String },
}

impl fmt::Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgentError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            AgentError::InvalidConfig { path, reason } => {
                write!(f, "{}: invalid config: {reason}", path.display())
            }
        }
    }
}

impl std::error::Error for AgentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AgentError::Io { source, .. } => Some(source),
            AgentError::InvalidConfig { .. } => None,
        }
    }
}

impl AgentError {
    pub(crate) fn io(path: &Path, source: io::Error) -> Self {
        AgentError::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn invalid(path: &Path, reason: impl Into<String>) -> Self {
        AgentError::InvalidConfig {
            path: path.to_path_buf(),
            reason: reason.into(),
        }
    }
}

/// 에이전트 하나의 hook payload 해석, 헤드리스 판별, 경고 출력, 설치를 맡는다.
pub trait Connector: Send + Sync {
    fn id(&self) -> AgentId;

    /// `Claude Code`, `Codex CLI`, `Antigravity CLI`, `Copilot CLI`.
    fn display_name(&self) -> &'static str;

    fn capability(&self) -> Capability;

    /// 설정 폴더나 PATH의 실행 파일이 있는가.
    fn detect(&self, home: &Path) -> bool;

    /// 설치 동의 화면에 보여 줄 파일.
    fn config_files(&self, home: &Path) -> Vec<PathBuf>;

    /// 등록하는 모든 이벤트에 `exe`로 만든 명령이 있는가.
    fn is_installed(&self, home: &Path, exe: &Path) -> bool;

    /// 경로와 상관없이 표식 `# busypets-hook`이 든 항목이 하나라도 있는가.
    fn has_entries(&self, home: &Path) -> bool;

    /// 원본을 `<파일>.busypets.bak`으로 백업한 뒤 병합한다. 표식이 든 기존 항목은 새 명령으로 바꾼다.
    /// 이미 같으면 파일을 바꾸지 않는다.
    fn install(&self, home: &Path, exe: &Path) -> Result<(), AgentError>;

    /// 표식이 든 항목만 지운다(실행 파일 경로가 달라도).
    fn uninstall(&self, home: &Path) -> Result<(), AgentError>;

    /// 상태에 쓰지 않는 이벤트는 None. `interactive`는 None으로 두고 엔진이 채운다.
    fn parse(&self, req: &HookRequest, now_ms: u64) -> Option<CommonEvent>;

    /// 헤드리스 판별(질문 3). `parent_args`는 에이전트 프로세스의 명령줄. 모르면 None.
    fn interactive(&self, req: &HookRequest, parent_args: Option<&str>) -> Option<bool>;

    /// 수정 직전 요청인가.
    fn is_pre_edit(&self, req: &HookRequest) -> bool;

    /// 경고를 에이전트에게 돌려줄 hook stdout. `Capability::Full`이면 수정 직전 요청에,
    /// `Capability::PostEditWarning`이면 수정 뒤 요청에 쓴다. 그 밖은 빈 문자열.
    /// 허용·거부 값(`permissionDecision` 등)은 넣지 않는다.
    fn warning_stdout(&self, text: &str, req: &HookRequest) -> String;

    /// 설치 뒤 사용자가 할 일(영어). 없으면 None.
    fn post_install_note(&self) -> Option<&'static str>;
}

/// PATH에 `name` 실행 파일이 있는가(`detect` 도우미).
pub fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            let p = dir.join(name);
            p.is_file() && is_executable(&p)
        })
    })
}

#[cfg(unix)]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_: &Path) -> bool {
    true
}
