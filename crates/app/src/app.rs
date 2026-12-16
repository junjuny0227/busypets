//! 앱 조립 (계획 4 Task 11).
//!
//! 시작 순서([`startup_order`]): 이벤트 루프(accessory, 앱 활성화 없음, 기본 메뉴 없음) → 설정 읽기 →
//! 엔진 시작(소켓 서버가 이때부터 hook에 답한다) → `StartCause::Init`에서 메뉴바 → 오버레이 → 첫 실행
//! 처리(알림창) → 단축키 → 로그인 항목 상태 → 새 버전 확인 예약. 엔진은 알림창보다 먼저 돌아서
//! 첫 실행 알림창이 떠 있는 동안에도 hook은 기다리지 않는다.
//!
//! 메인 스레드는 엔진 잠금을 오래 잡지 않는다: snapshot은 구독 채널을 도우미 스레드가 받아
//! `EventLoopProxy`로 넘긴다. 펫 클릭은 `OverlayView`가 창 가져오기 작업 스레드(Task 7a)에 맡긴다.

use std::path::{Path, PathBuf};

use crate::brand::APP_NAME;
use crate::l10n::{Lang, Msg, fill, tr};

/// 에셋 폴더를 덮어쓰는 환경 변수.
pub const ASSETS_DIR_ENV: &str = "BUSYPETS_ASSETS_DIR";

/// 시작 단계. [`startup_order`]가 차례를 정하고 앱은 그 차례대로 한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    EventLoop,
    LoadConfig,
    StartEngine,
    MenuBar,
    Overlay,
    FirstRun,
    Hotkey,
    LoginItem,
    UpdateSchedule,
}

const STARTUP: [Step; 9] = [
    Step::EventLoop,
    Step::LoadConfig,
    Step::StartEngine,
    Step::MenuBar,
    Step::Overlay,
    Step::FirstRun,
    Step::Hotkey,
    Step::LoginItem,
    Step::UpdateSchedule,
];

/// 시작 순서. 앞 셋은 이벤트 루프가 돌기 전에, 나머지는 `StartCause::Init`에서 한다.
pub fn startup_order() -> &'static [Step] {
    &STARTUP
}

/// 소켓에 다른 앱이 이미 살아 있을 때의 알림창 (제목, 본문). 본문은 메뉴바 `≪` 안내다.
pub fn duplicate_launch_message(lang: Lang) -> (String, String) {
    let title = fill(tr(Msg::AlreadyRunning, lang), &[("app", APP_NAME)]);
    (title, tr(Msg::MenubarOverflowHint, lang).to_string())
}

/// 에셋 폴더: `BUSYPETS_ASSETS_DIR` → 실행 파일 기준 `../Resources/assets`(번들 안) →
/// 저장소의 `assets/`(개발 빌드) 순서로 처음 있는 곳.
pub fn assets_dir() -> PathBuf {
    let env = std::env::var_os(ASSETS_DIR_ENV)
        .filter(|d| !d.is_empty())
        .map(PathBuf::from);
    let exe = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .unwrap_or_default();
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    assets_dir_from(env.as_deref(), &exe, &dev)
}

/// [`assets_dir`]의 판단. 앞의 둘이 모두 없으면 `dev`를 돌려준다.
pub fn assets_dir_from(env: Option<&Path>, exe: &Path, dev: &Path) -> PathBuf {
    if let Some(dir) = env.filter(|d| d.is_dir()) {
        return dir.to_path_buf();
    }
    // <앱>.app/Contents/MacOS/<실행 파일> → <앱>.app/Contents/Resources/assets
    if let Some(bundle) = exe
        .parent()
        .and_then(Path::parent)
        .map(|contents| contents.join("Resources/assets"))
        .filter(|d| d.is_dir())
    {
        return bundle;
    }
    dev.to_path_buf()
}

/// 펫 종류가 없을 때 쓰는 펫.
pub const DEFAULT_PET: &str = "slime";

/// 오버레이에 쓸 펫: 설정의 `pet` 팩 폴더(`assets/pets/<pet>/pet.toml`)가 있으면 그것, 없거나 이름이 경로 성분이
/// 아니면 [`DEFAULT_PET`](한 줄 남긴다).
pub fn overlay_pet<'a>(assets: &Path, pet: &'a str) -> &'a str {
    let simple = !pet.is_empty() && !pet.contains(['/', '\\']) && pet != "." && pet != "..";
    if simple && assets.join("pets").join(pet).join("pet.toml").is_file() {
        return pet;
    }
    eprintln!("{APP_NAME}: unknown pet {pet:?}; using {DEFAULT_PET}");
    DEFAULT_PET
}

#[cfg(target_os = "macos")]
pub use macos::run;

#[cfg(target_os = "macos")]
mod macos {
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant, SystemTime};

    use objc2::MainThreadMarker;
    use pet_agents::all_connectors;
    use pet_core::view::Snapshot;
    use pet_engine::{AppConfig, Engine, EngineConfig, EngineHandle, now_ms, save_config};
    use winit::application::ApplicationHandler;
    use winit::event::{StartCause, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
    use winit::window::WindowId;

    use super::{Step, assets_dir, duplicate_launch_message, overlay_pet, startup_order};
    use crate::brand::{APP_NAME, REPO};
    use crate::hotkey::{HideHotkey, expire_dnd, pets_hidden, toggle_dnd};
    use crate::l10n::{Lang, Msg, agent_note, fill, tr};
    use crate::login_item::{LoginItem, toggle, turn_on_first_run};
    use crate::onboarding::{
        LaunchPlace, Onboarding, connect, disconnect_all, inside_app_bundle, launch_place, present,
        stale_agents, startup_plan,
    };
    use crate::paths;
    use crate::platform::OverlayEvent;
    use crate::platform::macos::alert;
    use crate::platform::macos::app_switch::{AppSwitchWatch, ack_on_app_switch};
    use crate::platform::macos::focus::procs::gui_app;
    use crate::platform::macos::login::MainAppLogin;
    use crate::platform::macos::overlay::WakeTimer;
    use crate::settings_watch::{self, reload_if_changed};
    use crate::ui::menu_model::{
        AgentRow, LoginState, MenuId, UiState, UpdateInfo, build_menu, menubar_title,
    };
    use crate::ui::menubar::MenuBar;
    use crate::ui::overlay_view::{OverlayView, Wake};
    use crate::update::{check_now, download_page, spawn_checker};

    /// 메뉴(경과 시간, 방해 금지 남은 시간)와 방해 금지 만료를 보는 간격.
    const MENU_REFRESH_MS: u64 = 1_000;
    /// 메뉴가 열려 있는 동안 연결부 `is_installed`와 로그인 항목 상태를 다시 보는 간격(사용자가 밖에서 바꿀 수
    /// 있다). 둘은 메뉴에만 보이므로 닫혀 있는 동안은 읽지 않고 메뉴가 열릴 때 바로 읽는다(로그인 항목 상태는
    /// `SMAppService` XPC라 무겁다, 계획 4 Task 12 CPU 측정).
    const AGENTS_REFRESH_MS: u64 = 5_000;

    enum UserEvent {
        Overlay(OverlayEvent),
        Snapshot(Snapshot),
        Menu(MenuId),
        /// 메뉴가 열렸다. 메뉴에만 보이는 연결 상태와 로그인 항목을 다시 읽는다.
        MenuOpened,
        /// 메뉴가 닫혔다. 열려 있는 동안 미룬 구조 변경을 넣는다.
        MenuClosed,
        Hotkey,
        Update(UpdateInfo),
    }

    impl From<OverlayEvent> for UserEvent {
        fn from(e: OverlayEvent) -> Self {
            UserEvent::Overlay(e)
        }
    }

    struct App {
        proxy: EventLoopProxy<UserEvent>,
        lang: Lang,
        exe: PathBuf,
        home: PathBuf,
        place: LaunchPlace,
        assets: PathBuf,
        config_path: PathBuf,
        config_mtime: Option<SystemTime>,
        config_error: bool,
        cfg: AppConfig,
        engine: Option<EngineHandle>,
        /// 소켓에 다른 앱이 살아 있어 엔진을 띄우지 못했다(Init에서 알리고 끝낸다).
        duplicate: bool,
        snap: Snapshot,
        menubar: Option<MenuBar>,
        menubar_title: String,
        view: Option<OverlayView>,
        /// 오버레이에 마지막으로 준 값(같은 값을 다시 주면 다시 그린다).
        shown_hidden: Option<bool>,
        shown_tags: Option<bool>,
        /// 오버레이에 마지막으로 준 (펫 배율, 글자 배율).
        shown_sizes: Option<(u32, u32)>,
        hotkey: Option<HideHotkey>,
        /// 앞 앱 바뀜 → 완료 확인(스펙 6.3 "완료 확인" ③).
        app_switch: Option<AppSwitchWatch>,
        hotkey_ok: bool,
        /// 펫 숨기기(⌥⌘P, 메뉴). 방해 금지와 따로다.
        hidden: bool,
        login: LoginState,
        agents: Vec<AgentRow>,
        update: Option<UpdateInfo>,
        update_enabled: Arc<AtomicBool>,
        next_menu: u64,
        next_config: u64,
        next_agents: u64,
        /// 이벤트 루프를 깨우는 타이머. 만들지 못하면 winit `WaitUntil`을 쓴다.
        timer: Option<WakeTimer>,
    }

    /// 인자 없이 실행했을 때: 메뉴바 앱. 메뉴 `종료`로 끝나면 소켓 파일을 지운다.
    pub fn run() -> ExitCode {
        let mut steps = startup_order().iter();
        let mut step = |want: Step| debug_assert_eq!(steps.next(), Some(&want));

        step(Step::EventLoop);
        // winit 기본값(Regular 정책, activateIgnoringOtherApps, 기본 메뉴)은 시작할 때 포커스를 뺏으므로 끈다.
        let event_loop = match EventLoop::<UserEvent>::with_user_event()
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_activate_ignoring_other_apps(false)
            .with_default_menu(false)
            .build()
        {
            Ok(el) => el,
            Err(e) => {
                eprintln!("{APP_NAME}: event loop: {e}");
                return ExitCode::FAILURE;
            }
        };

        step(Step::LoadConfig);
        let config_path = paths::config_path();
        let mut config_mtime = None;
        let (cfg, config_error) = match reload_if_changed(&config_path, &mut config_mtime) {
            None => (AppConfig::default(), false),
            Some(Ok(cfg)) => (cfg, false),
            Some(Err(e)) => {
                eprintln!("{APP_NAME}: {e}; using defaults");
                (AppConfig::default(), true)
            }
        };

        step(Step::StartEngine);
        let data = paths::data_dir();
        let engine = Engine::new(
            EngineConfig::new(data.clone(), APP_NAME.to_string(), cfg.clone()),
            all_connectors(),
        )
        .with_gui_app(gui_app);
        // 에이전트 프로세스 생존 확인과 세션 열림 감시(첫 프롬프트 전 펫).
        let engine = crate::platform::macos::sessions::with_session_watch(engine);
        let (engine, duplicate) = match pet_engine::start_with(engine) {
            Ok(h) => {
                eprintln!("{APP_NAME}: listening on {}", h.socket_path().display());
                (Some(h), false)
            }
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => (None, true),
            Err(e) => {
                eprintln!(
                    "{APP_NAME}: cannot listen on {}: {e}",
                    pet_ipc::socket_path(&data).display()
                );
                return ExitCode::FAILURE;
            }
        };

        let proxy = event_loop.create_proxy();
        if let Some(h) = &engine {
            // snapshot은 채널로 받아 이벤트 루프에 넘긴다(메인 스레드가 엔진 잠금을 잡지 않는다).
            let snapshots = h.engine().subscribe();
            let proxy = proxy.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("{APP_NAME}-snapshots"))
                .spawn(move || {
                    for snap in snapshots {
                        if proxy.send_event(UserEvent::Snapshot(snap)).is_err() {
                            return;
                        }
                    }
                });
            if let Err(e) = spawned {
                eprintln!("{APP_NAME}: snapshot thread: {e}");
            }
        }

        let exe = paths::current_exe();
        let home = paths::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let now = now_ms();
        let mut app = App {
            proxy,
            lang: Lang::system(),
            place: launch_place(&exe, &home),
            agents: agent_rows(&home, &exe),
            exe,
            home,
            assets: assets_dir(),
            config_path,
            config_mtime,
            config_error,
            update_enabled: Arc::new(AtomicBool::new(cfg.update_check)),
            cfg,
            engine,
            duplicate,
            snap: Snapshot::default(),
            menubar: None,
            menubar_title: String::new(),
            view: None,
            shown_hidden: None,
            shown_tags: None,
            shown_sizes: None,
            hotkey: None,
            app_switch: None,
            hotkey_ok: true,
            hidden: false,
            login: LoginState::Off,
            update: None,
            next_menu: now,
            next_config: now + settings_watch::CHECK_MS,
            next_agents: now + AGENTS_REFRESH_MS,
            timer: MainThreadMarker::new().and_then(WakeTimer::new),
        };
        let result = event_loop.run_app(&mut app);
        app.shutdown();
        match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{APP_NAME}: {e}");
                ExitCode::FAILURE
            }
        }
    }

    impl App {
        /// `StartCause::Init`: 메뉴바부터 나머지 단계.
        fn init(&mut self, el: &ActiveEventLoop) {
            if self.duplicate {
                let (title, body) = duplicate_launch_message(self.lang);
                eprintln!("{APP_NAME}: {title}");
                alert::inform(&title, &body);
                el.exit();
                return;
            }
            for &step in startup_order().iter().skip_while(|&&s| s != Step::MenuBar) {
                match step {
                    Step::MenuBar => self.start_menubar(),
                    Step::Overlay => self.start_overlay(),
                    Step::FirstRun => self.first_run(),
                    Step::Hotkey => self.start_hotkey(),
                    Step::LoginItem => self.login = MainAppLogin.state(),
                    Step::UpdateSchedule => self.schedule_updates(),
                    Step::EventLoop | Step::LoadConfig | Step::StartEngine => {}
                }
            }
            if let (Some(mtm), Some(h)) = (MainThreadMarker::new(), &self.engine) {
                self.app_switch = Some(ack_on_app_switch(mtm, h.engine()));
            }
            self.refresh_menu(now_ms());
        }

        fn start_menubar(&mut self) {
            let dot_colors = pet_render::load_pack(&self.assets.join("pets").join(&self.cfg.pet))
                .map(|pack| {
                    // 이름표 점과 같은 본체 색(`BODY_SHADE`).
                    (0..pack.agent_palettes.len())
                        .filter_map(|i| pack.body_color(i as u8))
                        .collect()
                })
                .unwrap_or_default();
            let icon = self.assets.join("icons/menubar-template@2x.png");
            let title = menubar_title(&self.snap);
            let model = self.menu_model(now_ms());
            match MenuBar::new(&icon, &title, model, dot_colors) {
                Ok(bar) => {
                    let proxy = self.proxy.clone();
                    MenuBar::set_handler(move |id| {
                        let _ = proxy.send_event(UserEvent::Menu(id));
                    });
                    let proxy = self.proxy.clone();
                    bar.set_open_handler(move || {
                        let _ = proxy.send_event(UserEvent::MenuOpened);
                    });
                    let proxy = self.proxy.clone();
                    bar.set_close_handler(move || {
                        let _ = proxy.send_event(UserEvent::MenuClosed);
                    });
                    self.menubar = Some(bar);
                    self.menubar_title = title;
                }
                Err(e) => eprintln!("{APP_NAME}: menu bar: {e}"),
            }
        }

        fn start_overlay(&mut self) {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let pet = overlay_pet(&self.assets, &self.cfg.pet);
            match OverlayView::new(mtm, self.proxy.clone(), &self.assets, pet, self.lang) {
                Ok(mut view) => {
                    view.update(&self.snap, now_ms());
                    self.view = Some(view);
                    self.shown_hidden = None;
                    self.shown_tags = None;
                    self.shown_sizes = None;
                    self.apply_view(now_ms());
                }
                Err(e) => eprintln!(
                    "{APP_NAME}: overlay ({}, pet {pet}): {e}",
                    self.assets.display(),
                ),
            }
        }

        /// 첫 실행·위치 이동 처리(Task 9). 응용 프로그램 폴더 밖이면 hook과 로그인 항목을 건드리지 않는다.
        fn first_run(&mut self) {
            let stale = if self.place.can_connect() {
                stale_agents(&self.home, &self.exe)
            } else {
                Vec::new()
            };
            // 설정 파일이 틀리면 첫 실행으로 보지 않는다(알림, 로그인 항목, 설정 저장 없음).
            let plan = startup_plan(
                &self.place,
                &self.cfg,
                self.config_error,
                &self.agents,
                &stale,
                &self.home,
            );
            if plan == Onboarding::MoveToApplications && !inside_app_bundle(&self.exe) {
                // `.app` 밖의 실행 파일(개발 빌드)은 옮길 번들이 없다: 알림창 대신 한 줄만 남긴다.
                eprintln!(
                    "{APP_NAME}: not running from /Applications ({}); agents are not connected",
                    self.exe.display()
                );
                return;
            }
            let out = present(&plan, &self.agents, &self.exe, &self.home, self.lang);
            for (id, e) in &out.errors {
                eprintln!("{APP_NAME}: connect {id}: {e}");
            }
            if out.mark_onboarded {
                self.cfg.onboarded = true;
                self.save_config();
            }
            if out.turn_on_login && self.place.can_connect() {
                match turn_on_first_run(&MainAppLogin, true) {
                    Ok(state) => self.login = state,
                    Err(e) => eprintln!("{APP_NAME}: login item: {e}"),
                }
            }
            self.agents = agent_rows(&self.home, &self.exe);
        }

        fn start_hotkey(&mut self) {
            match HideHotkey::register() {
                Ok(hotkey) => {
                    let proxy = self.proxy.clone();
                    hotkey.set_handler(move || {
                        let _ = proxy.send_event(UserEvent::Hotkey);
                    });
                    self.hotkey = Some(hotkey);
                    self.hotkey_ok = true;
                }
                Err(e) => {
                    eprintln!("{APP_NAME}: hotkey ⌥⌘P: {e}");
                    self.hotkey_ok = false;
                }
            }
        }

        fn schedule_updates(&mut self) {
            let enabled = self.update_enabled.clone();
            let proxy = self.proxy.clone();
            let spawned = spawn_checker(
                move || enabled.load(Ordering::Relaxed),
                || check_now(REPO, env!("CARGO_PKG_VERSION")),
                move |info| {
                    let _ = proxy.send_event(UserEvent::Update(info));
                },
            );
            if let Err(e) = spawned {
                eprintln!("{APP_NAME}: update thread: {e}");
            }
        }

        fn ui_state(&self) -> UiState {
            UiState {
                can_connect: self.place.can_connect(),
                hidden: self.hidden,
                login: self.login,
                config_error: self.config_error,
                hotkey_ok: self.hotkey_ok,
            }
        }

        fn menu_model(&self, now: u64) -> crate::ui::menu_model::MenuModel {
            build_menu(
                &self.snap,
                &self.cfg,
                &self.ui_state(),
                &self.agents,
                self.update.as_ref(),
                now,
                self.lang,
            )
        }

        fn refresh_menu(&mut self, now: u64) {
            let model = self.menu_model(now);
            let title = menubar_title(&self.snap);
            let Some(bar) = &mut self.menubar else {
                return;
            };
            if *bar.model() == model && title == self.menubar_title && !bar.needs_flush() {
                return;
            }
            if let Err(e) = bar.update(&title, model) {
                eprintln!("{APP_NAME}: menu: {e}");
            }
            self.menubar_title = title;
        }

        /// 숨김(⌥⌘P·방해 금지), 이름표, 펫·글자 크기를 오버레이에 준다. 바뀐 때만 준다.
        fn apply_view(&mut self, now: u64) {
            let Some(view) = &mut self.view else {
                return;
            };
            let hidden = pets_hidden(self.hidden, &self.cfg, now);
            if self.shown_hidden != Some(hidden) {
                view.set_hidden(hidden);
                self.shown_hidden = Some(hidden);
            }
            if self.shown_tags != Some(self.cfg.name_tags) {
                view.set_name_tags(self.cfg.name_tags);
                self.shown_tags = Some(self.cfg.name_tags);
            }
            let sizes = (self.cfg.pet_size.scale(), self.cfg.text_size.scale());
            if self.shown_sizes != Some(sizes) {
                view.set_sizes(sizes.0, sizes.1, now);
                self.shown_sizes = Some(sizes);
            }
        }

        /// 설정이 바뀐 뒤: 엔진, 새 버전 확인, 오버레이에 반영한다.
        fn apply_config(&mut self, now: u64, old_pet: &str) {
            if let Some(h) = &self.engine {
                h.engine().set_app_config(self.cfg.clone());
            }
            self.update_enabled
                .store(self.cfg.update_check, Ordering::Relaxed);
            if self.cfg.pet != old_pet && self.view.is_some() {
                // 펫 종류가 바뀌면 오버레이를 새 펫 팩으로 다시 만든다.
                self.view = None;
                self.start_overlay();
            }
            self.apply_view(now);
            self.refresh_menu(now);
        }

        /// 지금 설정을 저장한다. 우리가 쓴 수정 시각은 다시 읽지 않는다.
        fn save_config(&mut self) {
            match save_config(&self.config_path, &self.cfg) {
                Ok(()) => {
                    self.config_error = false;
                    self.config_mtime = std::fs::metadata(&self.config_path)
                        .and_then(|m| m.modified())
                        .ok();
                }
                Err(e) => eprintln!("{APP_NAME}: save {}: {e}", self.config_path.display()),
            }
        }

        fn reload_config(&mut self, now: u64) {
            let Some(result) = reload_if_changed(&self.config_path, &mut self.config_mtime) else {
                return;
            };
            let old_pet = self.cfg.pet.clone();
            match result {
                Ok(cfg) => {
                    self.cfg = cfg;
                    self.config_error = false;
                }
                Err(e) => {
                    eprintln!("{APP_NAME}: {e}; using defaults");
                    self.cfg = AppConfig::default();
                    self.config_error = true;
                }
            }
            self.apply_config(now, &old_pet);
        }

        /// 1초마다: 방해 금지 만료, 설정 파일(2초), 연결 상태(메뉴가 열려 있을 때 5초), 메뉴.
        fn housekeeping(&mut self, now: u64) {
            if expire_dnd(&mut self.cfg, now) {
                self.save_config();
            }
            if now >= self.next_config {
                self.next_config = now + settings_watch::CHECK_MS;
                self.reload_config(now);
            }
            if now >= self.next_agents && self.menubar.as_ref().is_some_and(MenuBar::is_open) {
                self.refresh_agents(now);
            }
            self.apply_view(now);
            self.refresh_menu(now);
        }

        /// 연결 상태와 로그인 항목 상태를 다시 읽는다.
        fn refresh_agents(&mut self, now: u64) {
            self.next_agents = now + AGENTS_REFRESH_MS;
            self.agents = agent_rows(&self.home, &self.exe);
            self.login = MainAppLogin.state();
        }

        fn on_menu(&mut self, el: &ActiveEventLoop, id: MenuId) {
            let now = now_ms();
            let old_pet = self.cfg.pet.clone();
            match id {
                MenuId::PetType(pet) => {
                    if pet != self.cfg.pet {
                        self.cfg.pet = pet;
                        self.save_config();
                    }
                }
                MenuId::PetSize(size) => {
                    if size != self.cfg.pet_size {
                        self.cfg.pet_size = size;
                        self.save_config();
                    }
                }
                MenuId::TextSize(size) => {
                    if size != self.cfg.text_size {
                        self.cfg.text_size = size;
                        self.save_config();
                    }
                }
                MenuId::ConnectAgent(agent) => self.toggle_agent(agent),
                MenuId::DisconnectAll => self.disconnect_all(),
                MenuId::HidePets => self.hidden = !self.hidden,
                MenuId::Dnd30 => {
                    toggle_dnd(&mut self.cfg, now);
                    self.save_config();
                }
                MenuId::NameTags => {
                    self.cfg.name_tags = !self.cfg.name_tags;
                    self.save_config();
                }
                MenuId::ConflictWarnings => {
                    self.cfg.conflict_warnings = !self.cfg.conflict_warnings;
                    self.save_config();
                }
                MenuId::LoginItem => {
                    // 응용 프로그램 폴더 밖(dmg, 개발 빌드)에서는 로그인 항목을 등록하지 않는다.
                    if self.place.can_connect() {
                        match toggle(&MainAppLogin) {
                            Ok(state) => self.login = state,
                            Err(e) => {
                                eprintln!("{APP_NAME}: login item: {e}");
                                self.login = MainAppLogin.state();
                            }
                        }
                    }
                }
                MenuId::OpenSettings => self.open_settings(),
                MenuId::OpenUpdate => self.open_update(),
                MenuId::Quit => {
                    el.exit();
                    return;
                }
            }
            self.apply_config(now, &old_pet);
            // 동작이 아무것도 바꾸지 못했으면(로그인 항목 실패, 이미 고른 펫) 모델이 그대로라 `refresh_menu`가
            // 메뉴를 건드리지 않는다. muda가 뒤집은 체크를 모델 값으로 되돌린다.
            if let Some(bar) = &self.menubar {
                bar.resync_checks();
            }
        }

        /// 연결된 에이전트는 연결 해제, 아니면 연결한다. 응용 프로그램 폴더 밖이면 아무것도 하지 않는다.
        fn toggle_agent(&mut self, agent: pet_core::event::AgentId) {
            if !self.place.can_connect() {
                return;
            }
            let Some(row) = self.agents.iter().find(|r| r.id == agent).cloned() else {
                return;
            };
            let result = if row.installed {
                all_connectors()
                    .into_iter()
                    .find(|c| c.id() == agent)
                    .map_or(Ok(()), |c| c.uninstall(&self.home))
                    .map(|()| false)
            } else {
                connect(agent, &self.exe, &self.home)
            };
            match result {
                Ok(true) => {
                    if let Some(note) = agent_note(agent, self.lang) {
                        let title = fill(
                            tr(Msg::ConnectedNoteTitle, self.lang),
                            &[("agent", row.name)],
                        );
                        alert::inform(&title, note);
                    }
                }
                Ok(false) => {}
                Err(e) => {
                    let msg = if row.installed {
                        Msg::DisconnectFailedTitle
                    } else {
                        Msg::ConnectFailedTitle
                    };
                    let title = fill(tr(msg, self.lang), &[("agent", row.name)]);
                    alert::inform(&title, &e.to_string());
                }
            }
            self.agents = agent_rows(&self.home, &self.exe);
        }

        /// "모든 연결 해제": 모든 에이전트의 hook을 지우고 로그인 항목도 끈다.
        fn disconnect_all(&mut self) {
            if !self.place.can_connect() {
                return;
            }
            for (id, e) in disconnect_all(&self.home) {
                eprintln!("{APP_NAME}: disconnect {id}: {e}");
                let name = self
                    .agents
                    .iter()
                    .find(|r| r.id == id)
                    .map_or(id.as_str(), |r| r.name);
                let title = fill(
                    tr(Msg::DisconnectFailedTitle, self.lang),
                    &[("agent", name)],
                );
                alert::inform(&title, &e.to_string());
            }
            if MainAppLogin.state() != LoginState::Off
                && let Err(e) = MainAppLogin.set(false)
            {
                eprintln!("{APP_NAME}: login item: {e}");
            }
            self.login = MainAppLogin.state();
            self.agents = agent_rows(&self.home, &self.exe);
        }

        /// "설정…": `config.toml`을 기본 텍스트 편집기로 연다. 없으면 지금 값으로 먼저 만든다.
        fn open_settings(&mut self) {
            if !self.config_path.exists() {
                self.save_config();
            }
            open_detached(&["-t".as_ref(), self.config_path.as_os_str()]);
        }

        /// "새 버전 있음": 바꾸는 방법을 먼저 알리고 다운로드 페이지를 연다.
        fn open_update(&mut self) {
            let Some(info) = self.update.clone() else {
                return;
            };
            let buttons = [
                tr(Msg::ContinueButton, self.lang),
                tr(Msg::LaterButton, self.lang),
            ];
            let pick = alert::ask(
                tr(Msg::UpdateStepsTitle, self.lang),
                tr(Msg::UpdateStepsBody, self.lang),
                &buttons,
            );
            if pick == 0 {
                // API가 준 주소는 이 저장소의 릴리스 페이지일 때만 연다.
                let url = download_page(&info.url, REPO);
                if url != info.url {
                    eprintln!("{APP_NAME}: unexpected release URL {:?}", info.url);
                }
                open_detached(&[url.as_ref()]);
            }
        }

        fn shutdown(&mut self) {
            self.hotkey = None;
            self.app_switch = None;
            self.view = None;
            self.menubar = None;
            // 소켓 서버와 엔진 스레드를 멈추고 소켓 파일을 지운다.
            if let Some(h) = self.engine.take() {
                h.shutdown();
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

        fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
            match event {
                UserEvent::Snapshot(snap) => {
                    if let Some(view) = &mut self.view {
                        view.update(&snap, now_ms());
                    }
                    self.snap = snap;
                    self.refresh_menu(now_ms());
                }
                UserEvent::Overlay(OverlayEvent::Click { x_pt, y_pt }) => {
                    if let Some(view) = &mut self.view {
                        // 창 가져오기는 작업 스레드가 한다(기다리지 않는다).
                        let clicked = view.on_click(x_pt, y_pt);
                        // 완료 확인 ①: 누른 펫의 확인 안 된 완료를 내린다.
                        if let (Some(key), Some(h)) =
                            (view.click_ack(clicked.as_ref()), &self.engine)
                        {
                            h.engine().acknowledge(&key);
                        }
                    }
                }
                UserEvent::Menu(id) => self.on_menu(el, id),
                UserEvent::MenuOpened => {
                    let now = now_ms();
                    self.refresh_agents(now);
                    self.refresh_menu(now);
                }
                UserEvent::MenuClosed => self.refresh_menu(now_ms()),
                UserEvent::Hotkey => {
                    self.hidden = !self.hidden;
                    let now = now_ms();
                    self.apply_view(now);
                    self.refresh_menu(now);
                }
                UserEvent::Update(info) => {
                    self.update = Some(info);
                    self.refresh_menu(now_ms());
                }
            }
        }

        fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, _event: WindowEvent) {}

        fn about_to_wait(&mut self, el: &ActiveEventLoop) {
            let now = now_ms();
            if now >= self.next_menu {
                self.next_menu = now + MENU_REFRESH_MS;
                self.housekeeping(now);
            }
            // 오버레이는 펫이 없거나 숨김이면 None(프레임 타이머 정지). 메뉴 갱신(1초)은 늦어도 되는 일이라
            // 펫이 그려지는 동안은 프레임에 같이 하고, 아니면 1초마다 깨운다.
            let wake = self
                .view
                .as_mut()
                .and_then(|v| v.tick(now))
                .unwrap_or_default()
                .merge(Wake::lazy(self.next_menu));
            let at = wake.at().unwrap_or(self.next_menu);
            // winit의 `WaitUntil` 타이머 대신 우리 타이머로 깨운다(`WakeTimer` 설명).
            el.set_control_flow(ControlFlow::Wait);
            match &mut self.timer {
                Some(timer) => timer.set(Some(at), now),
                None => el.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_millis(at.saturating_sub(now)),
                )),
            }
        }
    }

    /// 에이전트 연결 메뉴의 행. 연결부의 감지·설치 여부를 읽기만 한다.
    fn agent_rows(home: &Path, exe: &Path) -> Vec<AgentRow> {
        all_connectors()
            .iter()
            .map(|c| AgentRow {
                id: c.id(),
                name: c.display_name(),
                detected: c.detect(home),
                installed: c.is_installed(home, exe),
                capability: c.capability(),
                has_note: c.post_install_note().is_some(),
            })
            .collect()
    }

    /// `/usr/bin/open <args>`를 셸 없이 실행하고 기다리지 않는다(끝나면 도우미 스레드가 거둔다).
    fn open_detached(args: &[&std::ffi::OsStr]) {
        match std::process::Command::new("/usr/bin/open")
            .args(args)
            .spawn()
        {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(e) => eprintln!("{APP_NAME}: open: {e}"),
        }
    }
}
