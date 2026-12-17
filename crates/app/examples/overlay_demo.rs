//! 오버레이 화면 확인용 예제(계획 4 Task 7 Step 5). 엔진을 띄우고 `OverlayView`로 hook 세션의 펫을 그린다.
//! 메뉴는 없다. 펫(몸이나 말풍선)을 누르면 stdout에 `clicked <agent>:<id>`를 찍는다. 펫을 누른 채 끌면
//! `drag <agent>:<id>`, 놓으면 `drop <agent>:<id> at (x, y)`를 찍는다(끌기는 창 가져오기를 하지 않는다). Ctrl+C로 끝낸다.
//!
//! ```sh
//! BUSYPETS_DATA_DIR=$PWD/target/demo cargo run -p busypets --example overlay_demo
//! # 펫마다(N은 다른 id):
//! jq -c --arg s demo-N '.input | .session_id=$s | .cwd=env.PWD' docs/spikes/samples/hooks/claude/SessionStart.json \
//!   | CLAUDE_CODE_ENTRYPOINT=cli BUSYPETS_DATA_DIR=$PWD/target/demo target/debug/busypets hook --agent claude
//! ```
//!
//! `--scene`이면 엔진 대신 상태 표본(여러 상태, mini, 기다림, 1단계 충돌 한 쌍)을 바로 그린다(hook 없이 화면 확인).
//!
//! 크기 확인(2026-12-16 사용자 결정): `--pet-size small|medium|large`, `--text-size small|medium|large`(기본 medium),
//! `--no-tags`(이름표 끄기), `--bubble <id>`(그 claude 세션의 말풍선을 커서와 관계없이 2초마다 다시 띄운다).
//! `--pet <id>`: 펫 종류(내장 slime, cat, dog 또는 `$BUSYPETS_DATA_DIR/pets/<id>/`의 사용자 펫. 기본 slime).
//! `--drag <id>`(2026-12-17 화면 어디로든 끌기 확인): 마우스 없이 그 claude 세션 펫을 3초 뒤에 잡아 1.5초 동안
//! 오른쪽 위(띠 위 300pt)로 끌고, 3초 들고 있다가 놓는다. `OverlayView::apply_drag`로 마우스 끌기와 같은 무대·창
//! 경로를 쓰고(클릭 판정만 거치지 않는다, 창은 클릭을 받지 않는다), 단계마다 `drag-sim …`(창 번호, 창 frame)을
//! 찍는다. 화면은 `screencapture -x -o -l<창 번호>`로 이 창만 찍는다.

#[cfg(target_os = "macos")]
mod app {
    use std::io::Write;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use busypets::l10n::Lang;
    use busypets::platform::OverlayEvent;
    use busypets::platform::macos::app_switch::{AppSwitchWatch, ack_on_app_switch};
    use busypets::platform::macos::focus::procs::gui_app;
    use busypets::platform::macos::overlay::WakeTimer;
    use busypets::platform::macos::sessions::with_session_watch;
    use busypets::ui::overlay_view::{OverlayView, PressChange};
    use objc2::MainThreadMarker;
    use pet_core::event::{AgentId, SessionKey};
    use pet_core::session::{PetState, SessionInfo};
    use pet_core::view::{SessionView, Snapshot};
    use pet_core::warning::ConflictView;
    use pet_engine::{Engine, EngineConfig, EngineHandle, SizeStep, load_config, now_ms};
    use winit::application::ApplicationHandler;
    use winit::event::{StartCause, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
    use winit::window::WindowId;

    enum UserEvent {
        Overlay(OverlayEvent),
        Snapshot(Snapshot),
    }

    impl From<OverlayEvent> for UserEvent {
        fn from(e: OverlayEvent) -> Self {
            Self::Overlay(e)
        }
    }

    /// `--drag`의 마우스 없는 끌기 단계.
    struct DragSim {
        key: SessionKey,
        /// 잡는 시각.
        start: u64,
        /// 잡은 점과 끌어 갈 점(띠 기준 pt). 잡을 때 정한다.
        path: Option<((f64, f64), (f64, f64))>,
        phase: u8,
    }

    /// 끌기 단계 시각(잡은 뒤 ms): 끌기 끝, 놓기, 내려앉은 뒤 확인.
    const DRAG_MOVE_MS: u64 = 1_500;
    const DRAG_DROP_MS: u64 = 4_500;
    const DRAG_DONE_MS: u64 = 6_500;

    struct App {
        proxy: EventLoopProxy<UserEvent>,
        view: Option<OverlayView>,
        scene: bool,
        engine: Option<EngineHandle>,
        /// 앞 앱 바뀜 → 완료 확인(앱과 같다).
        app_switch: Option<AppSwitchWatch>,
        timer: Option<WakeTimer>,
        opts: Opts,
        /// `--bubble`의 말풍선을 다시 띄울 시각.
        next_pin: Option<u64>,
        drag: Option<DragSim>,
    }

    /// 크기 확인 옵션.
    #[derive(Default)]
    struct Opts {
        pet_size: SizeStep,
        text_size: SizeStep,
        no_tags: bool,
        bubble: Option<String>,
        /// `--drag <id>`: 마우스 없이 끌어 볼 claude 세션.
        drag: Option<String>,
        /// `--pet <id>`: 펫 종류(기본 slime). 앱과 같이 `busypets::app::overlay_pet`으로 팩 폴더를 고른다.
        pet: String,
    }

    impl Opts {
        fn parse() -> Opts {
            let args: Vec<String> = std::env::args().collect();
            let value = |flag: &str| {
                args.iter()
                    .position(|a| a == flag)
                    .and_then(|i| args.get(i + 1))
                    .cloned()
            };
            let size = |flag: &str| {
                value(flag).map_or(SizeStep::Medium, |v| {
                    SizeStep::parse(&v).unwrap_or_else(|| panic!("{flag}: small|medium|large"))
                })
            };
            Opts {
                pet_size: size("--pet-size"),
                text_size: size("--text-size"),
                no_tags: args.iter().any(|a| a == "--no-tags"),
                bubble: value("--bubble"),
                drag: value("--drag"),
                pet: value("--pet").unwrap_or_else(|| "slime".to_string()),
            }
        }
    }

    /// 말풍선을 다시 띄우는 간격(펫 클릭 `NothingKnown` 고정 시간 3초보다 짧게).
    const PIN_EVERY_MS: u64 = 2_000;

    impl App {
        fn init(&mut self, el: &ActiveEventLoop) {
            let mtm = MainThreadMarker::new().expect("메인 스레드");
            let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
            let pet = busypets::app::overlay_pet(
                &assets,
                &busypets::paths::user_pets_dir(),
                &self.opts.pet,
            );
            let view =
                match OverlayView::new(mtm, self.proxy.clone(), &assets, &pet, Lang::system()) {
                    Ok(mut v) => {
                        let o = &self.opts;
                        v.set_sizes(o.pet_size.scale(), o.text_size.scale(), now_ms());
                        v.set_name_tags(!o.no_tags);
                        v
                    }
                    Err(e) => {
                        eprintln!("overlay_demo: {e}");
                        el.exit();
                        return;
                    }
                };
            let band = view.band();
            println!(
                "ready band origin={:?} size={:?} scale={}",
                band.origin_pt, band.size_pt, band.scale_factor
            );
            if self.opts.bubble.is_some() {
                // enter(약 1.6초)가 끝난 뒤 띄운다.
                self.next_pin = Some(now_ms() + 2_500);
            }
            println!("overlay window {}", view.window().panel().windowNumber());
            if let Some(id) = &self.opts.drag {
                self.drag = Some(DragSim {
                    key: key(id),
                    start: now_ms() + 3_000,
                    path: None,
                    phase: 0,
                });
            }
            self.view = Some(view);
            if self.scene {
                let _ = self.proxy.send_event(UserEvent::Snapshot(scene()));
            } else {
                self.start_engine(el);
            }
            let _ = std::io::stdout().flush();
        }

        fn start_engine(&mut self, el: &ActiveEventLoop) {
            let data = std::env::var_os("BUSYPETS_DATA_DIR")
                .filter(|d| !d.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("target/demo"));
            let cfg = EngineConfig::new(
                data.clone(),
                "busypets".to_string(),
                load_config(&data.join("config.toml")),
            );
            // 세션의 GUI 앱(Task 7a)을 알아야 펫 클릭이 그 터미널을 앞으로 가져온다.
            let engine = with_session_watch(
                Engine::new(cfg, pet_agents::all_connectors()).with_gui_app(gui_app),
                busypets::paths::home_dir().as_deref(),
            );
            let handle = match pet_engine::start_with(engine) {
                Ok(h) => h,
                Err(e) => {
                    eprintln!("overlay_demo: engine on {}: {e}", data.display());
                    el.exit();
                    return;
                }
            };
            println!("listening on {}", handle.socket_path().display());
            if let Some(mtm) = MainThreadMarker::new() {
                self.app_switch = Some(ack_on_app_switch(mtm, handle.engine()));
            }
            // snapshot은 채널로 받아 이벤트 루프에 넘긴다(메인 스레드가 엔진 잠금을 잡지 않는다).
            let snapshots = handle.engine().subscribe();
            let proxy = self.proxy.clone();
            std::thread::spawn(move || {
                let mut last: Vec<String> = Vec::new();
                for snap in snapshots {
                    // 펫이 생기고 나가는 것을 stdout으로도 본다(세션 열림 감시 확인).
                    let keys: Vec<String> = snap
                        .sessions
                        .iter()
                        .map(|s| format!("{}:{}", s.info.key.agent.as_str(), s.info.key.id))
                        .collect();
                    if keys != last {
                        println!("sessions {keys:?}");
                        let _ = std::io::stdout().flush();
                        last = keys;
                    }
                    if proxy.send_event(UserEvent::Snapshot(snap)).is_err() {
                        return;
                    }
                }
            });
            self.engine = Some(handle);
        }

        fn schedule(&mut self, el: &ActiveEventLoop) {
            let Some(view) = &mut self.view else {
                return;
            };
            let now = now_ms();
            if let (Some(t), Some(id)) = (self.next_pin, &self.opts.bubble)
                && now >= t
            {
                view.pin_bubble(&key(id), now);
                self.next_pin = Some(now + PIN_EVERY_MS);
            }
            let drag_wake = self.drag.as_mut().and_then(|d| step_drag(view, d, now));
            let _ = std::io::stdout().flush();
            let at = view.tick(now).and_then(|w| w.at());
            let at = [at, self.next_pin, drag_wake].into_iter().flatten().min();
            // winit의 `WaitUntil` 타이머 대신 `WakeTimer`로 깨운다(앱과 같다).
            el.set_control_flow(ControlFlow::Wait);
            match &mut self.timer {
                Some(timer) => timer.set(at, now),
                None => {
                    if let Some(t) = at {
                        el.set_control_flow(ControlFlow::WaitUntil(
                            Instant::now() + Duration::from_millis(t.saturating_sub(now)),
                        ));
                    }
                }
            }
        }
    }

    impl ApplicationHandler<UserEvent> for App {
        fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
            if cause == StartCause::Init {
                self.init(el);
            }
        }

        fn resumed(&mut self, _el: &ActiveEventLoop) {}

        fn user_event(&mut self, _el: &ActiveEventLoop, event: UserEvent) {
            let Some(view) = &mut self.view else {
                return;
            };
            match event {
                UserEvent::Snapshot(snap) => view.update(&snap, now_ms()),
                UserEvent::Overlay(event) => {
                    let change = view.on_mouse(event, now_ms());
                    let name = |k: &SessionKey| format!("{}:{}", k.agent.as_str(), k.id);
                    match &change {
                        PressChange::Click(Some(k)) => println!("clicked {}", name(k)),
                        PressChange::Click(None) => {
                            if let OverlayEvent::Release { x_pt, y_pt } = event {
                                println!("click on nothing ({x_pt:.1}, {y_pt:.1})");
                            }
                        }
                        PressChange::DragStart { key, .. } => println!("drag {}", name(key)),
                        PressChange::Drop { key, at } => {
                            println!("drop {} at ({:.1}, {:.1})", name(key), at.0, at.1)
                        }
                        PressChange::DragMove { .. } | PressChange::None => {}
                    }
                    // 완료 확인 ①(앱과 같다). 끌기는 확인하지 않는다.
                    if let (Some(k), Some(h)) = (view.click_ack(change.clicked()), &self.engine) {
                        println!("ack {}:{}", k.agent.as_str(), k.id);
                        h.engine().acknowledge(&k);
                    }
                    let _ = std::io::stdout().flush();
                }
            }
        }

        fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, _event: WindowEvent) {}

        fn about_to_wait(&mut self, el: &ActiveEventLoop) {
            self.schedule(el);
        }
    }

    /// `--drag` 한 단계를 하고 다음에 깨울 시각을 돌려준다(끝나면 None).
    fn step_drag(view: &mut OverlayView, d: &mut DragSim, now: u64) -> Option<u64> {
        if now < d.start {
            return Some(d.start);
        }
        let el = now - d.start;
        let frame = |view: &OverlayView| {
            let f = view.window().panel().frame();
            format!(
                "origin=({:.0}, {:.0}) size=({:.0}, {:.0})",
                f.origin.x, f.origin.y, f.size.width, f.size.height
            )
        };
        let lerp = |(a, b): ((f64, f64), (f64, f64)), t: f64| {
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        };
        match d.phase {
            0 => {
                let Some((x, y)) = view.pet_at(&d.key) else {
                    println!("drag-sim: no pet {}", d.key.id);
                    d.phase = 9;
                    return None;
                };
                // 몸 가운데쯤(발에서 16pt 위)을 잡는다.
                let from = (x, y - 16.0);
                d.path = Some((from, (x + 150.0, -300.0)));
                view.apply_drag(
                    &PressChange::DragStart {
                        key: d.key.clone(),
                        from,
                        to: (from.0, from.1 - 4.0),
                    },
                    now,
                );
                println!("drag-sim grab at ({x:.1}, {y:.1}) window {}", frame(view));
                d.phase = 1;
                Some(now + 33)
            }
            1 => {
                let path = d.path?;
                let t = (el as f64 / DRAG_MOVE_MS as f64).min(1.0);
                view.apply_drag(
                    &PressChange::DragMove {
                        key: d.key.clone(),
                        to: lerp(path, t),
                    },
                    now,
                );
                if t >= 1.0 {
                    println!(
                        "drag-sim lifted pet={:?} window {}",
                        view.pet_at(&d.key),
                        frame(view)
                    );
                    d.phase = 2;
                    return Some(d.start + DRAG_DROP_MS);
                }
                Some(now + 33)
            }
            2 if el >= DRAG_DROP_MS => {
                let path = d.path?;
                view.apply_drag(
                    &PressChange::Drop {
                        key: d.key.clone(),
                        at: path.1,
                    },
                    now,
                );
                println!("drag-sim drop");
                d.phase = 3;
                Some(d.start + DRAG_DONE_MS)
            }
            3 if el >= DRAG_DONE_MS => {
                println!(
                    "drag-sim landed pet={:?} window {}",
                    view.pet_at(&d.key),
                    frame(view)
                );
                d.phase = 9;
                None
            }
            2 => Some(d.start + DRAG_DROP_MS),
            3 => Some(d.start + DRAG_DONE_MS),
            _ => None,
        }
    }

    /// 상태 표본: idle, thinking, typing, building, conducting(3), waiting, error, 1단계 충돌 한 쌍.
    fn scene() -> Snapshot {
        let states = [
            ("idle", PetState::Idle, 0),
            ("thinking", PetState::Thinking, 1),
            ("typing", PetState::Typing, 2),
            ("building", PetState::Building, 3),
            ("conducting", PetState::Conducting { n: 3 }, 4),
            ("waiting", PetState::Waiting, 5),
            ("error", PetState::Error, 6),
            ("glare-a", PetState::Conflict { level: 1 }, 7),
            ("glare-b", PetState::Conflict { level: 1 }, 1),
        ];
        let sessions = states
            .iter()
            .map(|&(id, state, color)| SessionView {
                info: info(id, state, color),
                tag: format!("demo › {id}"),
                repo: Some("demo".into()),
                branch: Some(id.into()),
            })
            .collect();
        Snapshot {
            sessions,
            conflicts: vec![ConflictView {
                a: key("glare-a"),
                b: key("glare-b"),
                file: "src/lib.rs".into(),
                function: Some("main".into()),
                level: 1,
                warned_at_ms: None,
            }],
        }
    }

    fn key(id: &str) -> SessionKey {
        SessionKey {
            agent: AgentId::Claude,
            id: id.into(),
        }
    }

    /// `SessionInfo`를 JSON으로 만든다(엔진이 더하는 선택 필드는 기본값).
    fn info(id: &str, state: PetState, color: u8) -> SessionInfo {
        serde_json::from_value(serde_json::json!({
            "key": key(id),
            "cwd": "/tmp/demo",
            "state": state,
            "color": color,
            "subagents": 0,
            "last_command": if id == "building" { Some("cargo build") } else { None },
            "last_tool": Some("Bash"),
            "waiting_since_ms": null,
            "visible": true,
            "last_event_ms": 0,
        }))
        .expect("SessionInfo JSON")
    }

    pub fn main() {
        let scene = std::env::args().any(|a| a == "--scene");
        // winit 기본값(Regular 정책, activateIgnoringOtherApps, 기본 메뉴)은 시작할 때 포커스를 뺏으므로 끈다.
        let event_loop = EventLoop::<UserEvent>::with_user_event()
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_activate_ignoring_other_apps(false)
            .with_default_menu(false)
            .build()
            .expect("event loop");
        let mut app = App {
            proxy: event_loop.create_proxy(),
            view: None,
            scene,
            engine: None,
            app_switch: None,
            timer: MainThreadMarker::new().and_then(WakeTimer::new),
            opts: Opts::parse(),
            next_pin: None,
            drag: None,
        };
        event_loop.run_app(&mut app).expect("run");
        drop(app.view.take());
        drop(app.app_switch.take());
        if let Some(h) = app.engine.take() {
            h.shutdown();
        }
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    app::main();
}
