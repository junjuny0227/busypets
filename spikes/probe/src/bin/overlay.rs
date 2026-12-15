//! 질문 5, 6: 주 모니터 아래쪽 투명 띠 창 + 메뉴바 아이콘. 질문 7: 펫 7마리 렌더 비용.
//!
//! overlay [--pets N] [--fps F] [--level screensaver|status|popup] [--panel]
//!         [--sheet <dir>] [--present strip|layers|frames|cells|surfaces] [--screen N] [--frame K] [--snapshot <png>]
//!
//! - 펫(기본은 단색 원)을 좌우로 움직인다. 렌더러는 `PetRenderer` 뒤에 있다.
//! - `--sheet <dir>`: `spikes/layers.mjs` 출력 폴더(`slime-color.png`, `slime-light[-<색>].png`, `slime.json`).
//!   펫 i는 `PALETTES[i]` 색이다(1 초록, 2 파랑, 3 보라, 4 주황, 5 분홍, 6 청록, 7 노랑). 시작할 때
//!   color 층을 그 색으로 정확 치환하고 그 색으로 따로 구운 glow 층과 합성한다(`sheet::compose`, 질문 7 결정 C).
//!   시트 1px = 1pt, 프레임은 시트의 fps(30)로 시간에 맞춰 고른다. 펫마다 7프레임씩 어긋나게 시작한다.
//! - `--present strip`(기본): 띠 전체를 CGImage 하나로(버퍼 재사용, 지난번 그린 사각형만 지움).
//!   `--present layers`: 펫마다 CALayer 하나, `contents`는 시트 전체, 매 프레임 `contentsRect`와 `frame`만 바꾼다.
//!   `--present frames`: 펫마다 CALayer 하나, 매 프레임 `contents`를 그 프레임만 잘라 낸 CGImage로 바꾼다.
//!   `--present cells`: 펫마다 CALayer 하나, 프레임별 CGImage를 미리 만들어 두고 매 프레임 `contents`만 바꾼다.
//!   `--present surfaces`: 펫마다 CALayer 하나, `contents`는 시트를 담은 IOSurface, 매 프레임 `contentsRect`만 바꾼다.
//!   시트를 IOSurface에 옮긴 뒤 앱 쪽 시트 사본은 버린다(클릭 판정은 몸 알파만 쓴다).
//!   (`layers`, `frames`, `cells`, `surfaces`는 `--sheet` 필요)
//! - `--pets 0`: 펫 없음. 프레임 타이머와 커서 폴링을 멈춘다(메뉴 tick 1초만 돈다).
//! - `--screen N`: `NSScreen.screens[N]` 아래에 띠를 둔다(기본 0 = 주 모니터). 배율 2 화면 측정용.
//! - `--frame K`: 확인용. 모든 펫을 시트의 K번 프레임에 고정하고 움직이지 않게 한다.
//! - `--snapshot <png>`: 확인용. 3프레임 뒤 layer 트리를 프로세스 안에서 그려(`macos::snapshot`, 화면 기록 권한
//!   필요 없음) PNG로 쓰고 끝낸다. `--frame`과 함께 써서 두 `--present` 방식의 결과를 픽셀 단위로 비교한다.
//! - 클릭 통과: 창은 기본으로 마우스 이벤트를 무시한다(hittest false). winit은 그동안 커서 이벤트를 주지 않으므로
//!   전역 커서 위치를 타이머로 읽는다(띠 안 30Hz, 밖 4Hz). 커서 아래 펫 픽셀 알파가 0이 아닐 때만 hittest true(시트 펫은 glow를 뺀 몸 알파).
//! - 메뉴바: `tick N`(1초마다 갱신), 체크 항목 `이름표 표시`, `종료`.
//! - stderr 로그: `hittest on/off`, `clicked pet N`, 메뉴 이벤트, winit CursorMoved 첫 수신과 종료 때 상태별 횟수.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use probe::macos::{self, LayerMode, Level, PetLayers, Rect, StripPresenter};
use probe::sheet::{self, Image};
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

#[derive(Clone, Copy, PartialEq)]
enum PresentMode {
    Strip,
    Layers,
    Frames,
    Cells,
    Surfaces,
}

struct Args {
    pets: usize,
    fps: f64,
    level: Option<Level>,
    panel: bool,
    sheet: Option<PathBuf>,
    present: PresentMode,
    screen: usize,
    frame: Option<usize>,
    snapshot: Option<PathBuf>,
}

fn usage() -> ! {
    eprintln!(
        "usage: overlay [--pets N] [--fps F] [--level screensaver|status|popup] [--panel] \
         [--sheet <dir>] [--present strip|layers|frames|cells|surfaces] [--screen N] [--frame K] [--snapshot <png>]"
    );
    std::process::exit(2)
}

fn parse_args() -> Args {
    let mut a = Args {
        pets: 3,
        fps: 12.0,
        level: None,
        panel: false,
        sheet: None,
        present: PresentMode::Strip,
        screen: 0,
        frame: None,
        snapshot: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| usage());
        match k.as_str() {
            "--pets" => a.pets = val().parse().unwrap_or_else(|_| usage()),
            "--fps" => a.fps = val().parse().unwrap_or_else(|_| usage()),
            "--level" => a.level = Some(Level::parse(&val()).unwrap_or_else(|| usage())),
            "--panel" => a.panel = true,
            "--sheet" => a.sheet = Some(PathBuf::from(val())),
            "--present" => {
                a.present = match val().as_str() {
                    "strip" => PresentMode::Strip,
                    "layers" => PresentMode::Layers,
                    "frames" => PresentMode::Frames,
                    "cells" => PresentMode::Cells,
                    "surfaces" => PresentMode::Surfaces,
                    _ => usage(),
                }
            }
            "--screen" => a.screen = val().parse().unwrap_or_else(|_| usage()),
            "--frame" => a.frame = Some(val().parse().unwrap_or_else(|_| usage())),
            "--snapshot" => a.snapshot = Some(PathBuf::from(val())),
            _ => usage(),
        }
    }
    let sheet_pets_ok = a.sheet.is_none() || a.pets <= PALETTES.len();
    if a.fps <= 0.0 || !sheet_pets_ok || (a.present != PresentMode::Strip && a.sheet.is_none()) {
        usage();
    }
    a
}

/// 그릴 대상: 물리 픽셀 버퍼(premultiplied ARGB)와 배율.
struct Canvas<'a> {
    px: &'a mut [u32],
    w: usize,
    h: usize,
    scale: f64,
}

/// 펫 한 마리의 위치(띠 기준 pt, 왼쪽 위 원점). `vx`는 pt/s.
struct Pet {
    x: f64,
    y: f64,
    vx: f64,
}

/// 펫 그리기.
trait PetRenderer {
    /// 펫 경계 상자 크기(pt).
    fn size(&self) -> (f64, f64);
    /// 캔버스에 그리고, 건드린 사각형(물리 픽셀)을 돌려준다.
    fn draw(&self, canvas: &mut Canvas, index: usize, pet: &Pet, t: f64) -> Rect;
    /// 펫 상자 안 (x, y) pt의 알파(클릭 통과 판정).
    fn alpha(&self, index: usize, t: f64, x: f64, y: f64) -> u8;
}

/// 그릴 위치를 물리 픽셀 격자에 맞춘다(픽셀 아트가 번지지 않게. 두 `--present` 방식이 같은 위치에 그린다).
fn snap(v: f64, scale: f64) -> f64 {
    (v * scale).round() / scale
}

/// 펫 상자를 캔버스 물리 픽셀 사각형으로(잘라서).
fn pet_rect(c: &Canvas, pet: &Pet, (pw, ph): (f64, f64)) -> Rect {
    let s = c.scale;
    let x0 = (pet.x * s).max(0.0) as usize;
    let y0 = (pet.y * s).max(0.0) as usize;
    let x1 = (((pet.x + pw) * s).ceil() as usize).min(c.w);
    let y1 = (((pet.y + ph) * s).ceil() as usize).min(c.h);
    [x0.min(x1), y0.min(y1), x1, y1]
}

struct CircleRenderer;

/// 원 펫 색. 번호는 이 순서다(1 빨강, 2 초록, 3 파랑, …). 원은 서로 지나쳐 가므로 위치가 아니라 색으로 구별한다.
const COLORS: [u32; 7] = [0xFFE0_5A47, 0xFF3D_A35D, 0xFF3B_7DD8, 0xFFE8_B730, 0xFF9B_59B6, 0xFF1A_BC9C, 0xFFE6_7E22];

impl PetRenderer for CircleRenderer {
    fn size(&self) -> (f64, f64) {
        (PET_SIZE, PET_SIZE)
    }

    fn draw(&self, c: &mut Canvas, index: usize, pet: &Pet, _t: f64) -> Rect {
        let r = PET_SIZE / 2.0 * c.scale;
        let (cx, cy) = ((pet.x * c.scale) + r, (pet.y * c.scale) + r);
        let color = COLORS[index % COLORS.len()];
        let rect = pet_rect(c, pet, self.size());
        for y in rect[1]..rect[3] {
            for x in rect[0]..rect[2] {
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                if dx * dx + dy * dy <= r * r {
                    c.px[y * c.w + x] = color;
                }
            }
        }
        rect
    }

    fn alpha(&self, _index: usize, _t: f64, x: f64, y: f64) -> u8 {
        let r = PET_SIZE / 2.0;
        let (dx, dy) = (x - r, y - r);
        if dx * dx + dy * dy <= r * r { 255 } else { 0 }
    }
}

/// 에이전트 팔레트(7단계). `spikes/assets.sh`와 같은 값, 같은 순서. 0번(초록)이 시트의 기준 팔레트.
const PALETTES: [(&str, &str); 7] = [
    ("green", "#061412,#0b2f2b,#12594a,#1f8f4f,#47c752,#a6f06a,#f0ffd2"),
    ("blue", "#060a1a,#0b1a3f,#123a7a,#1f62b8,#4796e6,#a6d4ff,#f0f8ff"),
    ("purple", "#0f0618,#25103f,#45207a,#6b34b8,#9a5ce6,#cfa6ff,#f6f0ff"),
    ("orange", "#1a0b04,#3f1c08,#7a3a10,#b8621f,#e69447,#ffd0a6,#fff6f0"),
    ("pink", "#1a0610,#3f0b2a,#7a1255,#b81f7e,#e647a8,#ffa6d8,#fff0f8"),
    ("teal", "#04141a,#08323f,#10627a,#1f98b8,#47c8e6,#a6eeff,#f0fcff"),
    ("yellow", "#1a1604,#3f3608,#7a6810,#b89c1f,#e6cc47,#fff2a6,#fffcf0"),
];

/// pixelfx 시트 렌더러. 펫마다 그 색으로 합성한 시트(premultiplied ARGB)를 하나씩 갖는다.
struct SheetRenderer {
    /// `--present surfaces`에서는 IOSurface로 옮긴 뒤 비운다(`strip`만 이 픽셀로 그린다).
    sheets: RefCell<Vec<Arc<[u32]>>>,
    /// 클릭 판정용 몸 알파(color 층의 알파, 모든 색이 같다). glow는 프레임 상자의 74.6%까지 번져서
    /// 합성한 알파로 판정하면 빛 번짐 위의 클릭까지 잡는다.
    body_alpha: Vec<u8>,
    sw: usize,
    sh: usize,
    frames: Vec<[usize; 4]>,
    fps: f64,
    fixed: Option<usize>,
}

impl SheetRenderer {
    fn load(dir: &Path, pets: usize, fixed: Option<usize>) -> Self {
        let t0 = Instant::now();
        let meta = sheet::load_meta(&dir.join("slime.json"));
        let color = sheet::load_png(&dir.join("slime-color.png"));
        let base = sheet::parse_palette(PALETTES[0].1).expect("palette");
        let sheets: Vec<Arc<[u32]>> = (0..pets)
            .map(|i| {
                let (name, pal) = PALETTES[i];
                let to = sheet::parse_palette(pal).expect("palette");
                let file = if i == 0 { "slime-light.png".to_string() } else { format!("slime-light-{name}.png") };
                let light: Image = sheet::load_png(&dir.join(file));
                let (img, _) = sheet::compose(&color, &light, &base, &to, &to);
                sheet::pixelfx_to_argb(&img)
            })
            .collect();
        eprintln!(
            "sheet: {}x{}, {} frames @ {}fps, {} pets composed in {:.0}ms",
            color.w,
            color.h,
            meta.frames.len(),
            meta.fps,
            pets,
            t0.elapsed().as_secs_f64() * 1000.0
        );
        let body_alpha = color.rgba.chunks_exact(4).map(|p| p[3]).collect();
        Self { sheets: RefCell::new(sheets), body_alpha, sw: color.w, sh: color.h, frames: meta.frames, fps: meta.fps, fixed }
    }

    /// i번 펫의 t초 프레임 번호.
    fn frame_index(&self, index: usize, t: f64) -> usize {
        self.fixed.unwrap_or((t * self.fps) as usize + index * 7) % self.frames.len()
    }

    /// i번 펫의 t초 프레임(시트 안 [x, y, w, h] 픽셀).
    fn frame(&self, index: usize, t: f64) -> [usize; 4] {
        self.frames[self.frame_index(index, t)]
    }
}

impl PetRenderer for SheetRenderer {
    fn size(&self) -> (f64, f64) {
        (self.frames[0][2] as f64, self.frames[0][3] as f64)
    }

    /// 시트 1px = 1pt. 물리 픽셀마다 가장 가까운 시트 픽셀을 premultiplied "over"로 얹는다(펫끼리 겹칠 수 있다).
    fn draw(&self, c: &mut Canvas, index: usize, pet: &Pet, t: f64) -> Rect {
        let [fx, fy, fw, fh] = self.frame(index, t);
        let sheets = self.sheets.borrow();
        let sheet = &sheets[index];
        let pet = &Pet { x: snap(pet.x, c.scale), y: snap(pet.y, c.scale), vx: pet.vx };
        let rect = pet_rect(c, pet, self.size());
        for y in rect[1]..rect[3] {
            let sy = ((y as f64 + 0.5) / c.scale - pet.y) as usize;
            if sy >= fh {
                continue;
            }
            let row = &sheet[(fy + sy) * self.sw + fx..][..fw];
            let dst = &mut c.px[y * c.w..][..c.w];
            for x in rect[0]..rect[2] {
                let sx = ((x as f64 + 0.5) / c.scale - pet.x) as usize;
                if sx >= fw {
                    continue;
                }
                let s = row[sx];
                let a = s >> 24;
                if a == 255 {
                    dst[x] = s;
                } else if a != 0 {
                    let d = dst[x];
                    let k = 255 - a;
                    let ch = |sh: u32| ((((d >> sh) & 255) * k + 127) / 255) << sh;
                    dst[x] = s.wrapping_add(ch(24) | ch(16) | ch(8) | ch(0));
                }
            }
        }
        rect
    }

    fn alpha(&self, index: usize, t: f64, x: f64, y: f64) -> u8 {
        let [fx, fy, fw, fh] = self.frame(index, t);
        let (sx, sy) = (x as usize, y as usize);
        if sx >= fw || sy >= fh {
            return 0;
        }
        self.body_alpha[(fy + sy) * self.sw + fx + sx]
    }
}

#[derive(Debug)]
enum UserEvent {
    Menu(MenuEvent),
}

enum Presenter {
    Strip(StripPresenter),
    Layers(PetLayers),
}

struct Ui {
    window: Window,
    presenter: Presenter,
    _tray: TrayIcon,
    tick_item: MenuItem,
    nametag_item: CheckMenuItem,
    quit_item: MenuItem,
}

/// 마감이 없는 타이머(펫 0마리일 때 프레임·폴링).
fn never() -> Instant {
    Instant::now() + Duration::from_secs(86_400)
}

struct App {
    args: Args,
    ui: Option<Ui>,
    renderer: Rc<dyn PetRenderer>,
    sheet: Option<Rc<SheetRenderer>>,
    pets: Vec<Pet>,
    /// 마지막으로 그린 프레임의 시각(초). 클릭 통과 판정이 화면에 보이는 프레임을 보도록.
    last_t: f64,
    hittest: bool,
    cursor_moves: [u64; 2],
    start: Instant,
    last_frame: Instant,
    next_frame: Instant,
    next_poll: Instant,
    next_tick: Instant,
    tick: u64,
    frames_drawn: u64,
}

impl App {
    fn new(args: Args) -> Self {
        let now = Instant::now();
        let n = args.pets;
        let sheet = args.sheet.as_deref().map(|d| Rc::new(SheetRenderer::load(d, n, args.frame)));
        let renderer: Rc<dyn PetRenderer> = match &sheet {
            Some(s) => s.clone(),
            None => Rc::new(CircleRenderer),
        };
        let (_, ph) = renderer.size();
        // 펫이 없으면 프레임 타이머와 커서 폴링을 멈춘다(스펙 6.6 "펫이 하나도 없으면 멈춘다").
        let (next_frame, next_poll) = if n == 0 { (never(), never()) } else { (now, now) };
        Self {
            pets: (0..n)
                .map(|i| Pet {
                    x: 0.0, // 창 크기를 안 뒤 init_ui에서 고르게 놓는다
                    y: STRIP_HEIGHT - PET_BOTTOM - ph,
                    vx: if i % 2 == 0 { SPEED } else { -SPEED },
                })
                .collect(),
            args,
            ui: None,
            renderer,
            sheet,
            last_t: 0.0,
            hittest: false,
            cursor_moves: [0; 2],
            start: now,
            last_frame: now,
            next_frame,
            next_poll,
            next_tick: now + Duration::from_secs(1),
            tick: 0,
            frames_drawn: 0,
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
        for (i, f, scale) in macos::screens_info() {
            eprintln!("screen {i}: {}x{} pt at ({}, {}), scale {scale}", f.size.width, f.size.height, f.origin.x, f.origin.y);
        }
        macos::place_bottom_strip(&window, STRIP_HEIGHT, self.args.screen);
        macos::configure_overlay(&window);
        if let Some(level) = self.args.level {
            macos::set_level(&window, level);
        }
        eprintln!("window level = {}", macos::level_of(&window));
        window.set_cursor_hittest(false).expect("hittest");
        let presenter = match (self.args.present, &self.sheet) {
            (PresentMode::Strip, _) | (_, None) => Presenter::Strip(StripPresenter::new(&window)),
            (mode, Some(s)) => Presenter::Layers(PetLayers::new(
                &window,
                &s.sheets.borrow(),
                (s.sw, s.sh),
                &s.frames,
                match mode {
                    PresentMode::Frames => LayerMode::SubImage,
                    PresentMode::Cells => LayerMode::Cells,
                    PresentMode::Surfaces => LayerMode::Surface,
                    _ => LayerMode::Sheet,
                },
            )),
        };

        if self.args.present == PresentMode::Surfaces
            && let Some(s) = &self.sheet
        {
            s.sheets.borrow_mut().clear();
        }

        // 펫을 띠 폭에 고르게 놓는다.
        let size = window.inner_size();
        let width = size.to_logical::<f64>(window.scale_factor()).width;
        eprintln!(
            "strip: {}x{} px, scale {}, present {}",
            size.width,
            size.height,
            window.scale_factor(),
            match self.args.present {
                PresentMode::Strip => "strip",
                PresentMode::Layers => "layers",
                PresentMode::Frames => "frames",
                PresentMode::Cells => "cells",
                PresentMode::Surfaces => "surfaces",
            }
        );
        let n = self.pets.len() as f64;
        let (pw, _) = self.renderer.size();
        for (i, p) in self.pets.iter_mut().enumerate() {
            p.x = (width / n) * (i as f64 + 0.5) - pw / 2.0;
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
        let Some(ui) = &mut self.ui else { return };
        if self.pets.is_empty() {
            return;
        }
        let dt = (now - self.last_frame).as_secs_f64();
        self.last_frame = now;

        let size = ui.window.inner_size();
        let scale = ui.window.scale_factor();
        let (w, h) = (size.width as usize, size.height as usize);
        if w == 0 || h == 0 {
            return;
        }

        let strip_w = w as f64 / scale;
        let (pw, ph) = self.renderer.size();
        let dt = if self.args.frame.is_some() { 0.0 } else { dt };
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

        let t = (now - self.start).as_secs_f64();
        self.last_t = t;
        match &mut ui.presenter {
            Presenter::Strip(sp) => {
                let (renderer, pets) = (&self.renderer, &self.pets);
                sp.present(w, h, scale, |px, dirty| {
                    for r in dirty.iter() {
                        for y in r[1]..r[3] {
                            px[y * w + r[0]..y * w + r[2]].fill(0);
                        }
                    }
                    dirty.clear();
                    let mut c = Canvas { px, w, h, scale };
                    for (i, p) in pets.iter().enumerate() {
                        dirty.push(renderer.draw(&mut c, i, p, t));
                    }
                });
            }
            Presenter::Layers(pl) => {
                let s = self.sheet.as_ref().expect("layers는 --sheet가 필요하다");
                let v: Vec<(CGRect, [usize; 4], usize)> = self
                    .pets
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let o = CGPoint::new(snap(p.x, scale), snap(p.y, scale));
                        let k = s.frame_index(i, t);
                        (CGRect::new(o, CGSize::new(pw, ph)), s.frames[k], k)
                    })
                    .collect();
                pl.update(&v);
            }
        }
        self.frames_drawn += 1;
    }

    /// `--snapshot`: layer 트리를 그려 PNG(straight RGBA)로 쓴다.
    fn write_snapshot(&self, path: &Path) {
        let Some(ui) = &self.ui else { return };
        let (px, w, h) = macos::snapshot(&ui.window, ui.window.scale_factor());
        let mut rgba = Vec::with_capacity(w * h * 4);
        for p in px {
            let a = p >> 24;
            let un = |c: u32| if a == 0 { 0 } else { ((c & 255) * 255 + a / 2) / a } as u8;
            rgba.extend_from_slice(&[un(p >> 16), un(p >> 8), un(p), a as u8]);
        }
        sheet::save_png(path, &Image { w, h, rgba });
        eprintln!("snapshot: {}x{} -> {}", w, h, path.display());
    }

    /// 커서 아래 펫(위에 그려진 펫이 먼저)의 번호(0부터).
    fn hit_pet(&self, (x, y): (f64, f64)) -> Option<usize> {
        let (pw, ph) = self.renderer.size();
        self.pets.iter().enumerate().rev().find_map(|(i, p)| {
            let inside = x >= p.x && x < p.x + pw && y >= p.y && y < p.y + ph;
            (inside && self.renderer.alpha(i, self.last_t, x - p.x, y - p.y) != 0).then_some(i)
        })
    }

    /// 커서 아래 펫 픽셀 알파로 hittest를 정한다. 다음 확인까지의 간격을 돌려준다.
    fn update_hittest(&mut self) -> Duration {
        let Some(ui) = &self.ui else { return POLL_FAR };
        let pos = macos::cursor_in_window(&ui.window);
        let hit = pos.is_some_and(|p| self.hit_pet(p).is_some());
        if hit != self.hittest {
            self.hittest = hit;
            ui.window.set_cursor_hittest(hit).expect("hittest");
            eprintln!("hittest {}", if hit { "on" } else { "off" });
        }
        if pos.is_some() { POLL_NEAR } else { POLL_FAR }
    }

    /// 커서 아래의 펫 번호(1부터).
    fn pet_under_cursor(&self) -> Option<usize> {
        let ui = self.ui.as_ref()?;
        self.hit_pet(macos::cursor_in_window(&ui.window)?).map(|i| i + 1)
    }

    fn on_tick(&mut self) {
        let Some(ui) = &self.ui else { return };
        self.tick += 1;
        ui.tick_item.set_text(format!("tick {}", self.tick));
        // 해상도·디스플레이 배치가 바뀌면 다시 붙인다(체크리스트 7).
        if macos::place_bottom_strip(&ui.window, STRIP_HEIGHT, self.args.screen) {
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
            if self.frames_drawn >= 3 && let Some(path) = &self.args.snapshot {
                self.write_snapshot(path);
                el.exit();
            }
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
