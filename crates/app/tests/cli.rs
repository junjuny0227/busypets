//! `busypets hook`, `serve`, `status` 실행 파일 테스트(계획 2 Task 14).
//!
//! 모든 테스트는 짧은 임시 `BUSYPETS_DATA_DIR`(`/tmp/bp…`)과 임시 `HOME`을 쓴다.
//! 실제 데이터 폴더나 에이전트 설정은 건드리지 않는다.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use assert_cmd::cargo::cargo_bin_cmd;
use pet_ipc::{HookReply, Server, socket_path};
use serde_json::Value;
use tempfile::TempDir;

const EXE: &str = env!("CARGO_BIN_EXE_busypets");
/// fixture의 실험 폴더 경로. 임시 폴더로 바꿔 넣는다.
const LAB: &str = "/Users/dev/agent-pet/spikes/out/hook-lab";
const WAIT: Duration = Duration::from_secs(10);

/// 소켓 경로가 100바이트를 넘지 않게 `/tmp` 아래 짧은 폴더를 쓴다.
fn short_dir() -> TempDir {
    tempfile::Builder::new()
        .prefix("bp")
        .tempdir_in("/tmp")
        .unwrap()
}

/// hook 환경으로 넘어갈 수 있는 값을 지우고 테스트 폴더만 남긴 명령.
fn isolate(cmd: &mut Command, data: &Path, home: &Path) {
    for key in pet_ipc::FORWARDED_ENV {
        cmd.env_remove(key);
    }
    cmd.env("BUSYPETS_DATA_DIR", data).env("HOME", home);
}

fn hook_cmd(data: &Path, home: &Path, args: &[&str]) -> assert_cmd::Command {
    let mut std_cmd = Command::new(EXE);
    std_cmd.arg("hook").args(args);
    isolate(&mut std_cmd, data, home);
    let mut cmd = assert_cmd::Command::from_std(std_cmd);
    cmd.timeout(WAIT);
    cmd
}

/// 테스트 프로세스의 첫 자식 실행은 hook과 상관없이 수백 ms 걸린다(macOS 실측).
/// 시간을 재는 테스트는 hook 자체만 재도록 먼저 한 번 실행해 둔다.
fn warm_up() {
    let status = Command::new(EXE)
        .arg("--version")
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
}

/// fixture의 `.input`. 실험 폴더 경로를 `cwd`로 바꾸고, fixture마다 다른 세션 id를
/// 에이전트마다 하나(`session_id`, Copilot은 `sessionId`)로 맞춘다.
fn fixture_input(agent: &str, name: &str, cwd: &Path) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../pet-agents/tests/fixtures")
        .join(agent)
        .join(format!("{name}.json"));
    let doc: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let mut input = doc["input"].clone();
    for key in ["session_id", "sessionId"] {
        if input.get(key).is_some() {
            input[key] = Value::from(format!("test-{agent}-session"));
        }
    }
    let input = serde_json::to_string(&input).unwrap();
    input.replace(LAB, cwd.to_str().unwrap()).into_bytes()
}

/// 실행 중인 `serve`. 버릴 때 TERM으로 끝낸다.
struct Serve {
    child: Child,
    lines: Receiver<String>,
}

impl Serve {
    fn start(data: &Path, home: &Path) -> Serve {
        let mut cmd = Command::new(EXE);
        cmd.arg("serve")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        isolate(&mut cmd, data, home);
        let mut child = cmd.spawn().unwrap();
        let out = child.stdout.take().unwrap();
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { return };
                if tx.send(line).is_err() {
                    return;
                }
            }
        });
        let socket = socket_path(data);
        let deadline = Instant::now() + WAIT;
        while !socket.exists() {
            assert!(Instant::now() < deadline, "serve did not create the socket");
            std::thread::sleep(Duration::from_millis(20));
        }
        Serve { child, lines }
    }

    /// `pred`를 만족하는 snapshot 줄이 올 때까지 기다린다.
    fn wait_for(&self, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self
                .lines
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("serve never printed {what}"));
            let snap: Value = serde_json::from_str(&line).expect("serve prints JSON lines");
            if pred(&snap) {
                return snap;
            }
        }
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status();
        let _ = self.child.wait();
    }
}

fn sessions_of<'a>(snap: &'a Value, agent: &str) -> Vec<&'a Value> {
    snap["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["info"]["key"]["agent"] == agent)
        .collect()
}

#[test]
fn hook_without_app_is_silent_success() {
    let (data, home) = (short_dir(), short_dir());
    warm_up();
    let started = Instant::now();
    hook_cmd(data.path(), home.path(), &["--agent", "claude"])
        .write_stdin(fixture_input("claude", "SessionStart", home.path()))
        .assert()
        .code(0)
        .stdout("")
        .stderr("");
    let took = started.elapsed();
    assert!(took <= Duration::from_millis(300), "took {took:?}");
}

#[test]
fn hook_with_garbage_stdin_is_silent_success() {
    let (data, home) = (short_dir(), short_dir());
    // 앱이 떠 있어도 쓰레기 입력에는 아무것도 내지 않는다.
    let server = Server::bind(&socket_path(data.path())).unwrap();
    std::thread::spawn(move || {
        server.serve(|_| HookReply {
            stdout: "should not be printed".into(),
        })
    });
    for input in [
        b"not json at all".to_vec(),
        b"{\"truncated\":".to_vec(),
        vec![0xff, 0xfe, 0x00],
        vec![],
    ] {
        hook_cmd(data.path(), home.path(), &["--agent", "claude"])
            .write_stdin(input)
            .assert()
            .code(0)
            .stdout("")
            .stderr("");
    }
    // 인자가 틀려도 마찬가지다.
    for args in [&[][..], &["--agent"][..], &["--bogus", "x"][..]] {
        hook_cmd(data.path(), home.path(), args)
            .write_stdin("{}")
            .assert()
            .code(0)
            .stdout("")
            .stderr("");
    }
}

#[test]
fn hook_with_hung_app_is_silent_within_budget() {
    let (data, home) = (short_dir(), short_dir());
    let listener = UnixListener::bind(socket_path(data.path())).unwrap();
    // 받기만 하고 답하지 않는다.
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { return };
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            held.push(s);
        }
    });
    warm_up();
    let started = Instant::now();
    hook_cmd(data.path(), home.path(), &["--agent", "claude"])
        .write_stdin(fixture_input("claude", "PreToolUse", home.path()))
        .assert()
        .code(0)
        .stdout("")
        .stderr("");
    let took = started.elapsed();
    assert!(took <= Duration::from_millis(150), "took {took:?}");
}

#[test]
fn hook_with_open_stdin_is_silent_within_budget() {
    let (data, home) = (short_dir(), short_dir());
    // 앱이 떠 있어도 읽다 만 입력은 보내지 않는다.
    let server = Server::bind(&socket_path(data.path())).unwrap();
    std::thread::spawn(move || {
        server.serve(|_| HookReply {
            stdout: "should not be printed".into(),
        })
    });
    warm_up();
    let mut cmd = Command::new(EXE);
    cmd.args(["hook", "--agent", "claude"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    isolate(&mut cmd, data.path(), home.path());
    let started = Instant::now();
    let mut child = cmd.spawn().unwrap();
    // 쓰다 만 JSON을 보내고 stdin을 닫지 않는다.
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"{\"session_id\":").unwrap();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > WAIT {
            let _ = child.kill();
            panic!("hook kept waiting for stdin");
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    let took = started.elapsed();
    drop(stdin);
    let (mut out, mut err) = (String::new(), String::new());
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(out, "");
    assert_eq!(err, "");
    assert!(took < Duration::from_millis(200), "took {took:?}");
}

#[test]
fn hook_with_closed_stdout_exits_zero() {
    let (data, home) = (short_dir(), short_dir());
    let server = Server::bind(&socket_path(data.path())).unwrap();
    // 경고를 돌려주는 서버. 첫 연결이 오기 전에 stdout을 닫도록 조금 늦게 답한다.
    std::thread::spawn(move || {
        server.serve(|_| {
            std::thread::sleep(Duration::from_millis(20));
            HookReply {
                stdout: "{\"additionalContext\":\"warning\"}".repeat(64),
            }
        })
    });

    // ① 읽는 쪽을 닫은 파이프(EPIPE)
    let mut cmd = Command::new(EXE);
    cmd.args(["hook", "--agent", "copilot", "--event", "preToolUse"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    isolate(&mut cmd, data.path(), home.path());
    let mut child = cmd.spawn().unwrap();
    drop(child.stdout.take());
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(&fixture_input("copilot", "preToolUse", home.path()))
        .unwrap();
    drop(stdin);
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(0), "stderr: {err}");
    assert_eq!(err, "");

    // ② 아예 닫힌 stdout(fd 1 없음)
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg(format!(
            "\"{EXE}\" hook --agent copilot --event preToolUse >&-; echo \"code=$?\" >&2"
        ))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    isolate(&mut cmd, data.path(), home.path());
    let mut child = cmd.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(&fixture_input("copilot", "preToolUse", home.path()))
        .unwrap();
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stderr), "code=0\n");
}

#[test]
fn serve_then_hook_round_trip() {
    let (data, home) = (short_dir(), short_dir());
    let serve = Serve::start(data.path(), home.path());
    for name in ["SessionStart", "PreToolUse"] {
        hook_cmd(data.path(), home.path(), &["--agent", "claude"])
            .env("CLAUDE_CODE_ENTRYPOINT", "cli")
            .write_stdin(fixture_input("claude", name, home.path()))
            .assert()
            .code(0)
            .stdout("");
    }
    let snap = serve.wait_for("one visible claude session", |snap| {
        let claude = sessions_of(snap, "claude");
        claude.len() == 1 && claude[0]["info"]["visible"] == true
    });
    assert_eq!(snap["sessions"].as_array().unwrap().len(), 1);
}

#[test]
fn serve_survives_closed_stdout() {
    let (data, home) = (short_dir(), short_dir());
    let mut cmd = Command::new(EXE);
    cmd.arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    isolate(&mut cmd, data.path(), home.path());
    let child = cmd.spawn().unwrap();
    let (tx, lines) = channel();
    let mut serve = Serve { child, lines };
    drop(tx);
    // 읽는 쪽을 닫아 첫 snapshot 쓰기부터 EPIPE가 나게 한다.
    drop(serve.child.stdout.take());
    let socket = socket_path(data.path());
    let deadline = Instant::now() + WAIT;
    while !socket.exists() {
        assert!(Instant::now() < deadline, "serve did not create the socket");
        std::thread::sleep(Duration::from_millis(20));
    }
    hook_cmd(data.path(), home.path(), &["--agent", "claude"])
        .env("CLAUDE_CODE_ENTRYPOINT", "cli")
        .write_stdin(fixture_input("claude", "SessionStart", home.path()))
        .assert()
        .code(0)
        .stdout("");
    // stdout이 없어도 엔진은 계속 돌고 snapshot.json은 계속 갱신된다.
    let file = data.path().join("snapshot.json");
    loop {
        assert!(
            serve.child.try_wait().unwrap().is_none(),
            "serve exited after a stdout error"
        );
        let snap: Option<Value> = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        if snap.is_some_and(|s| sessions_of(&s, "claude").len() == 1) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "snapshot.json never showed the session"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(serve.child.try_wait().unwrap().is_none());
    assert!(socket.exists());
}

#[test]
fn status_reports_merge_check() {
    let (data, home) = (short_dir(), short_dir());
    let status = |path: Option<&Path>| {
        let mut cmd = cargo_bin_cmd!("busypets");
        cmd.arg("status")
            .env("BUSYPETS_DATA_DIR", data.path())
            .env("HOME", home.path())
            .timeout(WAIT);
        if let Some(path) = path {
            cmd.env("PATH", path);
        }
        let out = cmd.assert().success().get_output().stdout.clone();
        String::from_utf8(out).unwrap()
    };
    let expected = if pet_git::merge_supported() {
        "merge check (level 3): available"
    } else {
        "merge check (level 3): unavailable"
    };
    let text = status(None);
    assert!(text.contains(expected), "{text}");
    // git을 찾을 수 없으면 쓸 수 없다고 알린다.
    let empty = short_dir();
    let text = status(Some(empty.path()));
    assert!(
        text.contains("merge check (level 3): unavailable"),
        "{text}"
    );
}

#[test]
fn hook_passes_event_argument() {
    let (data, home) = (short_dir(), short_dir());
    let serve = Serve::start(data.path(), home.path());
    let names = ["userPromptSubmitted", "sessionStart"];

    // --event 없이: Copilot payload에는 이벤트 이름이 없어 세션이 생기지 않는다.
    for name in names {
        hook_cmd(data.path(), home.path(), &["--agent", "copilot"])
            .write_stdin(fixture_input("copilot", name, home.path()))
            .assert()
            .code(0)
            .stdout("");
    }
    // 표식: 그 뒤에 보낸 claude 세션이 보이는 snapshot에 Copilot 세션이 없어야 한다.
    hook_cmd(data.path(), home.path(), &["--agent", "claude"])
        .env("CLAUDE_CODE_ENTRYPOINT", "cli")
        .write_stdin(fixture_input("claude", "SessionStart", home.path()))
        .assert()
        .code(0);
    let snap = serve.wait_for("the claude marker session", |snap| {
        !sessions_of(snap, "claude").is_empty()
    });
    assert!(sessions_of(&snap, "copilot").is_empty(), "{snap}");

    // --event를 붙이면 Copilot 세션 하나가 생긴다(visible과 상관없이).
    for name in names {
        hook_cmd(
            data.path(),
            home.path(),
            &["--agent", "copilot", "--event", name],
        )
        .write_stdin(fixture_input("copilot", name, home.path()))
        .assert()
        .code(0)
        .stdout("");
    }
    serve.wait_for("one copilot session", |snap| {
        sessions_of(snap, "copilot").len() == 1
    });
}

#[test]
fn status_reports_not_running() {
    let (data, home) = (short_dir(), short_dir());
    let out = cargo_bin_cmd!("busypets")
        .arg("status")
        .env("BUSYPETS_DATA_DIR", data.path())
        .env("HOME", home.path())
        .timeout(WAIT)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("app: not running"), "{text}");
    assert!(text.contains(data.path().to_str().unwrap()), "{text}");
    for name in ["claude", "codex", "antigravity", "copilot"] {
        assert!(text.contains(&format!("({name})")), "{text}");
    }
    assert!(text.contains("sessions: unknown"), "{text}");
}
