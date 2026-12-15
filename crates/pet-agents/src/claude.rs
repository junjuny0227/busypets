//! Claude Code 연결부(결과 문서 질문 1 대응표, 스펙 6.8).

use std::path::{Path, PathBuf};

use pet_core::event::{
    AgentId, CommonEvent, EditDetail, EventKind, SessionKey, ToolInfo, ToolKind,
};
use pet_ipc::HookRequest;
use serde_json::{Value, json};

use crate::config_merge::{self, HookGroup};
use crate::connector::{AgentError, Capability, Connector, on_path};
use crate::hook_cmd;

/// 설치하는 이벤트 13개와 matcher 유무(UserPromptSubmit, Stop, Interrupt는 matcher 없음).
pub const CLAUDE_EVENTS: [(&str, bool); 13] = [
    ("SessionStart", true),
    ("SessionEnd", true),
    ("UserPromptSubmit", false),
    ("PreToolUse", true),
    ("PostToolUse", true),
    ("PostToolUseFailure", true),
    ("Notification", true),
    ("PermissionRequest", true),
    ("SubagentStart", true),
    ("SubagentStop", true),
    ("Stop", false),
    ("PreCompact", true),
    ("Interrupt", false),
];

/// 수정 도구 묶음.
const EDIT_TOOLS: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

pub struct ClaudeConnector;

impl ClaudeConnector {
    fn settings_path(home: &Path) -> PathBuf {
        home.join(".claude").join("settings.json")
    }

    fn groups(exe: &Path) -> Vec<HookGroup> {
        let command = hook_cmd(exe, AgentId::Claude, None);
        CLAUDE_EVENTS
            .iter()
            .map(|&(event, has_matcher)| HookGroup {
                event: event.to_owned(),
                matcher: has_matcher.then(|| "*".to_owned()),
                handler: json!({ "type": "command", "command": command }),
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

/// `tool_name`·`tool_input`에서 도구 정보를 만든다.
fn tool_info(payload: &Value, cwd: &Path) -> Option<ToolInfo> {
    let name = str_field(payload, "tool_name")?.to_owned();
    let input = payload.get("tool_input").unwrap_or(&Value::Null);
    let file = |key: &str| str_field(input, key).map(|p| abs(cwd, p));
    let mut info = ToolInfo {
        name: name.clone(),
        kind: ToolKind::Other,
        files: Vec::new(),
        command: None,
        edit: None,
    };
    match name.as_str() {
        "Edit" => {
            info.kind = ToolKind::Edit;
            info.files.extend(file("file_path"));
            info.edit = Some(EditDetail {
                old_text: owned(input, "old_string"),
                new_text: owned(input, "new_string"),
                whole_file: false,
            });
        }
        "MultiEdit" => {
            // 줄 위치는 첫 수정으로 잡는다.
            info.kind = ToolKind::Edit;
            info.files.extend(file("file_path"));
            let first = input
                .get("edits")
                .and_then(Value::as_array)
                .and_then(|a| a.first());
            info.edit = Some(EditDetail {
                old_text: first.and_then(|e| owned(e, "old_string")),
                new_text: first.and_then(|e| owned(e, "new_string")),
                whole_file: false,
            });
        }
        "Write" => {
            info.kind = ToolKind::Edit;
            info.files.extend(file("file_path"));
            info.edit = Some(EditDetail {
                old_text: None,
                new_text: owned(input, "content"),
                whole_file: true,
            });
        }
        "NotebookEdit" => {
            // 셀 단위라 줄 범위를 알 수 없어 파일 전체로 본다.
            info.kind = ToolKind::Edit;
            info.files
                .extend(file("notebook_path").or_else(|| file("file_path")));
            info.edit = Some(EditDetail {
                old_text: None,
                new_text: None,
                whole_file: true,
            });
        }
        "Read" => {
            info.kind = ToolKind::Read;
            info.files.extend(file("file_path"));
        }
        "Grep" | "Glob" => {
            info.kind = ToolKind::Read;
            info.files.extend(file("path"));
        }
        "Bash" => {
            info.kind = ToolKind::Exec;
            info.command = owned(input, "command");
        }
        _ => {}
    }
    Some(info)
}

impl Connector for ClaudeConnector {
    fn id(&self) -> AgentId {
        AgentId::Claude
    }

    fn display_name(&self) -> &'static str {
        "Claude Code"
    }

    fn capability(&self) -> Capability {
        Capability::Full
    }

    fn detect(&self, home: &Path) -> bool {
        home.join(".claude").is_dir() || on_path("claude")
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
        let kind = match event {
            "SessionStart" => EventKind::SessionStart {
                source: owned(p, "source"),
            },
            "SessionEnd" => EventKind::SessionEnd {
                reason: owned(p, "reason"),
            },
            // `<task-notification>`으로 시작하는 프롬프트(background 서브에이전트 끝)도 같다.
            "UserPromptSubmit" => EventKind::PromptSubmit,
            "PreToolUse" => EventKind::ToolStart(tool_info(p, &cwd)?),
            "PostToolUse" => EventKind::ToolEnd {
                tool: tool_info(p, &cwd),
                ok: true,
            },
            // 사용자가 끊은 실패(`is_interrupt`)는 에러로 보지 않는다.
            "PostToolUseFailure" => EventKind::ToolEnd {
                tool: tool_info(p, &cwd),
                ok: p.get("is_interrupt").and_then(Value::as_bool) == Some(true),
            },
            "PermissionRequest" => EventKind::PermissionWait,
            "Notification" if str_field(p, "notification_type") == Some("permission_prompt") => {
                EventKind::PermissionWait
            }
            "SubagentStart" => EventKind::SubagentStart {
                id: owned(p, "agent_id"),
            },
            "SubagentStop" => EventKind::SubagentStop {
                id: owned(p, "agent_id"),
            },
            "Stop" => EventKind::Stop,
            "Interrupt" => EventKind::Interrupt,
            "PreCompact" => EventKind::Compact,
            _ => return None,
        };
        Some(CommonEvent {
            key: SessionKey {
                agent: AgentId::Claude,
                id: session.to_owned(),
            },
            at_ms: now_ms,
            cwd,
            ppid: req.ppid,
            interactive: None,
            // 서브에이전트 이벤트는 부모 `session_id`에 `agent_id`가 붙어 온다.
            from_subagent: str_field(p, "agent_id").is_some(),
            creates_session: true,
            kind,
        })
    }

    /// `CLAUDE_CODE_ENTRYPOINT`가 `sdk`로 시작하면 헤드리스, `cli`면 대화형(질문 3).
    /// `CLAUDE_CODE_SESSION_ATTENDED`는 쓰지 않는다.
    fn interactive(&self, req: &HookRequest, _parent_args: Option<&str>) -> Option<bool> {
        match req.env.get("CLAUDE_CODE_ENTRYPOINT").map(String::as_str) {
            Some(e) if e.starts_with("sdk") => Some(false),
            Some("cli") => Some(true),
            _ => None,
        }
    }

    fn is_pre_edit(&self, req: &HookRequest) -> bool {
        str_field(&req.payload, "hook_event_name") == Some("PreToolUse")
            && str_field(&req.payload, "tool_name").is_some_and(|t| EDIT_TOOLS.contains(&t))
    }

    /// 수정을 막지 않고 컨텍스트만 넣는다(질문 2).
    fn warning_stdout(&self, text: &str, _req: &HookRequest) -> String {
        if text.is_empty() {
            return String::new();
        }
        json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "additionalContext": text,
            }
        })
        .to_string()
    }

    fn post_install_note(&self) -> Option<&'static str> {
        None
    }
}
