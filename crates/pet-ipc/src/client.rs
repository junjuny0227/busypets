//! hook 쪽 클라이언트.
//!
//! std의 Unix 소켓에는 연결 제한이 없으므로 소켓 작업을 별도 스레드에서 하고,
//! 호출한 쪽은 `recv_timeout(남은 시간)`으로 기다린다. 마감이 지나면 그 스레드를 버리고 None.
//! 스레드 안에서도 남은 시간으로 쓰기·읽기 제한을 건다(계획 1 `hook_client`).

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::protocol::{HookReply, HookRequest, decode_reply, encode_request};

/// 연결, 쓰기, 읽기 전체가 `budget` 안에 끝난다. 앱 없음, 응답 없음, 오류는 모두 None.
pub fn send(path: &Path, req: &HookRequest, budget: Duration) -> Option<HookReply> {
    let deadline = Instant::now() + budget;
    let line = encode_request(req);
    let path = path.to_path_buf();

    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("pet-ipc-send".into())
        .spawn(move || {
            let _ = tx.send(exchange(&path, &line, deadline));
        })
        .ok()?;

    let left = deadline.checked_duration_since(Instant::now())?;
    rx.recv_timeout(left).ok().flatten()
}

fn exchange(path: &Path, line: &str, deadline: Instant) -> Option<HookReply> {
    // 남은 시간이 없으면 None. 0이나 None을 제한으로 넘기면 무제한이 되므로 여기서 끊는다.
    let left = || {
        deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
    };
    let mut stream = UnixStream::connect(path).ok()?;
    stream.set_write_timeout(Some(left()?)).ok()?;
    stream.write_all(line.as_bytes()).ok()?;
    stream.set_read_timeout(Some(left()?)).ok()?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply).ok()?;
    decode_reply(&reply)
}
