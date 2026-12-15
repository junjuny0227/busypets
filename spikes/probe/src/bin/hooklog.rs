//! hooklog: 에이전트 hook 입력을 기록하는 실험용 실행 파일.
//!
//! `hooklog --agent <claude|codex|gemini|copilot>`
//! stdin JSON과 환경 정보를 한 줄로 묶어 `$HOOKLOG_OUT`(기본 `spikes/out/hooks.jsonl`)에 덧붙인다.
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
    let agent = argv
        .iter()
        .position(|a| a == "--agent")
        .and_then(|i| argv.get(i + 1))
        .cloned()
        .unwrap_or_default();

    let mut raw = String::new();
    let _ = std::io::stdin().read_to_string(&mut raw);
    let input = serde_json::from_str::<Value>(&raw).unwrap_or(Value::String(raw));

    let warning = if std::env::var("HOOKLOG_WARN").as_deref() == Ok("1") {
        warning_output(&agent, &input)
    } else {
        None
    };

    let record = json!({
        "ts_ms": SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        "agent": agent,
        "input": input,
        "argv": argv,
        "env": filtered_env(),
        "isatty": {
            "stdin": std::io::stdin().is_terminal(),
            "stdout": std::io::stdout().is_terminal(),
            "stderr": std::io::stderr().is_terminal(),
        },
        "ppid": std::os::unix::process::parent_id(),
        "warned": warning.is_some(),
    });
    append_line(&record.to_string());

    if let Some(out) = warning {
        let _ = std::io::stdout().write_all(out.to_string().as_bytes());
    }
}

/// 에이전트별 수정 직전 경고 출력. 해당하지 않으면 None.
fn warning_output(agent: &str, input: &Value) -> Option<Value> {
    match agent {
        // Claude Code: PreToolUse + 파일 수정 도구. permissionDecision을 넣지 않아
        // 평소 권한 흐름을 그대로 두고, additionalContext만 덧붙인다.
        "claude" => {
            let is_pre = input["hook_event_name"] == "PreToolUse";
            let is_edit = matches!(
                input["tool_name"].as_str(),
                Some("Edit" | "Write" | "MultiEdit" | "NotebookEdit")
            );
            (is_pre && is_edit).then(|| {
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PreToolUse",
                        "additionalContext": WARNING,
                    }
                })
            })
        }
        _ => None,
    }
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
