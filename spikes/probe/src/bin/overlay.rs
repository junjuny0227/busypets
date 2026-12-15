//! 질문 5, 6: 주 모니터 아래쪽 투명 띠 창 + 메뉴바 아이콘.
//!
//! overlay [--pets N] [--fps F] [--level screensaver|status|popup] [--panel]
//!
//! - 펫(기본은 단색 원)을 좌우로 움직인다. 렌더러는 `PetRenderer` 뒤에 있어 Task 6에서 시트 렌더러로 바꾼다.
//! - 클릭 통과: 창은 기본으로 마우스 이벤트를 무시한다(hittest false). winit은 그동안 커서 이벤트를 주지 않으므로
//!   전역 커서 위치를 타이머로 읽는다(띠 안 30Hz, 밖 4Hz). 커서 아래 픽셀 알파가 0이 아닐 때만 hittest true.
//! - 메뉴바: `tick N`(1초마다 갱신), 체크 항목 `이름표 표시`, `종료`.
//! - stderr 로그: `hittest on/off`, `clicked pet N`, 메뉴 이벤트, winit CursorMoved 첫 수신과 종료 때 상태별 횟수.

use std::time::{Duration, Instant};

use probe::macos::{self, LayerPresenter, Level};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
use winit::window::{Window, WindowId};

const STRIP_HEIGHT: f64 = 200.0; // pt
const PET_SIZE: f64 = 80.0; // pt, 원 지름
const PET_BOTTOM: f64 = 20.0; // pt, 띠 아래에서 펫 아래까지
const SPEED: f64 = 60.0; // pt/s
const POLL_NEAR: Duration = Duration::from_millis(33); // 30Hz
const POLL_FAR: Duration = Duration::from_millis(250); // 4Hz

struct Args {
    pets: usize,
    fps: f64,
    level: Option<Level>,
    panel: bool,
}

fn usage() -> ! {
    eprintln!("usage: overlay [--pets N] [--fps F] [--level screensaver|status|popup] [--panel]");
    std::process::exit(2)
}

fn parse_args() -> Args {
    let mut a = Args { pets: 3, fps: 12.0, level: None, panel: false };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| usage());
        match k.as_str() {
            "--pets" => a.pets = val().parse().unwrap_or_else(|_| usage()),
            "--fps" => a.fps = val().parse().unwrap_or_else(|_| usage()),
            "--level" => a.level = Some(Level::parse(&val()).unwrap_or_else(|| usage())),
            "--panel" => a.panel = true,
            _ => usage(),
        }
    }
    if a.pets == 0 || a.fps <= 0.0 {
        usage();
    }
    a
}

/// 그릴 대상: 물리 픽셀 버퍼(premultiplied ARGB)와 배율.
struct Canvas {
    px: Vec<u32>,
    w: usize,
    h: usize,
    scale: f64,
}

impl Canvas {
    fn alpha_at(&self, x: f64, y: f64) -> u8 {
        let (x, y) = ((x * self.scale) as usize, (y * self.scale) as usize);
        if x >= self.w || y >= self.h {
            return 0;
        }
        (self.px[y * self.w + x] >> 24) as u8
    }
}

/// 펫 한 마리의 위치(띠 기준 pt, 왼쪽 위 원점). `vx`는 pt/s.
struct Pet {
    x: f64,
    y: f64,
    vx: f64,
}

/// 펫 그리기. Task 6에서 시트 렌더러로 바꾼다.
trait PetRenderer {
    /// 펫 경계 상자 크기(pt).
    fn size(&self) -> (f64, f64);
    fn draw(&mut self, canvas: &mut Canvas, index: usize, pet: &Pet, t: f64);
}

struct CircleRenderer;

const COLORS: [u32; 7] = [0xFFE0_5A47, 0xFF3D_A35D, 0xFF3B_7DD8, 0xFFE8_B730, 0xFF9B_59B6, 0xFF1A_BC9C, 0xFFE6_7E22];

impl PetRenderer for CircleRenderer {
    fn size(&self) -> (f64, f64) {
        (PET_SIZE, PET_SIZE)
    }

    fn draw(&mut self, c: &mut Canvas, index: usize, pet: &Pet, _t: f64) {
        let r = PET_SIZE / 2.0 * c.scale;
        let (cx, cy) = ((pet.x * c.scale) + r, (pet.y * c.scale) + r);
        let color = COLORS[index % COLORS.len()];
        let (y0, y1) = ((cy - r).max(0.0) as usize, ((cy + r).ceil() as usize).min(c.h));
        let (x0, x1) = ((cx - r).max(0.0) as usize, ((cx + r).ceil() as usize).min(c.w));
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                if dx * dx + dy * dy <= r * r {
                    c.px[y * c.w + x] = color;
                }
            }
        }
    }
}

#[derive(Debug)]
enum UserEvent {
    Menu(MenuEvent),
}

struct Ui {
    window: Window,
    presenter: LayerPresenter,
    _tray: TrayIcon,
    tick_item: MenuItem,
    nametag_item: CheckMenuItem,
    quit_item: MenuItem,
}

struct App {
    args: Args,
    ui: Option<Ui>,
    renderer: Box<dyn PetRenderer>,
    pets: Vec<Pet>,
    canvas: Canvas,
    hittest: bool,
    cursor_moves: [u64; 2],
    start: Instant,
    last_frame: Instant,
    next_frame: Instant,
    next_poll: Instant,
    next_tick: Instant,
    tick: u64,
}

impl App {
    fn new(args: Args) -> Self {
        let now = Instant::now();
        let n = args.pets;
        Self {
            pets: (0..n)
                .map(|i| Pet {
                    x: 0.0, // 창 크기를 안 뒤 init_ui에서 고르게 놓는다
                    y: STRIP_HEIGHT - PET_BOTTOM - PET_SIZE,
                    vx: if i % 2 == 0 { SPEED } else { -SPEED },
                })
                .collect(),
            args,
            ui: None,
            renderer: Box::new(CircleRenderer),
            canvas: Canvas { px: Vec::new(), w: 0, h: 0, scale: 1.0 },
            hittest: false,
            cursor_moves: [0; 2],
            start: now,
            last_frame: now,
            next_frame: now,
            next_poll: now,
            next_tick: now + Duration::from_secs(1),
            tick: 0,
        }
    }

    fn init_ui(&mut self, el: &ActiveEventLoop) {
        macos::set_accessory_policy();
        let attrs = Window::default_attributes()
            .with_title("agent-pet overlay probe")
            .with_transparent(true)
            .with_decorations(false)
            .with_resizable(false)
            .with_visible(false)
            .with_active(false)
            .with_inner_size(LogicalSize::new(800.0, STRIP_HEIGHT));
        let window = el.create_window(attrs).expect("create window");
        if self.args.panel && !macos::make_nonactivating_panel(&window) {
            eprintln!("panel: 인스턴스 크기가 달라 바꾸지 않았다");
        }
        macos::place_bottom_strip(&window, STRIP_HEIGHT);
        macos::configure_overlay(&window);
        if let Some(level) = self.args.level {
            macos::set_level(&window, level);
        }
        eprintln!("window level = {}", macos::level_of(&window));
        window.set_cursor_hittest(false).expect("hittest");
        let presenter = LayerPresenter::new(&window);

        // 펫을 띠 폭에 고르게 놓는다.
        let width = window.inner_size().to_logical::<f64>(window.scale_factor()).width;
        let n = self.pets.len() as f64;
        for (i, p) in self.pets.iter_mut().enumerate() {
            p.x = (width / n) * (i as f64 + 0.5) - PET_SIZE / 2.0;
        }

        // 메뉴바: macOS에서는 이벤트 루프가 돈 뒤(StartCause::Init 이후) 메인 스레드에서 만들어야 한다.
        let tick_item = MenuItem::new("tick 0", false, None);
        let nametag_item = CheckMenuItem::new("이름표 표시", true, true, None);
        let quit_item = MenuItem::new("종료", true, None);
        let menu = Menu::new();
        menu.append_items(&[&tick_item, &nametag_item, &PredefinedMenuItem::separator(), &quit_item])
            .expect("menu");
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon_templated(tray_icon_image())
            .with_tooltip("agent-pet overlay probe")
            .build()
            .expect("tray icon");

        self.ui = Some(Ui { window, presenter, _tray: tray, tick_item, nametag_item, quit_item });
    }

    fn step_and_draw(&mut self, now: Instant) {
        let Some(ui) = &self.ui else { return };
        let dt = (now - self.last_frame).as_secs_f64();
        self.last_frame = now;

        let size = ui.window.inner_size();
        let scale = ui.window.scale_factor();
        let (w, h) = (size.width as usize, size.height as usize);
        if w == 0 || h == 0 {
            return;
        }
        if self.canvas.w != w || self.canvas.h != h {
            self.canvas.px = vec![0; w * h];
            self.canvas.w = w;
            self.canvas.h = h;
        }
        self.canvas.scale = scale;

        let strip_w = w as f64 / scale;
        let (pw, _) = self.renderer.size();
        for p in &mut self.pets {
            p.x += p.vx * dt;
            if p.x < 0.0 {
                p.x = 0.0;
                p.vx = p.vx.abs();
            } else if p.x + pw > strip_w {
                p.x = strip_w - pw;
                p.vx = -p.vx.abs();
            }
        }

        self.canvas.px.fill(0);
        let t = (now - self.start).as_secs_f64();
        for (i, p) in self.pets.iter().enumerate() {
            self.renderer.draw(&mut self.canvas, i, p, t);
        }
        ui.presenter.present(&self.canvas.px, w, h, scale);
    }

    /// 커서 아래 픽셀 알파로 hittest를 정한다. 다음 확인까지의 간격을 돌려준다.
    fn update_hittest(&mut self) -> Duration {
        let Some(ui) = &self.ui else { return POLL_FAR };
        let pos = macos::cursor_in_window(&ui.window);
        let hit = pos.is_some_and(|(x, y)| self.canvas.alpha_at(x, y) != 0);
        if hit != self.hittest {
            self.hittest = hit;
            ui.window.set_cursor_hittest(hit).expect("hittest");
            eprintln!("hittest {}", if hit { "on" } else { "off" });
        }
        if pos.is_some() { POLL_NEAR } else { POLL_FAR }
    }

    /// 커서 아래의 펫 번호(1부터). 위에 그려진 펫이 먼저.
    fn pet_under_cursor(&self) -> Option<usize> {
        let ui = self.ui.as_ref()?;
        let (x, y) = macos::cursor_in_window(&ui.window)?;
        if self.canvas.alpha_at(x, y) == 0 {
            return None;
        }
        let (pw, ph) = self.renderer.size();
        self.pets
            .iter()
            .enumerate()
            .rev()
            .find(|(_, p)| x >= p.x && x < p.x + pw && y >= p.y && y < p.y + ph)
            .map(|(i, _)| i + 1)
    }

    fn on_tick(&mut self) {
        let Some(ui) = &self.ui else { return };
        self.tick += 1;
        ui.tick_item.set_text(format!("tick {}", self.tick));
        // 해상도·디스플레이 배치가 바뀌면 다시 붙인다(체크리스트 7).
        if macos::place_bottom_strip(&ui.window, STRIP_HEIGHT) {
            eprintln!("screen changed: re-placed strip");
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if cause == StartCause::Init {
            self.init_ui(el);
        }
    }

    fn resumed(&mut self, _el: &ActiveEventLoop) {}

    fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
        let UserEvent::Menu(e) = event;
        let Some(ui) = &self.ui else { return };
        if e.id == *ui.quit_item.id() {
            eprintln!("menu: 종료");
            el.exit();
        } else if e.id == *ui.nametag_item.id() {
            eprintln!("menu: 이름표 표시 = {}", ui.nametag_item.is_checked());
        }
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CursorMoved { .. } => {
                let i = self.hittest as usize;
                self.cursor_moves[i] += 1;
                if self.cursor_moves[i] == 1 {
                    eprintln!("winit CursorMoved received (hittest {})", self.hittest);
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                match self.pet_under_cursor() {
                    Some(n) => eprintln!("clicked pet {n}"),
                    None => eprintln!("click outside pet (hittest {})", self.hittest),
                }
            }
            WindowEvent::RedrawRequested => self.step_and_draw(Instant::now()),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_frame {
            self.step_and_draw(now);
            self.update_hittest(); // 펫이 움직였으니 커서가 멈춰 있어도 다시 본다
            let period = Duration::from_secs_f64(1.0 / self.args.fps);
            self.next_frame = (self.next_frame + period).max(now);
        }
        if now >= self.next_poll {
            self.next_poll = now + self.update_hittest();
        }
        if now >= self.next_tick {
            self.on_tick();
            self.next_tick += Duration::from_secs(1);
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_frame.min(self.next_poll).min(self.next_tick)));
    }
}

/// 메뉴바 아이콘: 32×32 채운 원(템플릿 이미지라 색은 시스템이 정한다).
fn tray_icon_image() -> Icon {
    const N: u32 = 32;
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = (x as f64 + 0.5 - 16.0, y as f64 + 0.5 - 16.0);
            let a = if dx * dx + dy * dy <= 14.0 * 14.0 { 255 } else { 0 };
            rgba.extend_from_slice(&[0, 0, 0, a]);
        }
    }
    Icon::from_rgba(rgba, N, N).expect("icon")
}

fn main() {
    let args = parse_args();
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        // winit은 기본으로 시작할 때 Regular 정책을 걸고 앱을 활성화한다. Dock 아이콘 깜빡임과 포커스 뺏기를 막는다.
        .with_activation_policy(ActivationPolicy::Accessory)
        .with_activate_ignoring_other_apps(false)
        .with_default_menu(false)
        .build()
        .expect("event loop");
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| {
        let _ = proxy.send_event(UserEvent::Menu(e));
    })));
    let mut app = App::new(args);
    event_loop.run_app(&mut app).expect("run app");
    eprintln!(
        "winit CursorMoved count: hittest off={} on={}",
        app.cursor_moves[0], app.cursor_moves[1]
    );
}
