//! Antigravity CLI(`agy`) 연결부(스펙 6.8). agy 1.5.31 실측(2026-12-16, `agy -p`, 워크스페이스
//! `.agents/hooks.json`)과 공식 문서 <https://antigravity.google/docs/hooks.md?tab=cli>로 정했다.
//!
//! 모든 payload에 `hookEventName`, `conversationId`, `rootConversationId`, `cwd`가 있다. hook은
//! `sh -c`로 돌고 hook 프로세스의 cwd는 `.agents` 폴더라 경로는 payload `cwd`로 푼다.
//! 서브에이전트는 자기 `conversationId`로 SessionStart·도구·Stop을 보내고 `rootConversationId`는
//! 루트 대화다. 그래서 세션 키는 늘 `rootConversationId`이고, 서브에이전트 이벤트는 루트 세션에 붙인다.
//!
//! | hook 이벤트(조건) | 공통 이벤트 |
//! |---|---|
//! | SessionStart(루트) | SessionStart |
//! | SessionStart(서브에이전트) | SubagentStart(id = 서브에이전트 `conversationId`) |
//! | PreInvocation(루트, `invocationNum` 0: 턴 시작, `-c` 이은 턴, 서브에이전트 답을 받아 다시 돎) | PromptSubmit |
//! | PreInvocation(그 밖, 서브에이전트 포함) | 무시 |
//! | PostInvocation | 무시(설치하지 않음) |
//! | PreToolUse | ToolStart(`edit_file`·`write_file`은 Edit, `read_file`은 Read, `run_command`는 Exec) |
//! | PostToolUse | ToolEnd(`error`가 있거나 `run_command`의 종료 코드가 0이 아니면 ok:false) |
//! | Stop(서브에이전트) | SubagentStop(id = 서브에이전트 `conversationId`) |
//! | Stop(루트, `terminationReason` USER_CANCELED) | Interrupt(`fullyIdle`과 상관없이) |
//! | Stop(루트, `terminationReason` ERROR) | ToolEnd(tool 없음, ok:false): 에러 표시(`fullyIdle`과 상관없이) |
//! | Stop(루트, 그 밖, `fullyIdle` false) | 무시(서브에이전트·백그라운드 작업이 돌고 있고 끝나면 다시 PreInvocation이 온다) |
//! | Stop(루트, 그 밖) | Stop(Tracker가 남은 서브에이전트 수를 지운다) |
//!
//! `invoke_subagent`는 서브에이전트를 만들고 바로 끝나므로(비동기, 실측) 서브에이전트 수는 이 도구가
//! 아니라 서브에이전트 대화의 SessionStart·Stop으로 센다. SessionEnd·UserPromptSubmit·승인 대기 이벤트는
//! 없다. 세션 끝은 Tracker의 조용함·만료 규칙에 맡긴다.
//!
//! 사용자 범위 대화형 실측(2026-12-16, Task 11 Step 5): 신뢰하지 않은 폴더에서는 신뢰 창에 답하기 전에
//! cwd가 `~/.gemini/antigravity-cli/brain/<conversationId>/scratch`인 SessionStart·PreToolUse가 온다.
//! 이 cwd의 payload는 무시한다. 실행 중인 명령을 Esc로 끊으면 Stop이 오지 않아 펫은 조용한 시간 뒤
//! Idle로 돌아간다. 명령 승인 창이 떠 있는 동안에도 이벤트가 없다.

use std::path::{Path, PathBuf};

use pet_core::event::{
    AgentId, CommonEvent, EditDetail, EventKind, SessionKey, ToolInfo, ToolKind,
};
use pet_ipc::HookRequest;
use serde_json::{Map, Value, json};

use crate::config_merge;
use crate::connector::{AgentError, Capability, Connector, on_path};
use crate::hook_cmd;
use crate::payload::{abs, owned, str_field};

/// 설치하는 이벤트 5개와 도구 이벤트 여부(도구 이벤트만 matcher와 `hooks` 목록을 둔다).
/// 모델 호출마다 오는 PostInvocation은 상태에 쓰지 않으므로 넣지 않는다.
pub const ANTIGRAVITY_EVENTS: [(&str, bool); 5] = [
    ("SessionStart", false),
    ("PreInvocation", false),
    ("PreToolUse", true),
    ("PostToolUse", true),
    ("Stop", false),
];

/// `hooks.json`의 최상위 키(hook 이름). 우리 항목은 모두 이 키 아래에 둔다.
pub const HOOK_NAME: &str = "busypets";

/// 수정 도구.
const EDIT_TOOLS: [&str; 2] = ["edit_file", "write_file"];

/// agy가 신뢰하지 않은 폴더에서 신뢰 창에 답하기 전에 쓰는 작업 폴더
/// (`~/.gemini/antigravity-cli/brain/<conversationId>/scratch`). 이 cwd의 hook은 무시한다(실측).
const PRE_TRUST_DIR: &str = "/.gemini/antigravity-cli/brain/";

/// `run_command` 결과의 종료 코드 줄(`Command exited with code N.`).
const EXIT_PREFIX: &str = "Command exited with code ";

const NOTE: &str = "Antigravity reads ~/.gemini/config/hooks.json when an agy session starts, so \
restart running agy sessions to load the busypets hooks. The Antigravity app and IDE read the \
same file. Hooks in a workspace's .agents/hooks.json run only in folders you trust.";

pub struct AntigravityConnector;

impl AntigravityConnector {
    /// 사용자 범위 hook 파일(CLI·IDE·앱이 함께 읽는다). `~/.gemini/antigravity-cli/settings.json`의
    /// hook은 읽지 않았다(실측).
    fn hooks_path(home: &Path) -> PathBuf {
        home.join(".gemini").join("config").join("hooks.json")
    }

    /// `"busypets"` 키 아래 값. 도구 이벤트는 `[{"matcher": "*", "hooks": [handler]}]`,
    /// 그 밖은 `[handler]`.
    fn entry(exe: &Path) -> Value {
        let handler = json!({
            "type": "command",
            "command": hook_cmd(exe, AgentId::Antigravity, None),
            // 단위는 초다(공식 문서 "Timeout in seconds. Defaults to `30`", 2026-12-16 확인).
            "timeout": 5,
        });
        let events: Map<String, Value> = ANTIGRAVITY_EVENTS
            .iter()
            .map(|&(event, tool)| {
                let v = if tool {
                    json!([{ "matcher": "*", "hooks": [handler.clone()] }])
                } else {
                    json!([handler.clone()])
                };
                (event.to_owned(), v)
            })
            .collect();
        Value::Object(events)
    }

    /// 파일을 읽는다. 없거나 못 읽으면 None.
    fn read(home: &Path) -> Option<Value> {
        match config_merge::read_config(&Self::hooks_path(home)) {
            Ok(Some((_, v))) => Some(v),
            _ => None,
        }
    }
}

/// 설치한 뒤 사용자가 바꿀 수 있어 설치가 지키는 필드(공식 스키마의 `enabled`).
const KEPT_FIELDS: [&str; 1] = ["enabled"];

/// `"busypets"` 키 값에서 지키는 필드를 뺀 것(이벤트 키만).
fn events_only(v: &Value) -> Value {
    let mut v = v.clone();
    if let Some(m) = v.as_object_mut() {
        for f in KEPT_FIELDS {
            m.shift_remove(f);
        }
    }
    v
}

/// 값 안 어디든 표식이 든 문자열이 있는가.
fn has_marker(v: &Value) -> bool {
    match v {
        Value::String(s) => config_merge::is_marked(s),
        Value::Array(a) => a.iter().any(has_marker),
        Value::Object(m) => m.values().any(has_marker),
        _ => false,
    }
}

/// `toolCall.name`.
fn tool_name(p: &Value) -> Option<&str> {
    str_field(p.get("toolCall")?, "name")
}

/// `toolCall`의 `name`·`args`로 도구 정보를 만든다. `toolCall`이 없으면 None.
fn tool_info(p: &Value, cwd: &Path) -> Option<ToolInfo> {
    let name = tool_name(p)?;
    let args = p
        .get("toolCall")
        .and_then(|t| t.get("args"))
        .unwrap_or(&Value::Null);
    let file = || {
        str_field(args, "Path")
            .map(|f| vec![abs(cwd, f)])
            .unwrap_or_default()
    };
    let (kind, files, command, edit) = match name {
        "edit_file" => (
            ToolKind::Edit,
            file(),
            None,
            Some(EditDetail {
                old_text: owned(args, "Target"),
                new_text: owned(args, "Replacement"),
                whole_file: false,
            }),
        ),
        "write_file" => (
            ToolKind::Edit,
            file(),
            None,
            Some(EditDetail {
                old_text: None,
                new_text: owned(args, "Content"),
                whole_file: true,
            }),
        ),
        "read_file" => (ToolKind::Read, file(), None, None),
        "run_command" => (ToolKind::Exec, Vec::new(), owned(args, "CommandLine"), None),
        // `invoke_subagent`, `send_message` 등.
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

/// 도구가 성공했는가. `error`가 비어 있지 않으면 실패. `run_command`는 종료 코드가 0이 아니어도
/// `error`가 비어 있으므로 `result`의 `Command exited with code N.` 줄을 본다(실측).
fn tool_ok(p: &Value) -> bool {
    if str_field(p, "error").is_some_and(|e| !e.is_empty()) {
        return false;
    }
    if tool_name(p) != Some("run_command") {
        return true;
    }
    let Some(result) = str_field(p, "result") else {
        return true;
    };
    result
        .lines()
        .find_map(|l| l.trim().strip_prefix(EXIT_PREFIX))
        .and_then(|code| code.trim_end_matches('.').trim().parse::<i64>().ok())
        .is_none_or(|code| code == 0)
}

/// 명령줄에 `-p`·`--print`·`--prompt` 낱말(또는 `=` 붙은 꼴)이 있는가.
/// `--prompt-interactive`는 대화형이라 세지 않는다.
fn has_print_flag(args: &str) -> bool {
    args.split_whitespace().any(|w| {
        ["-p", "--print", "--prompt"]
            .iter()
            .any(|f| w == *f || w.strip_prefix(f).is_some_and(|r| r.starts_with('=')))
    })
}

impl Connector for AntigravityConnector {
    fn id(&self) -> AgentId {
        AgentId::Antigravity
    }

    fn display_name(&self) -> &'static str {
        "Antigravity CLI"
    }

    /// PreToolUse의 `reason`은 에이전트에게 보이지 않았고, PostToolUse의 `overwriteResult`는
    /// 에이전트가 원문을 인용했다(실측).
    fn capability(&self) -> Capability {
        Capability::PostEditWarning
    }

    fn detect(&self, home: &Path) -> bool {
        home.join(".gemini").join("config").is_dir() || on_path("agy")
    }

    fn config_files(&self, home: &Path) -> Vec<PathBuf> {
        vec![Self::hooks_path(home)]
    }

    fn is_installed(&self, home: &Path, exe: &Path) -> bool {
        Self::read(home)
            .and_then(|doc| doc.get(HOOK_NAME).map(events_only))
            .is_some_and(|v| v == Self::entry(exe))
    }

    fn has_entries(&self, home: &Path) -> bool {
        Self::read(home).is_some_and(|doc| doc.get(HOOK_NAME).is_some_and(has_marker))
    }

    /// `"busypets"` 키 하나만 쓴다(있으면 그 자리에서 바꾼다). 다른 hook 이름은 건드리지 않는다.
    /// 같은 이름 키에 표식이 없으면 사용자 것이므로 덮어쓰지 않고 InvalidConfig로 거절한다. 표식이
    /// 있으면 이벤트 키만 바꾸고 `enabled`는 그대로 둔다(사용자가 끈 hook을 다시 켜지 않는다).
    /// 이미 같으면 쓰지 않고, 있던 파일은 처음 한 번 `<파일>.busypets.bak`으로 백업한다.
    fn install(&self, home: &Path, exe: &Path) -> Result<(), AgentError> {
        let path = Self::hooks_path(home);
        let (original, before) = match config_merge::read_config(&path)? {
            Some((b, v)) => (Some(b), v),
            None => (None, Value::Object(Map::new())),
        };
        let mut after = before.clone();
        let Some(root) = after.as_object_mut() else {
            return Err(AgentError::invalid(&path, "top level is not a JSON object"));
        };
        let mut entry = Self::entry(exe);
        if let Some(old) = root.get(HOOK_NAME) {
            if !has_marker(old) {
                return Err(AgentError::invalid(
                    &path,
                    "a \"busypets\" hook without the busypets marker already exists",
                ));
            }
            if let (Some(old), Some(new)) = (old.as_object(), entry.as_object_mut()) {
                for f in KEPT_FIELDS {
                    if let Some(v) = old.get(f) {
                        new.insert(f.to_owned(), v.clone());
                    }
                }
            }
        }
        root.insert(HOOK_NAME.to_owned(), entry);
        config_merge::write_if_changed(&path, original.as_deref(), &before, &after)?;
        Ok(())
    }

    /// 표식이 든 `"busypets"` 키만 지운다. 같은 이름이라도 표식이 없으면 남긴다.
    fn uninstall(&self, home: &Path) -> Result<(), AgentError> {
        let path = Self::hooks_path(home);
        let Some((original, before)) = config_merge::read_config(&path)? else {
            return Ok(());
        };
        let mut after = before.clone();
        let Some(root) = after.as_object_mut() else {
            return Err(AgentError::invalid(&path, "top level is not a JSON object"));
        };
        if !root.get(HOOK_NAME).is_some_and(has_marker) {
            return Ok(());
        }
        root.shift_remove(HOOK_NAME);
        config_merge::write_if_changed(&path, Some(&original), &before, &after)?;
        Ok(())
    }

    fn parse(&self, req: &HookRequest, now_ms: u64) -> Option<CommonEvent> {
        let p = &req.payload;
        let event = str_field(p, "hookEventName")?;
        let conversation = str_field(p, "conversationId")?;
        let root = str_field(p, "rootConversationId").unwrap_or(conversation);
        let subagent = conversation != root;
        let cwd = PathBuf::from(str_field(p, "cwd").unwrap_or_default());
        // 신뢰 창에 답하기 전 작업 폴더의 이벤트는 사용자 작업이 아니다(펫이 생기고 열린 도구로 남는다).
        if cwd.to_str().is_some_and(|c| c.contains(PRE_TRUST_DIR)) {
            return None;
        }
        let kind = match event {
            "SessionStart" if subagent => EventKind::SubagentStart {
                id: Some(conversation.to_owned()),
            },
            "SessionStart" => EventKind::SessionStart { source: None },
            "PreInvocation"
                if !subagent && p.get("invocationNum").and_then(Value::as_u64) == Some(0) =>
            {
                EventKind::PromptSubmit
            }
            "PreToolUse" => EventKind::ToolStart(tool_info(p, &cwd)?),
            "PostToolUse" => EventKind::ToolEnd {
                tool: tool_info(p, &cwd),
                ok: tool_ok(p),
            },
            "Stop" if subagent => EventKind::SubagentStop {
                id: Some(conversation.to_owned()),
            },
            // 취소·에러는 백그라운드 작업이 남아 있어도(`fullyIdle` false) 턴 끝으로 본다.
            "Stop" => match str_field(p, "terminationReason") {
                Some("USER_CANCELED") => EventKind::Interrupt,
                // 에러 전용 이벤트가 없어 실패한 도구 끝으로 에러를 잠깐 보인다.
                Some("ERROR") => EventKind::ToolEnd {
                    tool: None,
                    ok: false,
                },
                _ if p.get("fullyIdle").and_then(Value::as_bool) == Some(false) => return None,
                _ => EventKind::Stop,
            },
            // 같은 턴의 다음 모델 호출, 서브에이전트의 PreInvocation, PostInvocation 등.
            _ => return None,
        };
        Some(CommonEvent {
            key: SessionKey {
                agent: AgentId::Antigravity,
                id: root.to_owned(),
            },
            at_ms: now_ms,
            cwd,
            ppid: req.ppid,
            interactive: None,
            from_subagent: subagent,
            creates_session: true,
            kind,
        })
    }

    /// hook의 부모는 `sh`이고 엔진이 한 단계 올라간 에이전트(`agy`) 명령줄을 준다. 그 명령줄에
    /// `-p`·`--print`·`--prompt`가 있으면 헤드리스. 그 밖은 모른다(Codex `exec`와 같은 규칙,
    /// Tracker의 10초 대안을 쓴다).
    fn interactive(&self, _req: &HookRequest, parent_args: Option<&str>) -> Option<bool> {
        parent_args.is_some_and(has_print_flag).then_some(false)
    }

    fn is_pre_edit(&self, req: &HookRequest) -> bool {
        str_field(&req.payload, "hookEventName") == Some("PreToolUse")
            && tool_name(&req.payload).is_some_and(|n| EDIT_TOOLS.contains(&n))
    }

    /// 수정 도구의 PostToolUse일 때만 `{"overwriteResult": "<원래 result>\n\n<경고>"}`.
    /// 원래 결과를 앞에 그대로 두어 에이전트가 수정 결과를 잃지 않게 한다. 그 밖은 빈 문자열.
    fn warning_stdout(&self, text: &str, req: &HookRequest) -> String {
        let p = &req.payload;
        if text.is_empty()
            || str_field(p, "hookEventName") != Some("PostToolUse")
            || !tool_name(p).is_some_and(|n| EDIT_TOOLS.contains(&n))
        {
            return String::new();
        }
        let result = str_field(p, "result").unwrap_or_default();
        json!({ "overwriteResult": format!("{result}\n\n{text}") }).to_string()
    }

    fn post_install_note(&self) -> Option<&'static str> {
        Some(NOTE)
    }
}
