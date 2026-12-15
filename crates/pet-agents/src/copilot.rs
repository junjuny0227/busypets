//! Copilot CLI 연결부(결과 문서 질문 1–3, 스펙 6.8).
//!
//! camelCase payload에는 이벤트 이름이 없어서 hook 명령의 `--event` 인자(`req.event`)로만 고른다.

use std::fs;
use std::path::{Path, PathBuf};

use pet_core::event::{
    AgentId, CommonEvent, EditDetail, EventKind, SessionKey, ToolInfo, ToolKind,
};
use pet_ipc::HookRequest;
use serde_json::{Map, Value, json};

use crate::config_merge;
use crate::connector::{AgentError, Capability, Connector, on_path};
use crate::hook_cmd;

/// 설치하는 이벤트 8개(camelCase 이름 → camelCase payload).
pub const COPILOT_EVENTS: [&str; 8] = [
    "sessionStart",
    "sessionEnd",
    "userPromptSubmitted",
    "preToolUse",
    "postToolUse",
    "postToolUseFailure",
    "agentStop",
    "notification",
];

/// `bash` 결과 끝의 종료 코드 표시(p7).
const EXIT_PREFIX: &str = "<exited with exit code ";

pub struct CopilotConnector;

impl CopilotConnector {
    /// 사용자 범위의 우리 전용 파일.
    fn hooks_path(home: &Path) -> PathBuf {
        home.join(".copilot").join("hooks").join("busypets.json")
    }

    fn handler(exe: &Path, event: &str) -> Value {
        json!({ "type": "command", "bash": hook_cmd(exe, AgentId::Copilot, Some(event)) })
    }

    /// 설치할 파일 내용 전체.
    fn document(exe: &Path) -> Value {
        let hooks: Map<String, Value> = COPILOT_EVENTS
            .iter()
            .map(|&e| (e.to_owned(), Value::Array(vec![Self::handler(exe, e)])))
            .collect();
        json!({ "version": 1, "hooks": hooks })
    }

    /// 우리 파일을 읽는다. 없거나 못 읽으면 None.
    fn read(home: &Path) -> Option<Value> {
        match config_merge::read_config(&Self::hooks_path(home)) {
            Ok(Some((_, v))) => Some(v),
            _ => None,
        }
    }
}

/// 파일의 어느 이벤트에든 표식이 든 handler가 있는가.
fn has_marker(doc: &Value) -> bool {
    doc.get("hooks")
        .and_then(Value::as_object)
        .is_some_and(|hooks| {
            hooks
                .values()
                .filter_map(Value::as_array)
                .any(|hs| hs.iter().any(config_merge::is_ours))
        })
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

/// `toolArgs`는 JSON 문자열이라 한 번 더 푼다. 객체로 온 경우(`postToolUseFailure`)도 받는다.
fn tool_args(payload: &Value) -> Value {
    match payload.get("toolArgs") {
        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or(Value::Null),
        Some(v) => v.clone(),
        None => Value::Null,
    }
}

/// `toolName`·`toolArgs`에서 도구 정보를 만든다.
fn tool_info(payload: &Value, cwd: &Path) -> Option<ToolInfo> {
    let name = str_field(payload, "toolName")?.to_owned();
    let args = tool_args(payload);
    let path = str_field(&args, "path").map(|p| abs(cwd, p));
    let mut info = ToolInfo {
        name: name.clone(),
        kind: ToolKind::Other,
        files: Vec::new(),
        command: None,
        edit: None,
    };
    match name.as_str() {
        "edit" => {
            info.kind = ToolKind::Edit;
            info.files.extend(path);
            info.edit = Some(EditDetail {
                old_text: owned(&args, "old_str"),
                new_text: owned(&args, "new_str"),
                whole_file: false,
            });
        }
        "create" => {
            info.kind = ToolKind::Edit;
            info.files.extend(path);
            info.edit = Some(EditDetail {
                old_text: None,
                new_text: owned(&args, "file_text"),
                whole_file: true,
            });
        }
        "view" => {
            info.kind = ToolKind::Read;
            info.files.extend(path);
        }
        "bash" => {
            info.kind = ToolKind::Exec;
            info.command = owned(&args, "command");
        }
        // `read_agent` 등은 Other.
        _ => {}
    }
    Some(info)
}

/// `textResultForLlm`이 `<exited with exit code N>`(N≠0)으로 끝나는가.
/// `resultType`은 그래도 `success`로 온다(p7).
fn bash_failed(payload: &Value) -> bool {
    let Some(text) = payload
        .get("toolResult")
        .and_then(|r| str_field(r, "textResultForLlm"))
    else {
        return false;
    };
    let Some(body) = text.trim_end().strip_suffix('>') else {
        return false;
    };
    let Some(at) = body.rfind(EXIT_PREFIX) else {
        return false;
    };
    body[at + EXIT_PREFIX.len()..]
        .trim()
        .parse::<i64>()
        .is_ok_and(|code| code != 0)
}

/// 명령줄에 `-p`·`--prompt` 낱말이 있는가.
fn has_prompt_flag(args: &str) -> bool {
    args.split_whitespace()
        .any(|w| w == "-p" || w == "--prompt" || w.starts_with("--prompt="))
}

impl Connector for CopilotConnector {
    fn id(&self) -> AgentId {
        AgentId::Copilot
    }

    fn display_name(&self) -> &'static str {
        "Copilot CLI"
    }

    fn capability(&self) -> Capability {
        Capability::Full
    }

    fn detect(&self, home: &Path) -> bool {
        home.join(".copilot").is_dir() || on_path("copilot")
    }

    fn config_files(&self, home: &Path) -> Vec<PathBuf> {
        vec![Self::hooks_path(home)]
    }

    fn is_installed(&self, home: &Path, exe: &Path) -> bool {
        let Some(doc) = Self::read(home) else {
            return false;
        };
        COPILOT_EVENTS.iter().all(|&e| {
            doc.get("hooks")
                .and_then(|h| h.get(e))
                .and_then(Value::as_array)
                .is_some_and(|hs| hs.contains(&Self::handler(exe, e)))
        })
    }

    fn has_entries(&self, home: &Path) -> bool {
        Self::read(home).is_some_and(|doc| has_marker(&doc))
    }

    /// 우리 전용 파일을 통째로 쓴다(저장소 범위 `.github/hooks/`는 폴더 신뢰가 필요해 쓰지 않는다).
    /// 이미 같으면 쓰지 않고, 있던 파일은 `<파일>.busypets.bak`으로 백업한다.
    fn install(&self, home: &Path, exe: &Path) -> Result<(), AgentError> {
        let path = Self::hooks_path(home);
        let (original, before) = match config_merge::read_config(&path)? {
            Some((b, v)) => (Some(b), v),
            None => (None, Value::Null),
        };
        config_merge::write_if_changed(&path, original.as_deref(), &before, &Self::document(exe))?;
        Ok(())
    }

    /// 표식이 든 우리 파일만 지운다. 같은 이름이라도 표식이 없으면 남긴다.
    fn uninstall(&self, home: &Path) -> Result<(), AgentError> {
        if !self.has_entries(home) {
            return Ok(());
        }
        let path = Self::hooks_path(home);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AgentError::io(&path, e)),
        }
    }

    fn parse(&self, req: &HookRequest, now_ms: u64) -> Option<CommonEvent> {
        // 이벤트 이름은 인자로만 안다(payload의 `hook_event_name`은 `notification`에만 있다).
        let event = req.event.as_deref()?;
        let p = &req.payload;
        let session = str_field(p, "sessionId")?;
        let cwd = PathBuf::from(str_field(p, "cwd").unwrap_or_default());
        let tool_name = str_field(p, "toolName");
        let kind = match event {
            "sessionStart" => EventKind::SessionStart {
                source: owned(p, "source"),
            },
            "sessionEnd" => EventKind::SessionEnd {
                reason: owned(p, "reason"),
            },
            // background 서브에이전트가 끝나면 사용자 입력 없이도 온다.
            "userPromptSubmitted" => EventKind::PromptSubmit,
            "preToolUse" => match tool_name {
                Some("report_intent") => return None,
                // 서브에이전트는 열린 `task` 호출 수로 센다(id 없음).
                Some("task") => EventKind::SubagentStart { id: None },
                _ => EventKind::ToolStart(tool_info(p, &cwd)?),
            },
            "postToolUse" => match tool_name {
                Some("report_intent") => return None,
                Some("task") => EventKind::SubagentStop { id: None },
                _ => EventKind::ToolEnd {
                    tool: tool_info(p, &cwd),
                    ok: !(tool_name == Some("bash") && bash_failed(p)),
                },
            },
            "postToolUseFailure" => EventKind::ToolEnd {
                tool: tool_info(p, &cwd),
                ok: false,
            },
            // `permissionRequest`는 자동 허용 때도 오므로 쓰지 않는다(p6·p7·p-i5b).
            "notification" => match str_field(p, "notification_type") {
                Some("permission_prompt") => EventKind::PermissionWait,
                _ => return None,
            },
            "agentStop" => EventKind::Stop,
            // permissionRequest, subagentStart/Stop(id 없음), errorOccurred(재시도마다), preCompact 등.
            _ => return None,
        };
        Some(CommonEvent {
            key: SessionKey {
                agent: AgentId::Copilot,
                id: session.to_owned(),
            },
            at_ms: now_ms,
            cwd,
            ppid: req.ppid,
            interactive: None,
            // 서브에이전트 안 도구 이벤트는 `sessionId`가 `call_…`로 온다(p8b, p-i5b).
            from_subagent: session.starts_with("call_"),
            // 그 밖의 이벤트로는 펫을 만들지 않는다. Tracker가 열린 `task` 세션에 붙이거나 버린다.
            creates_session: matches!(event, "sessionStart" | "userPromptSubmitted"),
            kind,
        })
    }

    /// 에이전트 명령줄에 `-p`·`--prompt`가 있으면 헤드리스. 없고 `COPILOT_RUN_APP`이 있으면 대화형.
    /// `COPILOT_RUN_APP`은 문서에 없는 로더 내부 값이라 단독으로 헤드리스를 판정하지 않는다(질문 3).
    fn interactive(&self, req: &HookRequest, parent_args: Option<&str>) -> Option<bool> {
        if parent_args.is_some_and(has_prompt_flag) {
            return Some(false);
        }
        req.env.contains_key("COPILOT_RUN_APP").then_some(true)
    }

    fn is_pre_edit(&self, req: &HookRequest) -> bool {
        req.event.as_deref() == Some("preToolUse")
            && matches!(str_field(&req.payload, "toolName"), Some("edit" | "create"))
    }

    /// 최상위 `additionalContext`. 레퍼런스 표에는 없고 changelog에만 있는 필드라(1.0.51 실측)
    /// Copilot 버전이 바뀌면 다시 확인한다.
    fn warning_stdout(&self, text: &str, _req: &HookRequest) -> String {
        if text.is_empty() {
            return String::new();
        }
        json!({ "additionalContext": text }).to_string()
    }

    fn post_install_note(&self) -> Option<&'static str> {
        None
    }
}
