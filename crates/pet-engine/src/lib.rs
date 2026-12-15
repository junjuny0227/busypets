//! pet-engine: 세션 상태, 수정 범위, 충돌, 경고를 묶고 소켓 서버와 주기 작업을 띄운다.

pub mod config;
pub mod engine;
pub mod touches;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pet_agents::Connector;
use pet_ipc::{HookReply, Server, socket_path};

pub use config::{AppConfig, load_config, save_config};
pub use engine::{Engine, EngineConfig, ProcInfo, default_proc_info};

/// tick 간격.
pub const TICK_MS: u64 = 1_000;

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

    /// tick과 재계산 스레드를 멈추고 소켓 파일을 지운다. 이 뒤로 오는 요청은 빈 응답이다.
    /// (`pet_ipc::Server`에는 멈추는 방법이 없어 서버 스레드는 accept에서 기다린 채 남는다.)
    pub fn shutdown(mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.tick_stop.take();
        self.engine.stop_worker();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        let _ = std::fs::remove_file(&self.socket);
    }
}

/// 소켓 서버, 1,000ms tick, 재계산 작업을 각각 스레드로 띄운다.
pub fn start(cfg: EngineConfig, connectors: Vec<Box<dyn Connector>>) -> io::Result<EngineHandle> {
    std::fs::create_dir_all(&cfg.data_dir)?;
    let socket = socket_path(&cfg.data_dir);
    let server = Server::bind(&socket)?;
    let engine = Arc::new(Engine::new(cfg, connectors));
    let stopped = Arc::new(AtomicBool::new(false));

    {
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
            })?;
    }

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
        stopped,
        tick_stop: Some(tick_tx),
        threads: vec![tick, worker],
    })
}
