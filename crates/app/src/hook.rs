//! `busypets hook`: stdin의 hook payload를 앱 소켓으로 넘기고 응답 stdout만 쓴다.
//!
//! 이 경로는 std와 `pet-ipc`(요청 payload를 담는 `serde_json::Value` 포함)만 쓴다(계획 1 질문 4).
//! 앱이 없거나, 응답이 없거나, 입력·인자가 틀리거나, stdin이 마감까지 닫히지 않거나, stdout이 닫혔거나, panic이 나도
//! **아무것도 출력하지 않고 종료 코드 0**이다. Copilot `preToolUse`는 0이 아닌 코드를 도구 거절로 다룬다.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use pet_ipc::{FORWARDED_ENV, HOOK_BUDGET_MS, HookRequest, send, socket_path};

use crate::cli::{self, Command};
use crate::paths;

/// stdin에서 읽는 최대 크기. 넘으면 보내지 않는다.
const MAX_STDIN_BYTES: u64 = 1024 * 1024;
/// stdin을 기다리는 한 번의 최대 길이.
const STDIN_POLL: Duration = Duration::from_millis(5);

pub fn run(args: &[String]) -> ! {
    // 마감은 hook 전체(stdin 읽기 + 소켓)에 건다.
    let deadline = Instant::now() + Duration::from_millis(HOOK_BUDGET_MS);
    // panic 메시지도 stderr에 내지 않는다.
    std::panic::set_hook(Box::new(|_| {}));
    let _ = std::panic::catch_unwind(|| forward(args, deadline));
    // stdin을 읽던 스레드가 남아 있어도 여기서 끝난다.
    std::process::exit(0)
}

fn forward(args: &[String], deadline: Instant) {
    let Ok(Command::Hook { agent, event }) = cli::parse(args) else {
        return;
    };
    let Some(payload) = read_payload(deadline) else {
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
    // 남은 시간이 없으면 보내지 않는다(`send`에 0을 주면 마감이 없어진다).
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return;
    }
    let Some(reply) = send(&socket, &req, left) else {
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

/// stdin을 도우미 스레드에서 읽고 `deadline`까지만 기다린다.
/// 에이전트가 stdin을 닫지 않으면 아무것도 보내지 않는다.
fn read_payload(deadline: Instant) -> Option<serde_json::Value> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("hook-stdin".into())
        .spawn(move || {
            let mut input = Vec::new();
            let read = std::io::stdin()
                .lock()
                .take(MAX_STDIN_BYTES + 1)
                .read_to_end(&mut input);
            let _ = tx.send(read.map(|_| input));
        })
        .ok()?;
    // 90ms 한 번으로 기다리면 macOS가 타이머를 늦춰 10–60ms 늦게 깨는 것을 봤다(release 실측).
    // 짧게 나눠 기다리면 마감을 지킨다.
    let input = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        match rx.recv_timeout(left.min(STDIN_POLL)) {
            Ok(read) => break read.ok()?,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    };
    if input.len() as u64 > MAX_STDIN_BYTES {
        return None;
    }
    serde_json::from_slice(&input).ok()
}
