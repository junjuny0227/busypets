//! 에이전트별 hook payload를 연결부가 바꿔 넣는 공통 이벤트.

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// 지원하는 에이전트. 문자열 id는 `claude`, `codex`, `antigravity`, `copilot`이다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentId {
    Claude,
    Codex,
    Antigravity,
    Copilot,
}

impl AgentId {
    /// 모든 에이전트(정렬 순서).
    pub const ALL: [AgentId; 4] = [
        AgentId::Claude,
        AgentId::Codex,
        AgentId::Antigravity,
        AgentId::Copilot,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AgentId::Claude => "claude",
            AgentId::Codex => "codex",
            AgentId::Antigravity => "antigravity",
            AgentId::Copilot => "copilot",
        }
    }
}

impl fmt::Display for AgentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AgentId {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        AgentId::ALL
            .into_iter()
            .find(|a| a.as_str() == s)
            .ok_or_else(|| format!("unknown agent id: {s}"))
    }
}

/// 세션 하나를 가리키는 키. 같은 id라도 에이전트가 다르면 다른 세션이다.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SessionKey {
    pub agent: AgentId,
    pub id: String,
}

/// 연결부가 만든 공통 이벤트. 상태 판단과 충돌 감지는 이것만 본다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommonEvent {
    pub key: SessionKey,
    /// UNIX epoch 밀리초.
    pub at_ms: u64,
    pub cwd: PathBuf,
    /// 에이전트 프로세스 pid. 연결부는 hook의 ppid를 넣고, 엔진이 셸을 건너뛴 pid로 바꾼다.
    pub ppid: Option<u32>,
    /// 대화형 세션인가. 모르면 None.
    pub interactive: Option<bool>,
    /// 서브에이전트 안에서 온 이벤트(부모 세션 상태에 넣되 승인 대기를 끄지 않는다).
    pub from_subagent: bool,
    /// 모르는 세션 키일 때 이 이벤트로 펫을 만들어도 되는가.
    pub creates_session: bool,
    pub kind: EventKind,
}

/// 공통 이벤트 종류.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    SessionStart {
        source: Option<String>,
    },
    SessionEnd {
        reason: Option<String>,
    },
    PromptSubmit,
    ToolStart(ToolInfo),
    ToolEnd {
        tool: Option<ToolInfo>,
        ok: bool,
    },
    PermissionWait,
    /// id가 None이면 이름 없는 개수로 센다(Copilot `task`, Antigravity `invoke_subagent`).
    SubagentStart {
        id: Option<String>,
    },
    SubagentStop {
        id: Option<String>,
    },
    Stop,
    /// Stop 없이 끊긴 턴(Claude·Codex의 Esc, Codex의 SIGINT).
    Interrupt,
    Compact,
}

/// 도구 호출 정보.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolInfo {
    pub name: String,
    pub kind: ToolKind,
    pub files: Vec<PathBuf>,
    pub command: Option<String>,
    pub edit: Option<EditDetail>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToolKind {
    Read,
    Edit,
    Exec,
    Other,
}

/// 수정 도구의 바뀌는 내용. 파일 전체를 쓰면 `whole_file`이 true다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditDetail {
    pub old_text: Option<String>,
    pub new_text: Option<String>,
    pub whole_file: bool,
}
