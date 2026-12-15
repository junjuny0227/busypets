//! `busypets hook`: stdin의 hook payload를 앱 소켓으로 넘기고 응답 stdout만 쓴다.
//!
//! 이 경로는 std와 `pet-ipc`(요청 payload를 담는 `serde_json::Value` 포함)만 쓴다(계획 1 질문 4).
//! 앱이 없거나, 응답이 없거나, 입력·인자가 틀리거나, stdout이 닫혔거나, panic이 나도
//! **아무것도 출력하지 않고 종료 코드 0**이다. Copilot `preToolUse`는 0이 아닌 코드를 도구 거절로 다룬다.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::time::Duration;

use pet_ipc::{FORWARDED_ENV, HOOK_BUDGET_MS, HookRequest, send, socket_path};

use crate::cli::{self, Command};
use crate::paths;

/// stdin에서 읽는 최대 크기. 넘으면 보내지 않는다.
const MAX_STDIN_BYTES: u64 = 1024 * 1024;

pub fn run(args: &[String]) -> ! {
    // panic 메시지도 stderr에 내지 않는다.
    std::panic::set_hook(Box::new(|_| {}));
    let _ = std::panic::catch_unwind(|| forward(args));
    std::process::exit(0)
}

fn forward(args: &[String]) {
    let Ok(Command::Hook { agent, event }) = cli::parse(args) else {
        return;
    };
    let Some(payload) = read_payload() else {
        return;
    };
    let env: BTreeMap<String, String> = FORWARDED_ENV
        .iter()
        .filter_map(|key| Some((key.to_string(), std::env::var(key).ok()?)))
        .collect();
    let req = HookRequest {
        agent,
        event,
        // 셸일 수 있다. 에이전트 pid는 엔진이 정한다(Task 13).
        ppid: Some(std::os::unix::process::parent_id()),
        env,
        payload,
    };
    let socket = socket_path(&paths::data_dir());
    let Some(reply) = send(&socket, &req, Duration::from_millis(HOOK_BUDGET_MS)) else {
        return;
    };
    if reply.stdout.is_empty() {
        return;
    }
    // `print!`는 닫힌 stdout에서 panic한다. 쓰기 오류는 무시한다.
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(reply.stdout.as_bytes());
    let _ = out.flush();
}

fn read_payload() -> Option<serde_json::Value> {
    let mut input = Vec::new();
    std::io::stdin()
        .lock()
        .take(MAX_STDIN_BYTES + 1)
        .read_to_end(&mut input)
        .ok()?;
    if input.len() as u64 > MAX_STDIN_BYTES {
        return None;
    }
    serde_json::from_slice(&input).ok()
}
