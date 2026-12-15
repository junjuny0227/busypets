use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pet_ipc::{
    HOOK_BUDGET_MS, HookReply, HookRequest, Server, prepare_socket_dir, send, socket_path,
};
use serde_json::json;

// 소켓 경로 길이 제한(macOS 104바이트)을 넘지 않게 짧은 임시 폴더를 쓴다.
fn short_dir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("bp")
        .tempdir_in("/tmp")
        .unwrap()
}

fn sock(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("pet.sock")
}

fn request() -> HookRequest {
    let mut env = BTreeMap::new();
    env.insert("COPILOT_RUN_APP".to_string(), "1".to_string());
    HookRequest {
        agent: "copilot".into(),
        event: Some("preToolUse".into()),
        ppid: Some(123),
        env,
        payload: json!({"toolName": "edit", "cwd": "/tmp"}),
    }
}

fn budget() -> Duration {
    Duration::from_millis(HOOK_BUDGET_MS)
}

fn serve_in_background(path: &Path, reply: &'static str) -> Arc<Mutex<Vec<HookRequest>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let server = Server::bind(path).unwrap();
    let log = seen.clone();
    std::thread::spawn(move || {
        server.serve(move |req| {
            log.lock().unwrap().push(req);
            HookReply {
                stdout: reply.into(),
            }
        })
    });
    seen
}

#[test]
fn round_trip() {
    let dir = short_dir();
    let path = sock(&dir);
    let seen = serve_in_background(&path, "hi");

    let reply = send(&path, &request(), budget());

    assert_eq!(
        reply,
        Some(HookReply {
            stdout: "hi".into()
        })
    );
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0], request());
    assert_eq!(seen[0].event.as_deref(), Some("preToolUse"));
    assert_eq!(seen[0].env, request().env);
}

#[test]
fn absent_socket_returns_none_fast() {
    let dir = short_dir();
    let path = sock(&dir);

    let start = Instant::now();
    let reply = send(&path, &request(), budget());
    let took = start.elapsed();
    eprintln!("took {took:?}");

    assert_eq!(reply, None);
    assert!(took <= Duration::from_millis(20), "took {took:?}");
}

#[test]
fn hung_server_returns_none_within_budget() {
    let dir = short_dir();
    let path = sock(&dir);
    let listener = UnixListener::bind(&path).unwrap();
    // 연결을 받아 들고만 있고 답하지 않는다.
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming() {
            held.push(stream);
        }
    });

    let start = Instant::now();
    let reply = send(&path, &request(), budget());
    let took = start.elapsed();
    eprintln!("took {took:?}");

    assert_eq!(reply, None);
    assert!(took <= Duration::from_millis(130), "took {took:?}");
}

#[test]
fn stale_socket_file_returns_none_fast() {
    let dir = short_dir();
    let path = sock(&dir);
    // std는 리스너를 닫을 때 소켓 파일을 지우지 않는다: 파일만 남는다.
    drop(UnixListener::bind(&path).unwrap());
    assert!(path.exists());

    let start = Instant::now();
    let reply = send(&path, &request(), budget());
    let took = start.elapsed();
    eprintln!("took {took:?}");

    assert_eq!(reply, None);
    assert!(took <= Duration::from_millis(20), "took {took:?}");
}

#[test]
fn bind_replaces_stale_file() {
    let dir = short_dir();
    let path = sock(&dir);
    drop(UnixListener::bind(&path).unwrap());
    assert!(path.exists());

    serve_in_background(&path, "fresh");

    assert_eq!(
        send(&path, &request(), budget()),
        Some(HookReply {
            stdout: "fresh".into()
        })
    );
}

#[test]
fn bind_refuses_live_server() {
    let dir = short_dir();
    let path = sock(&dir);
    serve_in_background(&path, "first");

    let err = Server::bind(&path).err().expect("second bind must fail");
    assert_eq!(err.kind(), ErrorKind::AddrInUse);

    // 살아 있는 서버는 그대로 답한다.
    assert_eq!(
        send(&path, &request(), budget()),
        Some(HookReply {
            stdout: "first".into()
        })
    );
}

#[test]
fn long_data_dir_falls_back_to_tmpdir() {
    let short = short_dir();
    assert_eq!(socket_path(short.path()), short.path().join("pet.sock"));

    let root = short_dir();
    let long = root.path().join("a".repeat(60)).join("b".repeat(60));
    std::fs::create_dir_all(&long).unwrap();
    assert!(long.join("pet.sock").as_os_str().len() > 100);

    let path = socket_path(&long);
    let uid = std::fs::metadata(&long).unwrap().uid();
    // 공유 /tmp의 예측 가능한 파일 이름이 아니라 0700 비공개 폴더 안의 소켓이다.
    let private = std::env::temp_dir().join(format!("busypets-{uid}"));
    assert_eq!(path, private.join("pet.sock"));
    // 순수 함수: 같은 입력이면 같은 값, 파일을 만들지 않는다.
    assert_eq!(socket_path(&long), path);

    prepare_socket_dir(&path).unwrap();
    let meta = std::fs::symlink_metadata(&private).unwrap();
    assert!(meta.is_dir());
    assert_eq!(meta.uid(), uid);
    assert_eq!(meta.permissions().mode() & 0o777, 0o700);
}

#[test]
fn stop_ends_serve_and_removes_socket() {
    let dir = short_dir();
    let path = sock(&dir);
    let server = Server::bind(&path).unwrap();
    let handle = server.handle();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        server.serve(|_| HookReply {
            stdout: "up".into(),
        });
        let _ = done_tx.send(());
    });
    assert_eq!(
        send(&path, &request(), budget()),
        Some(HookReply {
            stdout: "up".into()
        })
    );

    let start = Instant::now();
    handle.stop();
    done_rx
        .recv_timeout(Duration::from_millis(500))
        .expect("serve must return within 500ms of stop()");
    eprintln!("took {:?}", start.elapsed());
    assert!(
        std::fs::symlink_metadata(&path).is_err(),
        "socket file must be gone"
    );
    assert_eq!(send(&path, &request(), budget()), None);
    // 두 번 불러도 괜찮다.
    handle.stop();
}

#[test]
fn stop_keeps_socket_of_newer_server() {
    let dir = short_dir();
    let path = sock(&dir);
    let old = Server::bind(&path).unwrap();
    let old_handle = old.handle();
    // 이전 서버의 파일이 지워지고 새 서버가 같은 경로에 bind한 경우.
    drop(old);
    serve_in_background(&path, "new");

    old_handle.stop();

    assert_eq!(
        send(&path, &request(), budget()),
        Some(HookReply {
            stdout: "new".into()
        })
    );
}
