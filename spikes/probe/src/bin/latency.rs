//! latency: 명령을 N번 띄워 벽시계 시간과 종료 코드, stdout 바이트 수를 잰다.
//!
//! `latency [--runs 50] [--stdin spikes/out/pretooluse-input.json] -- <명령…>`
//! 매 실행마다 stdin 파일을 그대로 흘려 넣고, spawn부터 종료까지 걸린 시간을 잰다.

use std::collections::BTreeMap;
use std::fs::File;
use std::process::{Command, Stdio};
use std::time::Instant;

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let split = argv.iter().position(|a| a == "--").unwrap_or(argv.len());
    let (opts, cmd) = argv.split_at(split);
    let cmd = cmd.get(1..).unwrap_or(&[]);
    if cmd.is_empty() {
        eprintln!("usage: latency [--runs N] [--stdin FILE] -- <command...>");
        std::process::exit(2);
    }
    let opt = |name: &str| {
        opts.iter()
            .position(|a| a == name)
            .and_then(|i| opts.get(i + 1))
            .cloned()
    };
    let runs: usize = opt("--runs").and_then(|v| v.parse().ok()).unwrap_or(50);
    let stdin_path = opt("--stdin").unwrap_or_else(|| "spikes/out/pretooluse-input.json".into());

    let mut times = Vec::with_capacity(runs);
    let mut codes: BTreeMap<String, usize> = BTreeMap::new();
    let mut stdout_bytes = 0usize;
    for _ in 0..runs {
        let stdin = File::open(&stdin_path).expect("open stdin file");
        let t = Instant::now();
        let out = Command::new(&cmd[0])
            .args(&cmd[1..])
            .stdin(Stdio::from(stdin))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .and_then(|c| c.wait_with_output())
            .expect("run command");
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        let code = out.status.code().map_or("signal".to_string(), |c| c.to_string());
        *codes.entry(code).or_default() += 1;
        stdout_bytes += out.stdout.len();
    }
    times.sort_by(|a, b| a.total_cmp(b));
    let pct = |p: f64| times[((times.len() as f64 * p).ceil() as usize).clamp(1, times.len()) - 1];
    println!(
        "runs={} p50={:.1}ms p95={:.1}ms max={:.1}ms exit_codes={:?} stdout_bytes={}",
        runs,
        pct(0.50),
        pct(0.95),
        times[times.len() - 1],
        codes,
        stdout_bytes
    );
}
