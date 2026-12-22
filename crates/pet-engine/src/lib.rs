//! pet-engine: 세션 상태, 수정 범위, 충돌, 경고를 묶고 소켓 서버와 주기 작업을 띄운다.

pub mod ack;
pub mod config;
pub mod engine;
pub mod opened;
pub mod touches;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pet_agents::Connector;
use pet_ipc::{HookReply, Server, ServerHandle, socket_path};

pub use ack::{ActiveApp, app_ack_target, runs_in};
pub use config::{AppConfig, ConfigError, SizeStep, load_config, save_config, try_load_config};
pub use engine::{Engine, EngineConfig, ProcInfo, default_proc_info};

/// tick 간격.
pub const TICK_MS: u64 = 1_000;
/// `shutdown`이 스레드가 끝나기를 기다리는 상한. 앱은 메인 스레드에서 부른다.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(2);

/// 지금 시각(UNIX epoch 밀리초).
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// `start`가 띄운 엔진과 스레드들.
pub struct EngineHandle {
    engine: Arc<Engine>,
    socket: PathBuf,
    server: ServerHandle,
    stopped: Arc<AtomicBool>,
    tick_stop: Option<Sender<()>>,
    threads: Vec<JoinHandle<()>>,
}

impl EngineHandle {
    pub fn engine(&self) -> Arc<Engine> {
        self.engine.clone()
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket
    }

    /// 소켓 서버, 이벤트·tick·재계산 스레드를 모두 멈추고 기다린다. 소켓 파일은 지운다.
    /// `SHUTDOWN_WAIT` 안에 끝나지 않는 스레드(답하지 않는 git을 기다림)는 두고 돌아온다.
    /// 큐에 남은 이벤트는 버린다. 열린 세션은 저장해 다음에 켤 때 되살린다.
    pub fn shutdown(mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.server.stop();
        self.tick_stop.take();
        self.engine.stop_worker();
        self.engine.stop_events();
        let deadline = Instant::now() + SHUTDOWN_WAIT;
        for t in self.threads.drain(..) {
            while !t.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            if t.is_finished() {
                let _ = t.join();
            }
        }
        self.engine.save_sessions();
    }
}

/// 엔진을 만들어 `start_with`로 띄운다.
pub fn start(cfg: EngineConfig, connectors: Vec<Box<dyn Connector>>) -> io::Result<EngineHandle> {
    start_with(Engine::new(cfg, connectors))
}

/// 소켓 서버, 이벤트 큐, 1,000ms tick, 재계산 작업을 각각 스레드로 띄운다.
/// 소켓은 `engine.data_dir()`에서 정한다.
pub fn start_with(engine: Engine) -> io::Result<EngineHandle> {
    std::fs::create_dir_all(engine.data_dir())?;
    let socket = socket_path(engine.data_dir());
    let server = Server::bind(&socket)?;
    let server_handle = server.handle();
    let engine = Arc::new(engine);
    // 서버가 요청을 받기 전에 이벤트 큐를 이벤트 스레드로 돌린다.
    engine.use_event_thread();
    engine.queue_restore(now_ms());
    let stopped = Arc::new(AtomicBool::new(false));

    let events = {
        let engine = engine.clone();
        std::thread::Builder::new()
            .name("pet-engine-events".into())
            .spawn(move || engine.run_events())?
    };

    let server_thread = {
        let engine = engine.clone();
        let stopped = stopped.clone();
        std::thread::Builder::new()
            .name("pet-engine-server".into())
            .spawn(move || {
                server.serve(move |req| {
                    if stopped.load(Ordering::SeqCst) {
                        return HookReply::empty();
                    }
                    engine.handle(req, now_ms())
                })
            })?
    };

    let (tick_tx, tick_rx) = channel::<()>();
    let tick = {
        let engine = engine.clone();
        std::thread::Builder::new()
            .name("pet-engine-tick".into())
            .spawn(move || {
                loop {
                    match tick_rx.recv_timeout(Duration::from_millis(TICK_MS)) {
                        Err(RecvTimeoutError::Timeout) => engine.tick(now_ms()),
                        _ => return,
                    }
                }
            })?
    };
    let worker = {
        let engine = engine.clone();
        std::thread::Builder::new()
            .name("pet-engine-recompute".into())
            .spawn(move || engine.run_worker(now_ms))?
    };

    Ok(EngineHandle {
        engine,
        socket,
        server: server_handle,
        stopped,
        tick_stop: Some(tick_tx),
        threads: vec![server_thread, events, tick, worker],
    })
}
