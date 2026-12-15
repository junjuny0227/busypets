//! hooklog: 에이전트 hook 입력을 기록하는 실험용 실행 파일.
//!
//! `hooklog --agent <claude|codex|gemini|copilot> [--event <이름>]`
//! stdin JSON과 환경 정보를 한 줄로 묶어 `$HOOKLOG_OUT`(기본 `spikes/out/hooks.jsonl`)에 덧붙인다.
//! `--event`는 payload에 이벤트 이름이 없는 에이전트(Copilot camelCase 형식)용이다.
//! 출력 없이 종료 코드 0으로 끝난다. 단 `HOOKLOG_WARN=1`이고 수정 직전 이벤트이면
//! 그 에이전트 형식의 경고 JSON을 stdout에 쓴다(수정은 막지 않는다).

use std::io::{IsTerminal, Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

/// 스펙 6.2절의 경고 문구 예시.
const WARNING: &str = "⚠ agent-pet: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).";

const ENV_PREFIXES: [&str; 4] = ["CLAUDE_", "CODEX_", "GEMINI_", "COPILOT_"];
const ENV_EXACT: [&str; 2] = ["TERM", "TERM_PROGRAM"];
const SECRET_MARKERS: [&str; 4] = ["TOKEN", "KEY", "SECRET", "PASSWORD"];

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        argv.iter()
            .position(|a| a == name)
            .and_then(|i| argv.get(i + 1))
            .cloned()
            .unwrap_or_default()
    };
    let agent = arg("--agent");

    let mut raw = String::new();
    let _ = std::io::stdin().read_to_string(&mut raw);
    let input = serde_json::from_str::<Value>(&raw).unwrap_or(Value::String(raw));

    // payload의 hook_event_name이 우선, 없으면 --event 값.
    let event = input["hook_event_name"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| arg("--event"));

    let warning = if std::env::var("HOOKLOG_WARN").as_deref() == Ok("1") {
        warning_output(&agent, &event, &input)
    } else {
        None
    };

    let record = json!({
        "ts_ms": SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        "agent": agent,
        "input": input,
        "argv": argv,
        "env": filtered_env(),
        // 헤드리스 판별 단서를 찾으려고 모든 환경 변수의 이름만 남긴다(값은 남기지 않는다).
        "env_keys": env_keys(),
        "isatty": {
            "stdin": std::io::stdin().is_terminal(),
            "stdout": std::io::stdout().is_terminal(),
            "stderr": std::io::stderr().is_terminal(),
        },
        "ppid": std::os::unix::process::parent_id(),
        "parent_cmd": parent_cmd(),
        "warned": warning.is_some(),
    });
    append_line(&record.to_string());

    if let Some(out) = warning {
        let _ = std::io::stdout().write_all(out.to_string().as_bytes());
    }
}

/// 에이전트별 수정 직전(또는 직후) 경고 출력. 해당하지 않으면 None.
/// 어느 형식도 수정을 막지 않는다(막는 결정 값을 넣지 않고, 종료 코드는 항상 0).
fn warning_output(agent: &str, event: &str, input: &Value) -> Option<Value> {
    let tool = input["tool_name"]
        .as_str()
        .or(input["toolName"].as_str())
        .unwrap_or("");
    match agent {
        // Claude Code: PreToolUse + 파일 수정 도구. permissionDecision을 넣지 않아
        // 평소 권한 흐름을 그대로 두고, additionalContext만 덧붙인다.
        "claude" => (event == "PreToolUse"
            && matches!(tool, "Edit" | "Write" | "MultiEdit" | "NotebookEdit"))
        .then(|| hook_specific("PreToolUse", json!({}))),
        // Codex CLI: Claude와 같은 모양. 파일 수정 도구는 apply_patch.
        "codex" => (event == "PreToolUse" && matches!(tool, "apply_patch" | "Edit" | "Write"))
            .then(|| hook_specific("PreToolUse", json!({}))),
        // Gemini CLI: 문서상 BeforeTool에는 additionalContext가 없다(AfterTool에만 있음).
        // 실측에서 어느 쪽이 모델에 닿는지 보려고 둘 다 낸다. BeforeTool은 decision "allow"를 명시.
        "gemini" => match (event, tool) {
            ("BeforeTool", "write_file" | "replace") => {
                Some(hook_specific("BeforeTool", json!({ "decision": "allow" })))
            }
            ("AfterTool", "write_file" | "replace") => Some(hook_specific("AfterTool", json!({}))),
            _ => None,
        },
        // Copilot CLI(camelCase 형식): 최상위 additionalContext. permissionDecision은 넣지 않는다.
        "copilot" => (event == "preToolUse"
            && matches!(
                tool,
                "edit" | "create" | "write" | "str_replace" | "str_replace_editor" | "apply_patch"
            ))
        .then(|| json!({ "additionalContext": WARNING })),
        _ => None,
    }
}

/// `{"hookSpecificOutput":{"hookEventName":<event>,"additionalContext":WARNING}}`에 `extra`의 최상위 키를 더한다.
fn hook_specific(event: &str, extra: Value) -> Value {
    let mut out = json!({
        "hookSpecificOutput": { "hookEventName": event, "additionalContext": WARNING }
    });
    if let (Some(o), Some(e)) = (out.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    out
}

fn filtered_env() -> Value {
    let mut map = Map::new();
    for (k, v) in std::env::vars() {
        let wanted = ENV_EXACT.contains(&k.as_str()) || ENV_PREFIXES.iter().any(|p| k.starts_with(p));
        if !wanted {
            continue;
        }
        let secret = SECRET_MARKERS.iter().any(|m| k.contains(m));
        map.insert(k, Value::String(if secret { "<redacted>".into() } else { v }));
    }
    Value::Object(map)
}

/// 부모 프로세스 명령줄의 앞 세 낱말(헤드리스 판별 단서. 프롬프트 원문이 남지 않게 자른다).
fn parent_cmd() -> String {
    let ppid = std::os::unix::process::parent_id().to_string();
    std::process::Command::new("ps")
        .args(["-o", "args=", "-p", &ppid])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .take(3)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

fn env_keys() -> Vec<String> {
    let mut keys: Vec<String> = std::env::vars_os()
        .map(|(k, _)| k.to_string_lossy().into_owned())
        .collect();
    keys.sort();
    keys
}

fn append_line(line: &str) {
    let path = std::env::var("HOOKLOG_OUT")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../out/hooks.jsonl").to_string());
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{line}");
    }
}
