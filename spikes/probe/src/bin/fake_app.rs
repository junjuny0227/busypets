//! fake_app: hook_client 시간 측정용 가짜 앱.
//!
//! `fake_app --mode <normal|hang>`. `$PROBE_SOCK`(기본 `spikes/out/probe.sock`)에 소켓을 연다.
//! `normal`이면 한 줄을 받는 즉시 빈 줄을 답하고, `hang`이면 받기만 하고 답하지 않는다.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let mode = argv
        .iter()
        .position(|a| a == "--mode")
        .and_then(|i| argv.get(i + 1))
        .cloned()
        .unwrap_or_default();
    if mode != "normal" && mode != "hang" {
        eprintln!("usage: fake_app --mode <normal|hang>");
        std::process::exit(2);
    }
    let sock = std::env::var("PROBE_SOCK").unwrap_or_else(|_| "spikes/out/probe.sock".into());
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock).expect("bind");
    eprintln!("fake_app {mode} listening on {sock}");
    for stream in listener.incoming().flatten() {
        let hang = mode == "hang";
        std::thread::spawn(move || {
            let mut line = String::new();
            let mut reader = BufReader::new(stream);
            if reader.read_line(&mut line).is_err() {
                return;
            }
            if hang {
                // 답하지 않고 연결을 붙잡아 둔다. 클라이언트가 끊으면 읽기가 끝난다.
                let _ = reader.read_line(&mut line);
            } else {
                let _ = reader.get_mut().write_all(b"\n");
            }
        });
    }
}
