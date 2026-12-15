//! Gemini CLI 연결부(스펙 6.8). **문서 기준, 실측 대기**(결과 문서 "Gemini CLI: 문서 확인").
//!
//! 필드 출처: gemini-cli `docs/hooks/reference.md`, `packages/core/src/hooks/types.ts`,
//! `packages/core/src/tools/definitions/base-declarations.ts`(도구 이름과 인자 키),
//! `packages/core/src/agents/agent-tool.ts`(`invoke_agent`).

use std::path::{Path, PathBuf};

use pet_core::event::{
    AgentId, CommonEvent, EditDetail, EventKind, SessionKey, ToolInfo, ToolKind,
};
use pet_ipc::HookRequest;
use serde_json::{Value, json};

use crate::config_merge::{self, HookGroup};
use crate::connector::{AgentError, Capability, Connector, on_path};
use crate::hook_cmd;

/// 설치하는 이벤트 8개와 matcher 유무(도구 이벤트만 matcher, 생애주기 이벤트의 matcher는 정확히
/// 일치하는 문자열이라 넣지 않는다). 모델 요청마다 오는 BeforeModel·AfterModel·BeforeToolSelection은 넣지 않는다.
pub const GEMINI_EVENTS: [(&str, bool); 8] = [
    ("SessionStart", false),
    ("SessionEnd", false),
    ("BeforeAgent", false),
    ("AfterAgent", false),
    ("BeforeTool", true),
    ("AfterTool", true),
    ("Notification", false),
    ("PreCompress", false),
];

/// 서브에이전트를 실행하는 도구(소스 `AGENT_TOOL_NAME`).
const AGENT_TOOL: &str = "invoke_agent";

/// 도구 승인 알림(문서의 유일한 `notification_type`).
const TOOL_PERMISSION: &str = "ToolPermission";

pub struct GeminiConnector;

impl GeminiConnector {
    fn settings_path(home: &Path) -> PathBuf {
        home.join(".gemini").join("settings.json")
    }

    /// 항목은 `{"matcher"?, "hooks": [{"name": "busypets", "type": "command", "command": …}]}`.
    /// Gemini는 hook 지문을 `name` + `command`로 만든다.
    fn groups(exe: &Path) -> Vec<HookGroup> {
        let command = hook_cmd(exe, AgentId::Gemini, None);
        GEMINI_EVENTS
            .iter()
            .map(|&(event, has_matcher)| HookGroup {
                event: event.to_owned(),
                matcher: has_matcher.then(|| "*".to_owned()),
                handler: json!({ "name": "busypets", "type": "command", "command": command }),
            })
            .collect()
    }
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str()
}

fn owned(v: &Value, key: &str) -> Option<String> {
    str_field(v, key).map(str::to_owned)
}

/// 절대 경로로. 상대 경로면 cwd와 합친다.
fn abs(cwd: &Path, p: &str) -> PathBuf {
    let p = Path::new(p);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

/// `tool_name`·`tool_input`으로 도구 정보를 만든다. `tool_name`이 없으면 None.
fn tool_info(p: &Value, cwd: &Path) -> Option<ToolInfo> {
    let name = str_field(p, "tool_name")?;
    let input = p.get("tool_input").unwrap_or(&Value::Null);
    let file = || {
        str_field(input, "file_path")
            .map(|f| vec![abs(cwd, f)])
            .unwrap_or_default()
    };
    let (kind, files, command, edit) = match name {
        "replace" => (
            ToolKind::Edit,
            file(),
            None,
            Some(EditDetail {
                old_text: owned(input, "old_string"),
                new_text: owned(input, "new_string"),
                whole_file: false,
            }),
        ),
        "write_file" => (
            ToolKind::Edit,
            file(),
            None,
            Some(EditDetail {
                old_text: None,
                new_text: owned(input, "content"),
                whole_file: true,
            }),
        ),
        "read_file" => (ToolKind::Read, file(), None, None),
        // `include`는 glob 패턴이라 파일로 넣지 않는다.
        "read_many_files" => (ToolKind::Read, Vec::new(), None, None),
        "run_shell_command" => (ToolKind::Exec, Vec::new(), owned(input, "command"), None),
        _ => (ToolKind::Other, Vec::new(), None, None),
    };
    Some(ToolInfo {
        name: name.to_owned(),
        kind,
        files,
        command,
        edit,
    })
}

impl Connector for GeminiConnector {
    fn id(&self) -> AgentId {
        AgentId::Gemini
    }

    fn display_name(&self) -> &'static str {
        "Gemini CLI"
    }

    /// BeforeTool 출력은 막기·인자 덮어쓰기·중지뿐이고 컨텍스트를 넣는 필드가 없다(문서, 소스).
    fn capability(&self) -> Capability {
        Capability::NoWarning
    }

    fn detect(&self, home: &Path) -> bool {
        home.join(".gemini").is_dir() || on_path("gemini")
    }

    fn config_files(&self, home: &Path) -> Vec<PathBuf> {
        vec![Self::settings_path(home)]
    }

    fn is_installed(&self, home: &Path, exe: &Path) -> bool {
        config_merge::file_contains_all(&Self::settings_path(home), &Self::groups(exe))
    }

    fn has_entries(&self, home: &Path) -> bool {
        config_merge::file_has_ours(&Self::settings_path(home))
    }

    /// `hooks`만 고친다. `hooksConfig`와 다른 키는 건드리지 않는다.
    fn install(&self, home: &Path, exe: &Path) -> Result<(), AgentError> {
        config_merge::install_groups(&Self::settings_path(home), &Self::groups(exe))
    }

    fn uninstall(&self, home: &Path) -> Result<(), AgentError> {
        config_merge::uninstall_groups(&Self::settings_path(home))
    }

    fn parse(&self, req: &HookRequest, now_ms: u64) -> Option<CommonEvent> {
        let p = &req.payload;
        let event = str_field(p, "hook_event_name")?;
        let session = str_field(p, "session_id")?;
        let cwd = PathBuf::from(str_field(p, "cwd").unwrap_or_default());
        let agent_tool = str_field(p, "tool_name") == Some(AGENT_TOOL);
        let kind = match event {
            "SessionStart" => EventKind::SessionStart {
                source: owned(p, "source"),
            },
            "SessionEnd" => EventKind::SessionEnd {
                reason: owned(p, "reason"),
            },
            "BeforeAgent" => EventKind::PromptSubmit,
            // 서브에이전트 전용 이벤트가 없다. `invoke_agent` 도구의 시작·끝으로 센다(이름 없음).
            "BeforeTool" if agent_tool => EventKind::SubagentStart { id: None },
            "AfterTool" if agent_tool => EventKind::SubagentStop { id: None },
            "BeforeTool" => EventKind::ToolStart(tool_info(p, &cwd)?),
            // 실패 전용 이벤트가 없다. 늘 ok:true.
            "AfterTool" => EventKind::ToolEnd {
                tool: tool_info(p, &cwd),
                ok: true,
            },
            "Notification" if str_field(p, "notification_type") == Some(TOOL_PERMISSION) => {
                EventKind::PermissionWait
            }
            "AfterAgent" => EventKind::Stop,
            "PreCompress" => EventKind::Compact,
            // BeforeModel·AfterModel·BeforeToolSelection, 다른 알림 종류 등
            _ => return None,
        };
        Some(CommonEvent {
            key: SessionKey {
                agent: AgentId::Gemini,
                id: session.to_owned(),
            },
            at_ms: now_ms,
            cwd,
            ppid: req.ppid,
            interactive: None,
            from_subagent: false,
            creates_session: true,
            kind,
        })
    }

    /// 문서에 헤드리스 신호가 없다. Tracker의 10초 대안(스펙 8-6)만 쓴다.
    fn interactive(&self, _req: &HookRequest, _parent_args: Option<&str>) -> Option<bool> {
        None
    }

    fn is_pre_edit(&self, req: &HookRequest) -> bool {
        str_field(&req.payload, "hook_event_name") == Some("BeforeTool")
            && matches!(
                str_field(&req.payload, "tool_name"),
                Some("write_file" | "replace")
            )
    }

    /// 늘 빈 문자열. 막지 않는 것은 출력 없이도 같다(종료 코드 0이면 진행).
    fn warning_stdout(&self, _text: &str, _req: &HookRequest) -> String {
        String::new()
    }

    fn post_install_note(&self) -> Option<&'static str> {
        None
    }
}
