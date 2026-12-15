//! Codex CLI 연결부(결과 문서 질문 1–3, 스펙 6.8).

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use pet_core::event::{
    AgentId, CommonEvent, EditDetail, EventKind, SessionKey, ToolInfo, ToolKind,
};
use pet_ipc::HookRequest;
use serde_json::{Value, json};

use crate::config_merge::{self, HookGroup};
use crate::connector::{AgentError, Capability, Connector, on_path};
use crate::hook_cmd;

/// 설치하는 이벤트 10개와 matcher 유무(UserPromptSubmit, Stop, Interrupt는 matcher 없음).
/// hook마다 사용자 신뢰가 필요하므로 v1 상태에 쓰지 않는 PreCompact·PostCompact는 넣지 않는다.
pub const CODEX_EVENTS: [(&str, bool); 10] = [
    ("SessionStart", true),
    ("SessionEnd", true),
    ("UserPromptSubmit", false),
    ("PreToolUse", true),
    ("PermissionRequest", true),
    ("PostToolUse", true),
    ("SubagentStart", true),
    ("SubagentStop", true),
    ("Stop", false),
    ("Interrupt", false),
];

/// 세션 기록 첫 줄을 읽을 때의 상한. 첫 줄(`session_meta`)은 수십 KB다.
const TRANSCRIPT_HEAD_LIMIT: u64 = 4 * 1024 * 1024;

const NOTE: &str = "Codex asks you to trust each hook. The next time you open Codex, a \
\"Hooks need review\" prompt appears. Choose \"1. Review hooks\" and press t only on the 10 \
hooks whose Source is ~/.codex/hooks.json and whose command contains busypets. Avoid \
\"Trust all\": it also trusts your other hooks. Until you trust them, `codex exec` skips \
these hooks without a warning. Codex records trust per command, so if you move the app or \
reconnect Codex you must trust them again. Disconnecting leaves Codex's trust records in \
~/.codex/config.toml; they have no effect.";

pub struct CodexConnector;

impl CodexConnector {
    fn hooks_path(home: &Path) -> PathBuf {
        home.join(".codex").join("hooks.json")
    }

    fn groups(exe: &Path) -> Vec<HookGroup> {
        let command = hook_cmd(exe, AgentId::Codex, None);
        CODEX_EVENTS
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

/// `apply_patch` 본문에서 바뀌는 파일(절대 경로, 나온 순서, 중복 없음)과 `EditDetail`을 꺼낸다.
/// `EditDetail`은 첫 `Update File`의 첫 덩어리(old = ` `·`-` 줄, new = ` `·`+` 줄)에서 만든다.
/// `Update File`이 없으면 파일 전체로 본다(new는 첫 `Add File`의 내용).
fn parse_patch(patch: &str, cwd: &Path) -> (Vec<PathBuf>, EditDetail) {
    const HEADERS: [&str; 4] = [
        "*** Add File: ",
        "*** Update File: ",
        "*** Delete File: ",
        "*** Move to: ",
    ];
    let lines: Vec<&str> = patch.lines().collect();
    let mut files: Vec<PathBuf> = Vec::new();
    for line in &lines {
        if let Some(p) = HEADERS.iter().find_map(|h| line.strip_prefix(h)) {
            let path = abs(cwd, p.trim());
            if !files.contains(&path) {
                files.push(path);
            }
        }
    }

    if let Some(start) = lines
        .iter()
        .position(|l| l.starts_with("*** Update File: "))
    {
        // 머리(`*** Move to:`)를 건너뛰고, 첫 `@@` 줄이 있으면 그 다음부터 덩어리다.
        let mut i = start + 1;
        while lines.get(i).is_some_and(|l| l.starts_with("*** Move to: ")) {
            i += 1;
        }
        if lines.get(i).is_some_and(|l| l.starts_with("@@")) {
            i += 1;
        }
        let mut old = Vec::new();
        let mut new = Vec::new();
        for line in &lines[i.min(lines.len())..] {
            if line.starts_with("@@") || line.starts_with("***") {
                break;
            }
            match line.chars().next() {
                Some('-') => old.push(&line[1..]),
                Some('+') => new.push(&line[1..]),
                Some(' ') => {
                    old.push(&line[1..]);
                    new.push(&line[1..]);
                }
                // 빈 줄은 빈 문맥 줄로 본다.
                None => {
                    old.push("");
                    new.push("");
                }
                _ => {}
            }
        }
        let edit = EditDetail {
            old_text: Some(old.join("\n")),
            new_text: Some(new.join("\n")),
            whole_file: false,
        };
        return (files, edit);
    }

    // Add·Delete만 있는 패치는 파일 전체를 바꾼다.
    let added = lines
        .iter()
        .position(|l| l.starts_with("*** Add File: "))
        .map(|start| {
            lines[start + 1..]
                .iter()
                .take_while(|l| !l.starts_with("***"))
                .filter_map(|l| l.strip_prefix('+'))
                .collect::<Vec<_>>()
                .join("\n")
        });
    (
        files,
        EditDetail {
            old_text: None,
            new_text: added,
            whole_file: true,
        },
    )
}

/// `tool_name`·`tool_input`에서 도구 정보를 만든다.
fn tool_info(payload: &Value, cwd: &Path) -> Option<ToolInfo> {
    let name = str_field(payload, "tool_name")?.to_owned();
    let input = payload.get("tool_input").unwrap_or(&Value::Null);
    let mut info = ToolInfo {
        name: name.clone(),
        kind: ToolKind::Other,
        files: Vec::new(),
        command: None,
        edit: None,
    };
    match name.as_str() {
        "apply_patch" => {
            info.kind = ToolKind::Edit;
            let (files, edit) = parse_patch(str_field(input, "command").unwrap_or_default(), cwd);
            info.files = files;
            info.edit = Some(edit);
        }
        // 읽기도 `cat`·`wc` 같은 Bash로 온다.
        "Bash" => {
            info.kind = ToolKind::Exec;
            info.command = owned(input, "command");
        }
        // `collaboration*`(서브에이전트 도구)와 그 밖은 Other.
        _ => {}
    }
    Some(info)
}

/// 세션 기록 첫 줄에서 `source`·`originator`를 읽는다. 맨 위와 `payload` 아래를 모두 본다
/// (Step 0 실측 전이라 키 위치는 추정이다).
fn transcript_interactive(path: &Path) -> Option<bool> {
    let file = File::open(path).ok()?;
    let mut line = Vec::new();
    BufReader::new(file.take(TRANSCRIPT_HEAD_LIMIT))
        .read_until(b'\n', &mut line)
        .ok()?;
    let head: Value = serde_json::from_slice(&line).ok()?;
    let lookup = |key: &str| -> Option<String> {
        owned(&head, key).or_else(|| head.get("payload").and_then(|p| owned(p, key)))
    };
    let by_source = match lookup("source").as_deref() {
        Some("exec") => Some(false),
        Some("cli") => Some(true),
        _ => None,
    };
    by_source.or_else(|| match lookup("originator").as_deref() {
        Some("codex_exec") => Some(false),
        Some("codex-tui") => Some(true),
        _ => None,
    })
}

/// 에이전트 명령줄의 하위 명령이 `exec`(별칭 `e`)이면 헤드리스. 그 밖은 모른다.
fn parent_args_headless(args: &str) -> Option<bool> {
    // 값을 받는 전역 옵션(그 다음 낱말은 하위 명령이 아니다).
    const VALUE_FLAGS: [&str; 16] = [
        "-c",
        "--config",
        "-m",
        "--model",
        "-p",
        "--profile",
        "-C",
        "--cd",
        "-s",
        "--sandbox",
        "-a",
        "--ask-for-approval",
        "-i",
        "--image",
        "--enable",
        "--disable",
    ];
    let words: Vec<&str> = args.split_whitespace().collect();
    // 실행 파일(`node …/codex.js`처럼 앞에 해석기가 올 수 있다)을 건너뛴다.
    let program = words
        .iter()
        .position(|w| {
            Path::new(w)
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("codex"))
        })
        .unwrap_or(0);
    let mut rest = words.iter().skip(program + 1);
    while let Some(w) = rest.next() {
        if w.starts_with('-') {
            if VALUE_FLAGS.contains(w) {
                rest.next();
            }
            continue;
        }
        return matches!(*w, "exec" | "e").then_some(false);
    }
    None
}

impl Connector for CodexConnector {
    fn id(&self) -> AgentId {
        AgentId::Codex
    }

    fn display_name(&self) -> &'static str {
        "Codex CLI"
    }

    fn capability(&self) -> Capability {
        Capability::Full
    }

    fn detect(&self, home: &Path) -> bool {
        home.join(".codex").is_dir() || on_path("codex")
    }

    fn config_files(&self, home: &Path) -> Vec<PathBuf> {
        vec![Self::hooks_path(home)]
    }

    fn is_installed(&self, home: &Path, exe: &Path) -> bool {
        config_merge::file_contains_all(&Self::hooks_path(home), &Self::groups(exe))
    }

    fn has_entries(&self, home: &Path) -> bool {
        config_merge::file_has_ours(&Self::hooks_path(home))
    }

    /// `config.toml`은 건드리지 않는다(hook 신뢰는 사용자가 Codex 안에서 한다).
    fn install(&self, home: &Path, exe: &Path) -> Result<(), AgentError> {
        config_merge::install_groups(&Self::hooks_path(home), &Self::groups(exe))
    }

    fn uninstall(&self, home: &Path) -> Result<(), AgentError> {
        config_merge::uninstall_groups(&Self::hooks_path(home))
    }

    fn parse(&self, req: &HookRequest, now_ms: u64) -> Option<CommonEvent> {
        let p = &req.payload;
        let event = str_field(p, "hook_event_name")?;
        let session = str_field(p, "session_id")?;
        let cwd = PathBuf::from(str_field(p, "cwd").unwrap_or_default());
        let kind = match event {
            // 대화형은 세션을 연 때가 아니라 첫 프롬프트 때 온다(c-i1).
            "SessionStart" => EventKind::SessionStart {
                source: owned(p, "source"),
            },
            "SessionEnd" => EventKind::SessionEnd {
                reason: owned(p, "reason"),
            },
            "UserPromptSubmit" => EventKind::PromptSubmit,
            "PreToolUse" => EventKind::ToolStart(tool_info(p, &cwd)?),
            // Codex에는 실패 이벤트도 종료 코드 필드도 없다(c6). 늘 ok:true.
            "PostToolUse" => EventKind::ToolEnd {
                tool: tool_info(p, &cwd),
                ok: true,
            },
            "PermissionRequest" => EventKind::PermissionWait,
            "SubagentStart" => EventKind::SubagentStart {
                id: owned(p, "agent_id"),
            },
            "SubagentStop" => EventKind::SubagentStop {
                id: owned(p, "agent_id"),
            },
            "Stop" => EventKind::Stop,
            // Esc는 Interrupt만, SIGINT는 Interrupt → SessionEnd.
            "Interrupt" => EventKind::Interrupt,
            "PreCompact" => EventKind::Compact,
            // PostCompact 등은 상태에 쓰지 않는다.
            _ => return None,
        };
        Some(CommonEvent {
            key: SessionKey {
                agent: AgentId::Codex,
                id: session.to_owned(),
            },
            at_ms: now_ms,
            cwd,
            ppid: req.ppid,
            interactive: None,
            // 서브에이전트 이벤트는 부모 `session_id`에 `agent_id`가 붙어 온다(c7).
            from_subagent: str_field(p, "agent_id").is_some(),
            creates_session: true,
            kind,
        })
    }

    /// 세션 기록 첫 줄의 `source`(보조 `originator`), 못 읽으면 부모 명령줄의 `exec`(질문 3).
    /// hook 환경 변수로는 구별할 수 없다.
    fn interactive(&self, req: &HookRequest, parent_args: Option<&str>) -> Option<bool> {
        str_field(&req.payload, "transcript_path")
            .and_then(|t| transcript_interactive(Path::new(t)))
            .or_else(|| parent_args.and_then(parent_args_headless))
    }

    fn is_pre_edit(&self, req: &HookRequest) -> bool {
        str_field(&req.payload, "hook_event_name") == Some("PreToolUse")
            && str_field(&req.payload, "tool_name") == Some("apply_patch")
    }

    /// Claude와 같은 형식. 모델은 머리글 없는 developer 메시지로 받으므로 문구가
    /// `⚠ busypets:`로 시작해야 한다(질문 2 c5·c-i3, Task 5 문구가 그렇다).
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
        Some(NOTE)
    }
}
