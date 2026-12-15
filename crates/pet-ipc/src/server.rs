//! 앱 쪽 서버. 연결마다 요청 한 줄을 읽고 응답 한 줄을 쓴 뒤 닫는다.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::protocol::{HookReply, HookRequest, decode_request, encode_reply};

/// 한 연결이 서버 스레드를 붙잡는 상한. hook은 90ms 뒤 포기하므로 넉넉하다.
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(2);
/// 요청 한 줄 상한. hook은 stdin을 최대 1MB 읽는다.
const MAX_REQUEST_BYTES: u64 = 2 * 1024 * 1024;

pub struct Server {
    listener: UnixListener,
}

impl Server {
    /// 남은 소켓 파일은 연결해 보고 응답이 없을 때만 지운다. 다른 서버가 살아 있으면 `AddrInUse`.
    pub fn bind(path: &Path) -> io::Result<Server> {
        match std::fs::symlink_metadata(path) {
            Ok(meta) if meta.file_type().is_socket() => {
                if UnixStream::connect(path).is_ok() {
                    return Err(io::Error::new(
                        io::ErrorKind::AddrInUse,
                        format!("another server is listening on {}", path.display()),
                    ));
                }
                std::fs::remove_file(path)?;
            }
            // 소켓이 아닌 파일은 지우지 않는다. 아래 bind가 오류를 낸다.
            _ => {}
        }
        Ok(Server {
            listener: UnixListener::bind(path)?,
        })
    }

    /// 연결마다 짧은 스레드에서 `handler`를 부른다. 돌아오지 않는다(리스너 오류 때만 끝난다).
    pub fn serve(self, handler: impl Fn(HookRequest) -> HookReply + Send + Sync + 'static) {
        let handler = Arc::new(handler);
        for stream in self.listener.incoming() {
            let Ok(stream) = stream else { continue };
            let handler = handler.clone();
            let _ = std::thread::Builder::new()
                .name("pet-ipc-conn".into())
                .spawn(move || {
                    let _ = handle(stream, &*handler);
                });
        }
    }
}

fn handle(stream: UnixStream, handler: &dyn Fn(HookRequest) -> HookReply) -> Option<()> {
    stream.set_read_timeout(Some(CONNECTION_TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(CONNECTION_TIMEOUT)).ok()?;
    let mut line = String::new();
    BufReader::new((&stream).take(MAX_REQUEST_BYTES))
        .read_line(&mut line)
        .ok()?;
    let req = decode_request(&line)?;
    let reply = handler(req);
    (&stream).write_all(encode_reply(&reply).as_bytes()).ok()
}
