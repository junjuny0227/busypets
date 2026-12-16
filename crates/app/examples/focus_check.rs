//! 포커스 확인용 예제(계획 4 Task 6). 오버레이 창만 띄우고 주 모니터 아래 띠에 색 사각형 3개를 둔다.
//! 사각형을 누르면 stdout에 `clicked N`(1–3)을 찍는다. 사각형 밖 클릭은 아래 창으로 통과한다
//! (커서를 폴링해 사각형 위일 때만 `set_accepts_mouse(true)`). 메뉴바의 `focus_check` 메뉴 `종료`로 끝낸다.
//!
//! `cargo run -p busypets --example focus_check`

#[cfg(target_os = "macos")]
mod app {
    use std::io::Write;
    use std::time::{Duration, Instant};

    use busypets::platform::OverlayEvent;
    use busypets::platform::macos::overlay::OverlayWindow;
    use objc2::MainThreadMarker;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_core_graphics::CGColor;
    use objc2_quartz_core::CALayer;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{TrayIcon, TrayIconBuilder};
    use winit::application::ApplicationHandler;
    use winit::event::{StartCause, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
    use winit::window::WindowId;

    /// 띠 높이(pt). 앱의 띠(`band_height_pt`, 펫·글자 크기에 따라 바뀐다)와 따로, 아래 사각형이 들어갈
    /// 고정 높이를 쓴다. 이 예제는 클릭 통과와 포커스만 본다.
    const BAND_HEIGHT: f64 = 200.0;
    /// 사각형(띠 왼쪽 위 원점 pt): x, y, 폭, 높이. 세로로 띠 가운데라 y 방향이 뒤집혀도 같은 자리다.
    const RECTS: [(f64, f64, f64, f64); 3] = [
        (300.0, 60.0, 120.0, 80.0),
        (500.0, 60.0, 120.0, 80.0),
        (700.0, 60.0, 120.0, 80.0),
    ];
    const COLORS: [(f64, f64, f64); 3] =
        [(0.90, 0.25, 0.25), (0.25, 0.75, 0.35), (0.25, 0.45, 0.95)];

    enum UserEvent {
        Overlay(OverlayEvent),
        Menu(MenuEvent),
    }

    impl From<OverlayEvent> for UserEvent {
        fn from(e: OverlayEvent) -> Self {
            Self::Overlay(e)
        }
    }

    struct Ui {
        overlay: OverlayWindow,
        _tray: TrayIcon,
        quit: MenuItem,
        _rects: Vec<objc2::rc::Retained<CALayer>>,
    }

    struct App {
        proxy: winit::event_loop::EventLoopProxy<UserEvent>,
        ui: Option<Ui>,
        accepts: bool,
    }

    fn rect_at(x: f64, y: f64) -> Option<usize> {
        RECTS
            .iter()
            .position(|&(rx, ry, w, h)| x >= rx && x < rx + w && y >= ry && y < ry + h)
    }

    impl App {
        fn init(&mut self) {
            let mtm = MainThreadMarker::new().expect("메인 스레드");
            let overlay = OverlayWindow::new(mtm, self.proxy.clone());
            let band = overlay
                .place_bottom_band(BAND_HEIGHT)
                .expect("화면이 하나는 있다");
            let root = overlay.root_layer();
            let rects = RECTS
                .iter()
                .zip(COLORS)
                .map(|(&(x, y, w, h), (r, g, b))| {
                    let layer = CALayer::new();
                    layer.setFrame(CGRect::new(CGPoint::new(x, y), CGSize::new(w, h)));
                    let color = CGColor::new_srgb(r, g, b, 1.0);
                    layer.setBackgroundColor(Some(&color));
                    root.addSublayer(&layer);
                    layer
                })
                .collect();
            // 메뉴바: 이벤트 루프가 돈 뒤(StartCause::Init) 메인 스레드에서 만든다.
            let quit = MenuItem::new("종료", true, None);
            let menu = Menu::new();
            menu.append(&quit).expect("menu");
            let tray = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_title("focus_check")
                .build()
                .expect("tray icon");
            println!(
                "ready band origin={:?} size={:?} scale={}",
                band.origin_pt, band.size_pt, band.scale_factor
            );
            let _ = std::io::stdout().flush();
            self.ui = Some(Ui {
                overlay,
                _tray: tray,
                quit,
                _rects: rects,
            });
        }

        /// 커서가 사각형 위일 때만 클릭을 받는다. 다음 확인까지의 간격을 돌려준다.
        fn poll_cursor(&mut self) -> Duration {
            let Some(ui) = &self.ui else {
                return Duration::from_millis(250);
            };
            let pos = ui.overlay.cursor_in_band();
            let hit = pos.is_some_and(|(x, y)| rect_at(x, y).is_some());
            if hit != self.accepts {
                self.accepts = hit;
                ui.overlay.set_accepts_mouse(hit);
            }
            // 띠 안 30Hz, 밖 4Hz.
            if pos.is_some() {
                Duration::from_millis(33)
            } else {
                Duration::from_millis(250)
            }
        }
    }

    impl ApplicationHandler<UserEvent> for App {
        fn new_events(&mut self, _el: &ActiveEventLoop, cause: StartCause) {
            if cause == StartCause::Init {
                self.init();
            }
        }

        fn resumed(&mut self, _el: &ActiveEventLoop) {}

        fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
            match event {
                // 누르는 순간(포커스는 mouseDown에서 갈린다). 끌기·떼기는 이 예제에서 쓰지 않는다.
                UserEvent::Overlay(OverlayEvent::Press { x_pt, y_pt }) => {
                    match rect_at(x_pt, y_pt) {
                        Some(i) => println!("clicked {}", i + 1),
                        None => println!("click outside ({x_pt:.1}, {y_pt:.1})"),
                    }
                    let _ = std::io::stdout().flush();
                }
                UserEvent::Overlay(OverlayEvent::Drag { .. } | OverlayEvent::Release { .. }) => {}
                UserEvent::Menu(e) => {
                    if self.ui.as_ref().is_some_and(|ui| e.id == *ui.quit.id()) {
                        println!("quit");
                        let _ = std::io::stdout().flush();
                        el.exit();
                    }
                }
            }
        }

        fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, _event: WindowEvent) {}

        fn about_to_wait(&mut self, el: &ActiveEventLoop) {
            let next = self.poll_cursor();
            el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + next));
        }
    }

    pub fn main() {
        // winit 기본값(Regular 정책, activateIgnoringOtherApps, 기본 메뉴)은 시작할 때 포커스를 뺏으므로 끈다.
        let event_loop = EventLoop::<UserEvent>::with_user_event()
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_activate_ignoring_other_apps(false)
            .with_default_menu(false)
            .build()
            .expect("event loop");
        let proxy = event_loop.create_proxy();
        let menu_proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| {
            let _ = menu_proxy.send_event(UserEvent::Menu(e));
        })));
        let mut app = App {
            proxy,
            ui: None,
            accepts: false,
        };
        event_loop.run_app(&mut app).expect("run");
        // 창과 메뉴바 항목을 이벤트 루프가 끝난 뒤 메인 스레드에서 놓는다.
        drop(app.ui.take());
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    app::main();
}
