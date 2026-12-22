//! 앱 조립 (계획 4 Task 11).
//!
//! 시작 순서([`startup_order`]): 이벤트 루프(accessory, 앱 활성화 없음, 기본 메뉴 없음) → 설정 읽기 →
//! 엔진 시작(소켓 서버가 이때부터 hook에 답한다) → `StartCause::Init`에서 메뉴바 → 오버레이 → 첫 `about_to_wait`
//! 뒤에 첫 실행 처리(알림창) → 단축키 → 로그인 항목 상태 → 새 버전 확인 예약([`after_first_wait`]). 엔진은 알림창보다 먼저 돌아서
//! 첫 실행 알림창이 떠 있는 동안에도 hook은 기다리지 않는다.
//!
//! 메인 스레드는 엔진 잠금을 오래 잡지 않는다: snapshot은 구독 채널을 도우미 스레드가 받아
//! `EventLoopProxy`로 넘긴다. 펫 클릭은 `OverlayView`가 창 가져오기 작업 스레드(Task 7a)에 맡긴다.

use std::path::{Path, PathBuf};

use pet_engine::AppConfig;

use crate::brand::APP_NAME;
use crate::l10n::{Lang, Msg, fill, tr};
use crate::ui::settings_model::{is_builtin_pet, is_pet_id};

/// 에셋 폴더를 덮어쓰는 환경 변수.
pub const ASSETS_DIR_ENV: &str = "BUSYPETS_ASSETS_DIR";

/// 화면 확인용: 시작하자마자 설정 창을 연다. 값은 탭(`general`, `agents`, `advanced`)이고, `advanced`면
/// Building 패턴 칸에 키 입력을 준다. 메뉴바 아이콘을 누르는 전역 마우스 이벤트 없이 창을 찍기 위해 둔다.
/// 디버그 빌드에서만 읽는다(릴리스 앱은 이 변수를 보지 않는다).
pub const OPEN_SETTINGS_ENV: &str = "BUSYPETS_OPEN_SETTINGS";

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

/// 시작 순서. 앞 셋은 이벤트 루프가 돌기 전에, 메뉴바·오버레이는 `StartCause::Init`에서, 나머지
/// ([`after_first_wait`])는 이벤트 루프가 처음 기다리기 시작한 뒤에 한다.
pub fn startup_order() -> &'static [Step] {
    &STARTUP
}

/// 이벤트 루프가 처음 기다리기 시작한 뒤(첫 `about_to_wait` 다음)에 하는 단계: 첫 실행 처리(알림창)부터 끝까지.
///
/// winit 0.30(macOS)은 `StartCause::Init`을 부르기 직전에 자기 깨우기 타이머를 "바로, 100ns마다"로 켜고 첫
/// `about_to_wait` 뒤에야 끈다. `Init` 안에서 모달 알림창을 띄우면 그 타이머가 모달 런루프에서 쉬지 않고 울려 CPU가
/// 90% 가까이 된다(계획 4 Task 12). 그래서 알림창을 띄울 수 있는 단계는 첫 `about_to_wait`가 끝난 뒤에 한다.
pub fn after_first_wait() -> &'static [Step] {
    let at = STARTUP
        .iter()
        .position(|&s| s == Step::FirstRun)
        .unwrap_or(STARTUP.len());
    &STARTUP[at..]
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

/// 오버레이에 쓸 펫 팩 폴더: 설정의 `pet`이 내장 펫(`assets/pets/<pet>/pet.toml`)이면 그것, 아니면 사용자 펫
/// 폴더(`user_pets` = `<데이터 폴더>/pets`)의 `<pet>/`이 읽히는 팩이면 그것(내장 펫과 id가 같으면 내장 펫이
/// 이긴다). 없거나 읽지 못하거나 이름이 경로 성분 하나가 아니면 [`DEFAULT_PET`](한 줄 남긴다).
pub fn overlay_pet(assets: &Path, user_pets: &Path, pet: &str) -> PathBuf {
    let builtin = |id: &str| assets.join("pets").join(id);
    if is_pet_id(pet) {
        if builtin(pet).join("pet.toml").is_file() {
            return builtin(pet);
        }
        let user = user_pets.join(pet);
        if !is_builtin_pet(pet) && pet_render::load_pack(&user).is_ok() {
            return user;
        }
    }
    eprintln!("{APP_NAME}: unknown pet {pet:?}; using {DEFAULT_PET}");
    builtin(DEFAULT_PET)
}

/// 메뉴바 세션 점 색: 오버레이에 쓰는 펫([`overlay_pet`]) 팩의 에이전트 색마다 본체 색(이름표 점과 같은
/// `BODY_SHADE`). 팩을 읽지 못하면 빈 목록(점은 기본 색).
pub fn menu_dot_colors(assets: &Path, user_pets: &Path, pet: &str) -> Vec<u32> {
    pet_render::load_pack(&overlay_pet(assets, user_pets, pet))
        .map(|pack| {
            (0..pack.agent_palettes.len())
                .filter_map(|i| pack.body_color(i as u8))
                .collect()
        })
        .unwrap_or_default()
}

/// 엔진이 쓰는 설정 값(`conflict_warnings`, `ignore`, `build_patterns`)이 바뀌었는가. 바뀐 때만 엔진에
/// 다시 넣는다(무시 목록 glob을 다시 만들고 충돌을 다시 계산하므로 메뉴 동작마다 하지 않는다).
pub fn engine_config_changed(old: &AppConfig, new: &AppConfig) -> bool {
    old.conflict_warnings != new.conflict_warnings
        || old.ignore != new.ignore
        || old.build_patterns != new.build_patterns
}

/// 설정 파일이 틀렸을 때 쓰는 값: 기본값이되 `onboarded`는 지킨다. 시작할 때(`last` None) 틀렸으면
/// 파일이 있었으므로 첫 실행이 아니다(`first_run`도 그렇게 본다). 그러지 않으면 틀린 동안 설정을 하나만
/// 바꿔도 `onboarded = false`가 저장되어 다음 실행에 첫 실행 알림창이 다시 뜬다.
pub fn broken_config_fallback(last: Option<&AppConfig>) -> AppConfig {
    AppConfig {
        onboarded: last.is_none_or(|c| c.onboarded),
        ..AppConfig::default()
    }
}

#[cfg(target_os = "macos")]
pub use macos::run;

#[cfg(target_os = "macos")]
mod macos {
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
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

    use super::{
        OPEN_SETTINGS_ENV, Step, after_first_wait, assets_dir, broken_config_fallback,
        duplicate_launch_message, engine_config_changed, menu_dot_colors, overlay_pet,
        startup_order,
    };
    use crate::attention::{Chime, ChimeWatch, jump_target};
    use crate::brand::{APP_NAME, REPO};
    use crate::hotkey::{HotkeyAction, Hotkeys, dnd_active, expire_dnd, pets_hidden, toggle_dnd};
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
    use crate::platform::macos::settings_window::SettingsWindow;
    use crate::platform::macos::sound;
    use crate::settings_watch::{self, reload_if_changed};
    use crate::ui::menu_model::{
        AgentRow, LoginState, MenuId, UiState, UpdateInfo, build_menu, menubar_title,
    };
    use crate::ui::menubar::MenuBar;
    use crate::ui::overlay_view::{OverlayView, Wake};
    use crate::ui::settings_model::{
        Applied, ListErrors, ListField, SettingsAction, SettingsUi, SettingsView, UserPet,
        apply as apply_settings, settings_view, user_pets,
    };
    use crate::update::{
        CheckContext, CheckReport, FIRST_CHECK_DELAY_MS, check_and_prepare, debug_auto_install,
        debug_manifest_override, download_page, install, spawn_checker,
    };

    /// 메뉴(경과 시간, 방해 금지 남은 시간)와 방해 금지 만료를 보는 간격.
    const MENU_REFRESH_MS: u64 = 1_000;

    enum UserEvent {
        Overlay(OverlayEvent),
        Snapshot(Snapshot),
        Menu(MenuId),
        /// 설정 창의 조작.
        Settings(SettingsAction),
        /// 메뉴가 열렸다.
        MenuOpened,
        /// 메뉴가 닫혔다. 열려 있는 동안 미룬 구조 변경을 넣는다.
        MenuClosed,
        Hotkey(HotkeyAction),
        Update(CheckReport),
        /// 시작의 남은 단계([`after_first_wait`]). 첫 `about_to_wait`가 보낸다.
        Startup,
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
        /// 오버레이에 준 (이름표, 이름표 브랜치).
        shown_tags: Option<(bool, bool)>,
        /// 오버레이에 마지막으로 준 (펫 배율, 글자 배율).
        shown_sizes: Option<(u32, u32)>,
        hotkeys: Option<Hotkeys>,
        /// 새 승인 대기·완료 → 소리(설정 `sounds`).
        chimes: ChimeWatch,
        /// 앞 앱 바뀜 → 완료 확인(스펙 6.3 "완료 확인" ③).
        app_switch: Option<AppSwitchWatch>,
        /// 펫 숨기기(⌥⌘P, 메뉴). 방해 금지와 따로다.
        hidden: bool,
        /// 로그인 항목 상태. 설정 창에만 보이므로 창을 열 때와 탭을 바꿀 때 읽는다(`SMAppService` XPC라
        /// 무겁다, 계획 4 Task 12 CPU 측정).
        login: LoginState,
        /// 연결 상태. 로그인 항목과 같이 설정 창을 열 때와 탭을 바꿀 때 읽는다.
        agents: Vec<AgentRow>,
        /// 설정 창. 처음 열 때 만들고 닫아도 다시 쓴다.
        settings: Option<SettingsWindow>,
        /// 설정 창 목록 칸의 저장하지 못한 글의 오류.
        list_errors: ListErrors,
        /// 사용자 펫 폴더의 팩. 설정 창을 열 때와 탭을 바꿀 때, 설정이 바뀔 때 읽는다(감시하지 않는다).
        user_pets: Vec<UserPet>,
        update: Option<UpdateInfo>,
        update_enabled: Arc<AtomicBool>,
        /// 확인 스레드에 "지금 확인"을 보낸다. 스레드가 없으면 None.
        update_ask: Option<mpsc::Sender<()>>,
        /// 메뉴에서 누른 확인의 결과를 기다리는 중인가.
        checking_update: bool,
        next_menu: u64,
        next_config: u64,
        /// 이벤트 루프를 깨우는 타이머. 만들지 못하면 winit `WaitUntil`을 쓴다.
        timer: Option<WakeTimer>,
        /// `Init`이 끝났고 남은 시작 단계([`after_first_wait`])를 아직 보내지 않았다.
        startup_pending: bool,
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
                (broken_config_fallback(None), true)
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
        let engine = crate::platform::macos::sessions::with_session_watch(
            engine,
            paths::home_dir().as_deref(),
        );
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

        // 자동 업데이트로 바뀐 새 앱이면 도우미에게 떴다고 알린다(계획 5 Task 4a).
        if !duplicate
            && install::confirm_started(&install::updates_dir(&data), env!("CARGO_PKG_VERSION"))
        {
            eprintln!("{APP_NAME}: updated to {}", env!("CARGO_PKG_VERSION"));
        }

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
            update_ask: None,
            checking_update: false,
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
            hotkeys: None,
            chimes: ChimeWatch::new(now_ms()),
            app_switch: None,
            hidden: false,
            login: LoginState::Off,
            settings: None,
            list_errors: ListErrors::default(),
            user_pets: Vec::new(),
            update: None,
            next_menu: now,
            next_config: now + settings_watch::CHECK_MS,
            timer: MainThreadMarker::new().and_then(WakeTimer::new),
            startup_pending: false,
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
        /// `StartCause::Init`: 메뉴바와 오버레이. 알림창을 띄울 수 있는 나머지 단계는 첫 `about_to_wait` 뒤의
        /// [`UserEvent::Startup`]에서 한다([`after_first_wait`]).
        fn init(&mut self) {
            self.startup_pending = true;
            if self.duplicate {
                return;
            }
            let rest = after_first_wait();
            for &step in startup_order()
                .iter()
                .skip_while(|&&s| s != Step::MenuBar)
                .take_while(|s| !rest.contains(s))
            {
                self.run_step(step);
            }
        }

        /// [`after_first_wait`] 단계. 이때는 winit의 깨우기 타이머가 멈춰 있어 모달 알림창이 CPU를 쓰지 않는다.
        fn finish_startup(&mut self, el: &ActiveEventLoop) {
            if self.duplicate {
                let (title, body) = duplicate_launch_message(self.lang);
                eprintln!("{APP_NAME}: {title}");
                alert::inform(&title, &body);
                el.exit();
                return;
            }
            for &step in after_first_wait() {
                self.run_step(step);
            }
            if let (Some(mtm), Some(h)) = (MainThreadMarker::new(), &self.engine) {
                self.app_switch = Some(ack_on_app_switch(mtm, h.engine()));
            }
            self.refresh_menu(now_ms());
            if cfg!(debug_assertions)
                && let Some(tab) = std::env::var_os(OPEN_SETTINGS_ENV)
            {
                self.open_settings_for_check(&tab.to_string_lossy());
            }
        }

        fn run_step(&mut self, step: Step) {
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

        /// [`OPEN_SETTINGS_ENV`]: 설정 창을 열고 그 탭을 고른 뒤 창 번호를 stderr에 남긴다.
        fn open_settings_for_check(&mut self, tab: &str) {
            self.open_settings();
            let Some(w) = &self.settings else {
                return;
            };
            match tab {
                "agents" => w.select_tab(1),
                "advanced" => {
                    w.select_tab(2);
                    w.focus_list(ListField::BuildPatterns);
                }
                _ => w.select_tab(0),
            }
            eprintln!("{APP_NAME}: settings window {}", w.window_number());
        }

        fn start_menubar(&mut self) {
            let dot_colors = menu_dot_colors(&self.assets, &paths::user_pets_dir(), &self.cfg.pet);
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
            let pet = overlay_pet(&self.assets, &paths::user_pets_dir(), &self.cfg.pet);
            match OverlayView::new(mtm, self.proxy.clone(), &self.assets, &pet) {
                Ok(mut view) => {
                    view.update(&self.snap, now_ms());
                    self.view = Some(view);
                    self.shown_hidden = None;
                    self.shown_tags = None;
                    self.shown_sizes = None;
                    self.apply_view(now_ms());
                }
                Err(e) => eprintln!(
                    "{APP_NAME}: overlay ({}, pet {}): {e}",
                    self.assets.display(),
                    pet.display(),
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
            let hotkeys = Hotkeys::register();
            let proxy = self.proxy.clone();
            hotkeys.set_handler(move |action| {
                let _ = proxy.send_event(UserEvent::Hotkey(action));
            });
            self.hotkeys = Some(hotkeys);
        }

        /// 기다리는 에이전트로 가기(⇧⌥⌘P, 메뉴): 펫 클릭처럼 창을 앞으로 가져오고 완료를 확인한다.
        fn jump_to_waiting(&mut self) {
            let Some(target) = jump_target(&self.snap) else {
                return;
            };
            if let Some(view) = &mut self.view {
                view.focus_session(target, now_ms());
            }
            if target.info.done_since_ms.is_some()
                && let Some(h) = &self.engine
            {
                h.engine().acknowledge(&target.info.key);
            }
        }

        fn schedule_updates(&mut self) {
            let enabled = self.update_enabled.clone();
            let proxy = self.proxy.clone();
            let ctx = CheckContext::for_app(self.exe.clone(), &paths::data_dir());
            // 디버그 빌드의 확인용 주소(`BUSYPETS_UPDATE_URL`)는 곧바로 확인한다.
            let delay = if debug_manifest_override().is_some() {
                2_000
            } else {
                FIRST_CHECK_DELAY_MS
            };
            let (ask, asked) = mpsc::channel();
            let spawned = spawn_checker(
                delay,
                move || enabled.load(Ordering::Relaxed),
                asked,
                move || check_and_prepare(&ctx),
                move |report| {
                    let _ = proxy.send_event(UserEvent::Update(report));
                },
            );
            match spawned {
                Ok(_) => self.update_ask = Some(ask),
                Err(e) => eprintln!("{APP_NAME}: update thread: {e}"),
            }
        }

        /// 메뉴에 단축키를 보일지. 아직 등록하기 전(시작 중)이면 될 것으로 본다.
        fn has_hotkey(&self, action: HotkeyAction) -> bool {
            self.hotkeys.as_ref().is_none_or(|h| h.has(action))
        }

        fn ui_state(&self) -> UiState {
            UiState {
                hidden: self.hidden,
                config_error: self.config_error,
                hotkey_ok: self.has_hotkey(HotkeyAction::HidePets),
                jump_hotkey_ok: self.has_hotkey(HotkeyAction::JumpWaiting),
                checking_update: self.checking_update,
            }
        }

        fn menu_model(&self, now: u64) -> crate::ui::menu_model::MenuModel {
            build_menu(
                &self.snap,
                &self.cfg,
                &self.ui_state(),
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
            let tags = (self.cfg.name_tags, self.cfg.tag_branch);
            if self.shown_tags != Some(tags) {
                view.set_name_tags(tags.0);
                view.set_tag_branch(tags.1, now);
                self.shown_tags = Some(tags);
            }
            let sizes = (self.cfg.pet_size.scale(), self.cfg.text_size.scale());
            if self.shown_sizes != Some(sizes) {
                view.set_sizes(sizes.0, sizes.1, now);
                self.shown_sizes = Some(sizes);
            }
        }

        /// 설정이 바뀐 뒤: 엔진(엔진이 쓰는 값이 바뀐 때만), 새 버전 확인, 오버레이, 메뉴 점 색에 반영한다.
        fn apply_config(&mut self, now: u64, old: &AppConfig) {
            if let Some(h) = &self.engine
                && engine_config_changed(old, &self.cfg)
            {
                h.engine().set_app_config(self.cfg.clone());
            }
            self.update_enabled
                .store(self.cfg.update_check, Ordering::Relaxed);
            if self.cfg.pet != old.pet {
                // 펫 종류가 바뀌면 오버레이를 새 펫 팩으로 다시 만들고 메뉴 점도 새 팩 색으로 바꾼다.
                if self.view.is_some() {
                    self.view = None;
                    self.start_overlay();
                }
                if let Some(bar) = &mut self.menubar {
                    bar.set_dot_colors(&menu_dot_colors(
                        &self.assets,
                        &paths::user_pets_dir(),
                        &self.cfg.pet,
                    ));
                }
            }
            self.user_pets = user_pets(&paths::user_pets_dir());
            self.apply_view(now);
            self.refresh_menu(now);
            self.refresh_settings();
        }

        fn settings_view(&self) -> SettingsView {
            settings_view(
                &self.cfg,
                &SettingsUi {
                    can_connect: self.place.can_connect(),
                    login: self.login,
                    list_errors: self.list_errors.clone(),
                    user_pets: self.user_pets.clone(),
                },
                &self.agents,
                self.lang,
            )
        }

        /// 설정 창이 떠 있으면 값을 다시 채운다(저장, 손으로 고친 파일, 연결 상태).
        fn refresh_settings(&self) {
            if let Some(w) = self.settings.as_ref().filter(|w| w.is_visible()) {
                w.update(&self.settings_view());
            }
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
            let old = self.cfg.clone();
            match result {
                Ok(cfg) => {
                    self.cfg = cfg;
                    self.config_error = false;
                }
                Err(e) => {
                    eprintln!("{APP_NAME}: {e}; using defaults");
                    self.cfg = broken_config_fallback(Some(&old));
                    self.config_error = true;
                }
            }
            self.list_errors.config_changed(&old, &self.cfg);
            self.apply_config(now, &old);
        }

        /// 1초마다: 방해 금지 만료, 설정 파일(2초), 메뉴.
        fn housekeeping(&mut self, now: u64) {
            if expire_dnd(&mut self.cfg, now) {
                self.save_config();
            }
            if now >= self.next_config {
                self.next_config = now + settings_watch::CHECK_MS;
                self.reload_config(now);
            }
            self.apply_view(now);
            self.refresh_menu(now);
        }

        /// 연결 상태와 로그인 항목 상태를 다시 읽는다.
        fn refresh_agents(&mut self) {
            self.agents = agent_rows(&self.home, &self.exe);
            self.login = MainAppLogin.state();
        }

        fn on_menu(&mut self, el: &ActiveEventLoop, id: MenuId) {
            let now = now_ms();
            let old = self.cfg.clone();
            match id {
                MenuId::JumpWaiting => self.jump_to_waiting(),
                MenuId::HidePets => self.hidden = !self.hidden,
                MenuId::Dnd30 => {
                    toggle_dnd(&mut self.cfg, now);
                    self.save_config();
                }
                MenuId::OpenSettings => self.open_settings(),
                MenuId::OpenUpdate => self.open_update(),
                MenuId::CheckUpdate => {
                    self.checking_update = self
                        .update_ask
                        .as_ref()
                        .is_some_and(|ask| ask.send(()).is_ok());
                }
                MenuId::InstallUpdate => {
                    if self.install_update(el) {
                        return;
                    }
                }
                MenuId::Quit => {
                    el.exit();
                    return;
                }
            }
            self.apply_config(now, &old);
            // 동작이 아무것도 바꾸지 못했으면 모델이 그대로라 `refresh_menu`가 메뉴를 건드리지 않는다.
            // muda가 뒤집은 체크를 모델 값으로 되돌린다.
            if let Some(bar) = &self.menubar {
                bar.resync_checks();
            }
        }

        /// 설정 창의 조작. 설정 값은 `apply_settings`가 정하고 여기서 저장·반영한다(메뉴 동작과 같은 길).
        fn on_settings(&mut self, action: SettingsAction) {
            let now = now_ms();
            let old = self.cfg.clone();
            let applied = apply_settings(&self.cfg, &action);
            // 틀린 목록은 저장하지 않고 앞 값을 둔다. 고치던 글은 창에 그대로 남고 오류는 화면 값으로 간다.
            self.list_errors.record(&action, &applied);
            match applied {
                Applied::Config(cfg) => {
                    self.cfg = cfg;
                    self.save_config();
                    // 켜는 순간 어떤 소리인지 들려준다.
                    if action == SettingsAction::Sounds(true) {
                        sound::play(Chime::Waiting);
                    }
                }
                Applied::Unchanged | Applied::Invalid(..) => {}
                Applied::External => match action {
                    SettingsAction::LoginItem(on) => self.set_login_item(on),
                    SettingsAction::ToggleAgent(agent) => self.toggle_agent(agent),
                    SettingsAction::DisconnectAll => self.disconnect_all(),
                    SettingsAction::OpenConfigFile => self.open_config_file(),
                    SettingsAction::Refresh => {
                        self.refresh_agents();
                        self.user_pets = user_pets(&paths::user_pets_dir());
                    }
                    _ => {}
                },
            }
            // 실패한 동작(로그인 항목 등)에서 AppKit이 먼저 뒤집은 체크도 여기서 실제 값으로 돌아간다.
            self.apply_config(now, &old);
        }

        /// 로그인 시 실행. 응용 프로그램 폴더 밖(dmg, 개발 빌드)에서는 등록하지 않는다.
        fn set_login_item(&mut self, on: bool) {
            if !self.place.can_connect() || (self.login == LoginState::On) == on {
                return;
            }
            match toggle(&MainAppLogin) {
                Ok(state) => self.login = state,
                Err(e) => {
                    eprintln!("{APP_NAME}: login item: {e}");
                    self.login = MainAppLogin.state();
                }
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

        /// "설정…"(⌘,): 설정 창을 띄운다(이미 열려 있으면 앞으로). 연결 상태와 로그인 항목은 이때 읽는다.
        fn open_settings(&mut self) {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            self.refresh_agents();
            self.user_pets = user_pets(&paths::user_pets_dir());
            let view = self.settings_view();
            let window = self.settings.get_or_insert_with(|| {
                let proxy = self.proxy.clone();
                SettingsWindow::new(
                    mtm,
                    &view,
                    self.lang,
                    Box::new(move |action| {
                        let _ = proxy.send_event(UserEvent::Settings(action));
                    }),
                )
            });
            window.update(&view);
            window.show();
        }

        /// 설정 창의 "설정 파일 열기…": `config.toml`을 기본 텍스트 편집기로 연다. 없으면 지금 값으로 먼저
        /// 만든다.
        fn open_config_file(&mut self) {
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

        /// 업데이트 확인 결과. 메뉴에서 누른 확인이면 결과를 알림창으로도 알린다.
        fn on_update(&mut self, el: &ActiveEventLoop, report: CheckReport) {
            if report.manual {
                self.checking_update = false;
            }
            if let Ok(Some(info)) = &report.result {
                self.update = Some(info.clone());
            }
            self.refresh_menu(now_ms());
            let ready = matches!(&report.result, Ok(Some(i)) if i.staged.is_some());
            // 디버그 빌드 확인용(`BUSYPETS_UPDATE_AUTO_INSTALL=1`): 메뉴를 누르지 않고 설치한다.
            if ready && debug_auto_install() {
                self.install_update(el);
                return;
            }
            if !report.manual {
                return;
            }
            let t = |m| tr(m, self.lang);
            match &report.result {
                Ok(Some(info)) if ready => {
                    let title = fill(t(Msg::UpdateReady), &[("version", &info.version)]);
                    let buttons = [t(Msg::InstallNowButton), t(Msg::LaterButton)];
                    if alert::ask(&title, t(Msg::UpdateReadyBody), &buttons) == 0 {
                        self.install_update(el);
                    }
                }
                // 앱이 스스로 바꿀 수 없다: 손으로 설치하는 안내.
                Ok(Some(_)) => self.open_update(),
                Ok(None) => {
                    let version = [("version", env!("CARGO_PKG_VERSION"))];
                    alert::inform(t(Msg::UpToDate), &fill(t(Msg::UpToDateBody), &version));
                }
                Err(e) => alert::inform(t(Msg::UpdateCheckFailed), e),
            }
        }

        /// "새 버전 X 설치 후 다시 시작": 도우미(`__finish-update`)를 띄우고 끝난다. 도우미가 앱을 바꾸고 다시
        /// 연다. 시작하지 못하면 알리고 릴리스 페이지 안내로 돌아간다. 끝내기로 했으면 true.
        fn install_update(&mut self, el: &ActiveEventLoop) -> bool {
            let Some(info) = self.update.clone() else {
                return false;
            };
            let Some(staged) = info.staged.clone() else {
                self.open_update();
                return false;
            };
            let updates = install::updates_dir(&paths::data_dir());
            let started = install::target_bundle(&self.exe)
                .map_err(|e| e.to_string())
                .and_then(|target| install::spawn_finisher(&self.exe, &staged, &target, &updates));
            match started {
                Ok(()) => {
                    eprintln!("{APP_NAME}: installing {} and restarting", info.version);
                    el.exit();
                    true
                }
                Err(e) => {
                    eprintln!("{APP_NAME}: update {}: {e}", info.version);
                    alert::inform(tr(Msg::UpdateInstallFailed, self.lang), &e);
                    if let Some(u) = &mut self.update {
                        u.staged = None;
                    }
                    self.refresh_menu(now_ms());
                    false
                }
            }
        }

        fn shutdown(&mut self) {
            self.hotkeys = None;
            self.app_switch = None;
            self.settings = None;
            self.view = None;
            self.menubar = None;
            // 소켓 서버와 엔진 스레드를 멈추고 소켓 파일을 지운다.
            if let Some(h) = self.engine.take() {
                h.shutdown();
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
                UserEvent::Snapshot(snap) => {
                    let now = now_ms();
                    if let Some(view) = &mut self.view {
                        view.update(&snap, now);
                    }
                    let silent = !self.cfg.sounds || dnd_active(&self.cfg, now);
                    if let Some(chime) = self.chimes.on_snapshot(&snap, silent, sound::front_app) {
                        sound::play(chime);
                    }
                    self.snap = snap;
                    self.refresh_menu(now_ms());
                }
                UserEvent::Overlay(event) => {
                    if let Some(view) = &mut self.view {
                        // 창 가져오기는 끌지 않은 클릭에서만, 작업 스레드가 한다(기다리지 않는다).
                        let change = view.on_mouse(event, now_ms());
                        // 완료 확인 ①: 누른 펫의 확인 안 된 완료를 내린다(끌기는 확인하지 않는다).
                        if let (Some(key), Some(h)) =
                            (view.click_ack(change.clicked()), &self.engine)
                        {
                            h.engine().acknowledge(&key);
                        }
                    }
                }
                UserEvent::Menu(id) => self.on_menu(el, id),
                UserEvent::Settings(action) => self.on_settings(action),
                UserEvent::MenuOpened => self.refresh_menu(now_ms()),
                UserEvent::MenuClosed => self.refresh_menu(now_ms()),
                UserEvent::Hotkey(HotkeyAction::JumpWaiting) => self.jump_to_waiting(),
                UserEvent::Hotkey(HotkeyAction::HidePets) => {
                    self.hidden = !self.hidden;
                    let now = now_ms();
                    self.apply_view(now);
                    self.refresh_menu(now);
                }
                UserEvent::Update(report) => self.on_update(el, report),
                UserEvent::Startup => self.finish_startup(el),
            }
        }

        fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, _event: WindowEvent) {}

        fn about_to_wait(&mut self, el: &ActiveEventLoop) {
            if std::mem::take(&mut self.startup_pending) {
                // 이 `about_to_wait`가 끝나면 winit이 깨우기 타이머를 멈춘다(`ControlFlow::Wait`). 그 뒤에 받는다.
                let _ = self.proxy.send_event(UserEvent::Startup);
            }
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

    /// 에이전트 줄(첫 실행 알림, 설정 창). 연결부의 감지·설치 여부를 읽기만 한다.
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
