//! 외부 명령을 마감 안에서 실행한다. 네트워크 드라이브나 clean 필터 때문에 git이 답하지 않아도
//! 부른 스레드가 멈추지 않게 한다.

use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

/// 출력이 닫힌 뒤 종료를 확인하는 간격.
const EXIT_POLL: Duration = Duration::from_millis(1);

/// `cmd`를 stdin 없이 실행하고 출력을 모은다. `limit` 안에 끝나지 않으면 자식이 띄운 프로세스까지
/// 끝내고 `ErrorKind::TimedOut`을 준다.
pub fn run_with_deadline(mut cmd: Command, limit: Duration) -> io::Result<Output> {
    let deadline = Instant::now() + limit;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // 마감에 필터·hook 같은 손자 프로세스까지 한 번에 끝내려고 그룹을 따로 만든다.
        .process_group(0)
        .spawn()?;
    // 한쪽 파이프가 가득 차 멈추지 않게 둘을 각자의 스레드에서 읽는다.
    let stdout = read_all(child.stdout.take());
    let stderr = read_all(child.stderr.take());
    let left = || deadline.saturating_duration_since(Instant::now());
    let (Ok(stdout), Ok(stderr)) = (stdout.recv_timeout(left()), stderr.recv_timeout(left()))
    else {
        return Err(kill_group(child));
    };
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Output {
                status,
                stdout: stdout?,
                stderr: stderr?,
            });
        }
        if left().is_zero() {
            return Err(kill_group(child));
        }
        std::thread::sleep(EXIT_POLL);
    }
}

fn read_all(
    pipe: Option<impl Read + Send + 'static>,
) -> std::sync::mpsc::Receiver<io::Result<Vec<u8>>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let read = pipe.map_or(Ok(0), |mut p| p.read_to_end(&mut buf));
        let _ = tx.send(read.map(|_| buf));
    });
    rx
}

/// 프로세스 그룹을 끝낸다. 거두는 일은 다른 스레드가 한다(커널에서 멈춘 프로세스는 바로 죽지 않는다).
fn kill_group(mut child: Child) -> io::Error {
    let group = format!("-{}", child.id());
    std::thread::spawn(move || {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", "--", &group])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = child.kill();
        let _ = child.wait();
    });
    io::Error::new(
        io::ErrorKind::TimedOut,
        "the command did not finish in time",
    )
}
