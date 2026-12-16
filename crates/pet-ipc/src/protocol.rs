//! hook과 앱 사이의 한 줄 JSON 메시지.
//!
//! 요청: `{"v":1,"agent":"copilot","event":"preToolUse","ppid":123,"env":{…},"payload":{…}}`
//! 응답: `{"v":1,"stdout":"…"}` (빈 문자열이면 hook은 아무것도 출력하지 않는다)

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 메시지 형식 번호(`v`). 다른 값이 오면 읽지 않는다.
pub const PROTOCOL_VERSION: u32 = 1;

/// hook의 연결·쓰기·읽기 전체 마감(ms). 계획 1 질문 4의 최악 약 110ms를 스펙의 "약 100ms" 안에 넣는다.
pub const HOOK_BUDGET_MS: u64 = 90;

/// 헤드리스 판별(질문 3)에 쓰는 환경 변수.
const HEADLESS_ENV: &[&str] = &[
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_PID",
    "COPILOT_RUN_APP",
];

/// 펫 클릭으로 에이전트 창을 찾는 데 쓰는 터미널 식별 환경 변수(계획 4 Task 7a, 스펙 6.6.1).
/// `VSCODE_*`는 넣지 않는다(`TERM_PROGRAM=vscode`로 충분하다).
/// `ORCA_TERMINAL_HANDLE`은 Orca 터미널 id(`term_<uuid>`), `__CFBundleIdentifier`는 셸을 띄운 터미널 앱의 번들 ID다
/// (계획 4 Task 7a Step 0 실측). `CMUX_SOCKET_CAPABILITY`, `ORCA_*TOKEN` 같은 비밀 값은 넣지 않는다.
pub const TERMINAL_ENV: &[&str] = &[
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "ITERM_SESSION_ID",
    "TERM_SESSION_ID",
    "CMUX_WORKSPACE_ID",
    "CMUX_SURFACE_ID",
    "ORCA_TERMINAL_HANDLE",
    "__CFBundleIdentifier",
];

const FORWARDED_LEN: usize = HEADLESS_ENV.len() + TERMINAL_ENV.len();

const fn forwarded() -> [&'static str; FORWARDED_LEN] {
    let mut out = [""; FORWARDED_LEN];
    let mut i = 0;
    while i < HEADLESS_ENV.len() {
        out[i] = HEADLESS_ENV[i];
        i += 1;
    }
    let mut j = 0;
    while j < TERMINAL_ENV.len() {
        out[i + j] = TERMINAL_ENV[j];
        j += 1;
    }
    out
}

const FORWARDED: [&str; FORWARDED_LEN] = forwarded();

/// hook 환경에서 앱으로 넘기는 환경 변수: 헤드리스 판별 키와 `TERMINAL_ENV`.
pub const FORWARDED_ENV: &[&str] = &FORWARDED;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HookRequest {
    pub agent: String,
    /// `--event` 인자가 있을 때만 담는다(Copilot은 payload에 이벤트 이름이 없다).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    #[serde(default)]
    pub ppid: Option<u32>,
    /// `FORWARDED_ENV` 중 hook 환경에 있는 키만.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookReply {
    pub stdout: String,
}

impl HookReply {
    pub fn empty() -> Self {
        HookReply {
            stdout: String::new(),
        }
    }
}

// 공개 타입에 `v`를 두지 않으려고 줄 단위로만 감싼다.
#[derive(Serialize)]
struct Out<'a, T> {
    v: u32,
    #[serde(flatten)]
    body: &'a T,
}

#[derive(Deserialize)]
struct In<T> {
    v: u32,
    #[serde(flatten)]
    body: T,
}

fn encode<T: Serialize>(body: &T) -> String {
    let mut line = serde_json::to_string(&Out {
        v: PROTOCOL_VERSION,
        body,
    })
    .expect("protocol types always serialize");
    line.push('\n');
    line
}

fn decode<T: for<'de> Deserialize<'de>>(line: &str) -> Option<T> {
    let msg: In<T> = serde_json::from_str(line.trim_end()).ok()?;
    (msg.v == PROTOCOL_VERSION).then_some(msg.body)
}

/// 요청 한 줄(끝에 `\n` 포함).
pub fn encode_request(req: &HookRequest) -> String {
    encode(req)
}

pub fn decode_request(line: &str) -> Option<HookRequest> {
    decode(line)
}

/// 응답 한 줄(끝에 `\n` 포함).
pub fn encode_reply(reply: &HookReply) -> String {
    encode(reply)
}

pub fn decode_reply(line: &str) -> Option<HookReply> {
    decode(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forwarded_env_has_terminal_keys() {
        for key in [
            "TERM_PROGRAM",
            "TERM_PROGRAM_VERSION",
            "ITERM_SESSION_ID",
            "TERM_SESSION_ID",
            "CMUX_WORKSPACE_ID",
            "CMUX_SURFACE_ID",
            "ORCA_TERMINAL_HANDLE",
            "__CFBundleIdentifier",
        ] {
            assert!(TERMINAL_ENV.contains(&key), "{key} not in TERMINAL_ENV");
            assert!(FORWARDED_ENV.contains(&key), "{key} not forwarded");
        }
        for key in TERMINAL_ENV {
            assert!(FORWARDED_ENV.contains(key), "{key} not forwarded");
        }
        assert!(FORWARDED_ENV.contains(&"CLAUDE_PID"));
        assert!(!FORWARDED_ENV.iter().any(|k| k.starts_with("VSCODE_")));
        assert!(
            !FORWARDED_ENV
                .iter()
                .any(|k| k.contains("TOKEN") || k.contains("CAPABILITY"))
        );
    }
}
