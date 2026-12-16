//! busypets 실행 파일: 인자가 없으면 메뉴바 앱(`busypets::app`), 그 밖은 `hook`, `serve`, `status`.
//!
//! `hook` 경로는 앱 라이브러리의 화면 코드를 부르지 않는다(`hook.rs`).

mod cli;
mod hook;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use pet_core::view::Snapshot;
use pet_engine::{EngineConfig, load_config};
use pet_ipc::{HookRequest, send, socket_path};

// `hook.rs`는 `crate::paths`로 쓴다.
use busypets::brand::{APP_NAME, BUNDLE_ID, REPO};
use busypets::paths;
use cli::Command;

/// `serve`가 바뀔 때마다 쓰는 마지막 snapshot. `status`가 세션 목록을 읽는다.
const SNAPSHOT_FILE: &str = "snapshot.json";
/// `status`의 소켓 확인 마감.
const STATUS_PROBE_MS: u64 = 500;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    // hook은 인자 오류까지 포함해 무엇이든 조용히 종료 코드 0이다.
    if args.first().is_some_and(|a| a == "hook") {
        hook::run(&args);
    }
    match cli::parse(&args) {
        Ok(Command::Hook { .. }) => hook::run(&args),
        #[cfg(target_os = "macos")]
        Ok(Command::App) => busypets::app::run(),
        #[cfg(not(target_os = "macos"))]
        Ok(Command::App) => serve(),
        Ok(Command::Serve) => serve(),
        Ok(Command::Status) => status(),
        Ok(Command::Help) => {
            println!("{}", cli::USAGE);
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!(
                "{APP_NAME} {} ({BUNDLE_ID}, https://github.com/{REPO})",
                env!("CARGO_PKG_VERSION")
            );
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("{APP_NAME}: {msg}\n{}", cli::USAGE);
            ExitCode::from(2)
        }
    }
}

/// UI 없이 엔진을 띄우고 snapshot이 바뀔 때마다 JSON 한 줄을 stdout에 쓴다.
fn serve() -> ExitCode {
    let data = paths::data_dir();
    let cfg = EngineConfig::new(
        data.clone(),
        APP_NAME.to_string(),
        load_config(&paths::config_path()),
    );
    let handle = match pet_engine::start(cfg, pet_agents::all_connectors()) {
        Ok(handle) => handle,
        Err(err) => {
            eprintln!(
                "{APP_NAME} serve: cannot listen on {}: {err}",
                socket_path(&data).display()
            );
            return ExitCode::FAILURE;
        }
    };
    eprintln!(
        "{APP_NAME} serve: listening on {}",
        handle.socket_path().display()
    );
    let engine = handle.engine();
    eprintln!(
        "{APP_NAME} serve: {}",
        merge_check_line(engine.merge_available())
    );
    let snapshots = engine.subscribe();
    drop(engine);
    let mut last: Option<Snapshot> = None;
    // stdout 쓰기가 한 번 실패하면(읽는 쪽이 닫힘 등) 더는 쓰지 않고 계속 돈다.
    let mut printing = true;
    for snap in snapshots {
        if last.as_ref() == Some(&snap) {
            continue;
        }
        let Ok(mut line) = serde_json::to_string(&snap) else {
            continue;
        };
        line.push('\n');
        write_snapshot_file(&data, &line);
        last = Some(snap);
        if printing {
            let mut out = std::io::stdout().lock();
            printing = out
                .write_all(line.as_bytes())
                .and_then(|_| out.flush())
                .is_ok();
        }
    }
    // 구독이 끊기면(엔진이 멈춤) 스레드와 소켓을 정리하고 끝낸다.
    handle.shutdown();
    ExitCode::SUCCESS
}

/// 3단계(머지) 확인을 쓸 수 있는지. git이 없거나 오래되면 2단계까지만 낸다.
fn merge_check_line(available: bool) -> String {
    if available {
        "merge check (level 3): available".to_string()
    } else {
        // 하한은 pet-git `MIN_GIT`과 같다(`merge-tree --write-tree --merge-base`).
        "merge check (level 3): unavailable (needs git 2.40 or newer on PATH)".to_string()
    }
}

fn write_snapshot_file(data: &Path, line: &str) {
    let tmp = data.join(format!("{SNAPSHOT_FILE}.tmp"));
    if std::fs::write(&tmp, line).is_ok() {
        let _ = std::fs::rename(&tmp, data.join(SNAPSHOT_FILE));
    }
}

/// 소켓 응답 여부, 에이전트별 감지·설치 여부, 세션 수.
fn status() -> ExitCode {
    let data = paths::data_dir();
    let socket = socket_path(&data);
    let running = app_answers(&socket);
    let home = home_dir();
    let exe = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .unwrap_or_else(|_| PathBuf::from(APP_NAME));

    let mut out = String::new();
    out += &format!("{APP_NAME} {}\n", env!("CARGO_PKG_VERSION"));
    out += &format!("data dir: {}\n", data.display());
    out += &format!("socket: {}\n", socket.display());
    out += &format!("app: {}\n", if running { "running" } else { "not running" });
    out += &format!("{}\n", merge_check_line(pet_git::merge_supported()));
    out += &format!("agents (hooks for {}):\n", exe.display());
    for connector in pet_agents::all_connectors() {
        out += &format!(
            "  {} ({}): detected {}, hooks installed {}\n",
            connector.display_name(),
            connector.id().as_str(),
            yes_no(home.as_deref().is_some_and(|h| connector.detect(h))),
            yes_no(
                home.as_deref()
                    .is_some_and(|h| connector.is_installed(h, &exe))
            ),
        );
    }
    match running.then(|| read_snapshot_file(&data)).flatten() {
        Some(snap) => {
            let visible = snap.sessions.iter().filter(|s| s.info.visible).count();
            out += &format!("sessions: {} ({visible} visible)\n", snap.sessions.len());
            for s in &snap.sessions {
                out += &format!(
                    "  - {} {} [{:?}]{} {}\n",
                    s.info.key.agent.as_str(),
                    s.info.key.id,
                    s.info.state,
                    if s.info.visible { "" } else { " (hidden)" },
                    s.tag,
                );
            }
        }
        None if running => out += "sessions: unknown (no snapshot from the app yet)\n",
        None => out += "sessions: unknown (app not running)\n",
    }
    let _ = std::io::stdout().lock().write_all(out.as_bytes());
    ExitCode::SUCCESS
}

/// 어떤 연결부도 받지 않는 agent로 요청을 보내 응답이 오는지 본다(엔진은 빈 응답을 준다).
fn app_answers(socket: &Path) -> bool {
    let probe = HookRequest {
        agent: format!("{APP_NAME}-status"),
        event: None,
        ppid: None,
        env: Default::default(),
        payload: serde_json::Value::Null,
    };
    send(socket, &probe, Duration::from_millis(STATUS_PROBE_MS)).is_some()
}

fn read_snapshot_file(data: &Path) -> Option<Snapshot> {
    serde_json::from_slice(&std::fs::read(data.join(SNAPSHOT_FILE)).ok()?).ok()
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .or_else(|| directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()))
}

fn yes_no(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}
