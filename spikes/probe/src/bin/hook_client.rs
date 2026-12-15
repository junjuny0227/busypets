//! hook_client: 실제 hook 하위 명령의 최소판.
//!
//! stdin 전체를 읽은 뒤 `$PROBE_SOCK`(기본 `spikes/out/probe.sock`)에 보내고 한 줄 응답을 기다린다.
//! 연결 + 쓰기 + 읽기를 합쳐 100ms 안에 끝내지 못하면 포기한다.
//! 응답이 비어 있지 않으면 그대로 stdout에 쓴다. 그 밖의 경우(없음, 거부, 시간 초과, 오류)는
//! 출력 없이 종료 코드 0으로 끝난다.
//!
//! 제한 방식: std에는 Unix 소켓 연결 제한이 없으므로, 소켓 작업을 별도 스레드에서 하고
//! 메인 스레드가 `recv_timeout`으로 전체 마감(100ms)을 기다린다. 마감이 지나면 스레드를 버린 채
//! `process::exit(0)`으로 끝난다. 스레드 안에서는 남은 시간으로 읽기/쓰기 제한도 건다.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const BUDGET: Duration = Duration::from_millis(100);

fn exchange(sock: &str, payload: &[u8], deadline: Instant) -> Option<String> {
    let mut stream = UnixStream::connect(sock).ok()?;
    let left = || deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero());
    stream.set_write_timeout(left()).ok()?;
    stream.write_all(payload).ok()?;
    stream.write_all(b"\n").ok()?;
    stream.set_read_timeout(left()).ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    Some(line)
}

fn main() {
    let start = Instant::now();
    let mut payload = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut payload);
    while payload.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        payload.pop();
    }
    let sock = std::env::var("PROBE_SOCK").unwrap_or_else(|_| "spikes/out/probe.sock".into());
    let deadline = start + BUDGET;

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(exchange(&sock, &payload, deadline));
    });
    let left = deadline.saturating_duration_since(Instant::now());
    if let Ok(Some(reply)) = rx.recv_timeout(left) {
        if !reply.trim().is_empty() {
            print!("{reply}");
            let _ = std::io::stdout().flush();
        }
    }
    std::process::exit(0);
}
