//! 연결부 네 곳이 함께 쓰는 도우미: payload 필드 읽기, cwd 기준 경로, Claude 모양 hook 그룹,
//! PreToolUse 컨텍스트 출력.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::config_merge::HookGroup;

/// 문자열 필드. 없거나 문자열이 아니면 None.
pub(crate) fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str()
}

/// 문자열 필드를 복사해 돌려준다.
pub(crate) fn owned(v: &Value, key: &str) -> Option<String> {
    str_field(v, key).map(str::to_owned)
}

/// 절대 경로로. 상대 경로면 cwd와 합친다.
pub(crate) fn abs(cwd: &Path, p: &str) -> PathBuf {
    let p = Path::new(p);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

/// 이벤트마다 같은 handler를 넣는 그룹 목록. matcher가 있는 이벤트는 `"*"`.
pub(crate) fn groups_for(events: &[(&str, bool)], handler: &Value) -> Vec<HookGroup> {
    events
        .iter()
        .map(|&(event, has_matcher)| HookGroup {
            event: event.to_owned(),
            matcher: has_matcher.then(|| "*".to_owned()),
            handler: handler.clone(),
        })
        .collect()
}

/// `hookSpecificOutput.additionalContext`로 PreToolUse에 컨텍스트만 넣는 출력(Claude·Codex).
/// 빈 문구면 빈 문자열.
pub(crate) fn pre_tool_use_context(text: &str) -> String {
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
