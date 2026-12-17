//! 앱 쪽 서버. 연결마다 요청 한 줄을 읽고 응답 한 줄을 쓴 뒤 닫는다.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::path::prepare_socket_dir;
use crate::protocol::{HookReply, HookRequest, decode_request, encode_reply};

/// 한 연결이 서버 스레드를 붙잡는 상한. hook은 90ms 뒤 포기하므로 넉넉하다.
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(2);
/// 요청 한 줄 상한. hook은 stdin을 최대 1MB 읽는다.
const MAX_REQUEST_BYTES: u64 = 2 * 1024 * 1024;
/// accept 오류(`EMFILE` 등) 뒤 다시 받기까지 쉬는 시간. 바쁜 루프를 막는다.
const ACCEPT_ERROR_BACKOFF: Duration = Duration::from_millis(50);

pub struct Server {
    listener: UnixListener,
    handle: ServerHandle,
}

/// 다른 스레드에서 `Server::serve`를 멈춘다. `Server::handle`로 얻는다(serve 전에).
#[derive(Clone)]
pub struct ServerHandle {
    path: PathBuf,
    stopped: Arc<AtomicBool>,
    // bind한 소켓 파일의 (dev, ino, ctime). 같은 경로에 나중에 bind한 다른 서버의 파일은 지우지 않는다.
    // Linux는 지운 파일의 inode 번호를 바로 다시 쓰므로 (dev, ino)만으로는 새 파일과 구분되지 않는다
    // (CI ubuntu에서 `stop_keeps_socket_of_newer_server` 실패, 2026-12-17). 만든 시각(ctime, ns)을 함께 본다.
    file_id: Option<FileId>,
}

impl Server {
    /// 대체 경로면 비공개 폴더를 준비한다(`prepare_socket_dir`).
    /// 남은 소켓 파일은 연결해 보고 응답이 없을 때만 지운다. 다른 서버가 살아 있으면 `AddrInUse`.
    pub fn bind(path: &Path) -> io::Result<Server> {
        prepare_socket_dir(path)?;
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
        let listener = UnixListener::bind(path)?;
        Ok(Server {
            listener,
            handle: ServerHandle {
                path: path.to_path_buf(),
                stopped: Arc::new(AtomicBool::new(false)),
                file_id: file_id(path),
            },
        })
    }

    pub fn handle(&self) -> ServerHandle {
        self.handle.clone()
    }

    /// 연결마다 짧은 스레드에서 `handler`를 부른다. `ServerHandle::stop`이 불릴 때까지 돌아오지 않는다.
    pub fn serve(self, handler: impl Fn(HookRequest) -> HookReply + Send + Sync + 'static) {
        let handler = Arc::new(handler);
        loop {
            let accepted = self.listener.accept();
            if self.handle.is_stopped() {
                break;
            }
            let stream = match accepted {
                Ok((stream, _)) => stream,
                Err(_) => {
                    std::thread::sleep(ACCEPT_ERROR_BACKOFF);
                    continue;
                }
            };
            let handler = handler.clone();
            let _ = std::thread::Builder::new()
                .name("pet-ipc-conn".into())
                .spawn(move || {
                    let _ = handle(stream, &*handler);
                });
        }
        self.handle.remove_socket_file();
    }
}

impl ServerHandle {
    /// accept 루프를 끝내고 소켓 파일을 지운다. 여러 번 불러도 된다.
    /// 깨우기 연결을 위해 소켓 파일이 아직 있어야 하므로, 파일을 먼저 지우지 말고 이것을 부른다.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        // accept에서 기다리는 serve를 깨운다. 깨어난 serve는 stopped를 보고 끝난다.
        let _ = UnixStream::connect(&self.path);
        self.remove_socket_file();
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    pub fn socket_path(&self) -> &Path {
        &self.path
    }

    fn remove_socket_file(&self) {
        if self.file_id.is_some() && file_id(&self.path) == self.file_id {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

type FileId = (u64, u64, i64, i64);

fn file_id(path: &Path) -> Option<FileId> {
    std::fs::symlink_metadata(path)
        .ok()
        .map(|m| (m.dev(), m.ino(), m.ctime(), m.ctime_nsec()))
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
