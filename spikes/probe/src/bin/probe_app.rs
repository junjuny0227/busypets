//! 질문 8: 서명하지 않은(ad-hoc) `.app`, hook 경로, App Translocation, 로그인 항목.
//!
//! probe_app          메뉴바 앱으로 뜬다(창 없음). 시작할 때 실행 파일 경로와 Translocation 여부를 로그에 적는다.
//! probe_app hook     `hook_client`와 같은 동작(stdin → 소켓, 전체 100ms, 늘 종료 코드 0, 응답이 있을 때만 출력)
//!                    에 더해 호출 시각을 로그에 적는다. 뒤따르는 인자(`--agent …`)는 무시한다.
//!
//! - 로그: `$PROBE_APP_LOG`, 없으면 `$HOME/Library/Logs/agentpet-probe/probe-app.log`(한 줄씩 덧붙임).
//!   `.app`은 cwd를 알 수 없는 곳(/Applications, dmg, Translocation 임시 경로)에서 돌기 때문에 고정 위치를 쓴다.
//! - 소켓: `$PROBE_SOCK`, 없으면 로그와 같은 폴더의 `probe.sock`. 듣는 쪽이 없으면 출력 없이 끝난다.
//! - Translocation: 경로에 `/AppTranslocation/`가 있는지(문자열)와, Security.framework의
//!   `SecTranslocateIsTranslocatedURL`(dlsym으로 찾음, 공개 헤더 밖 함수)을 둘 다 적는다.
//! - 메뉴: 상태 행(SMAppService 상태, LaunchAgent plist 있음/없음, 2초마다 갱신),
//!   `로그인 항목 켜기 (SMAppService)`, `로그인 항목 켜기 (LaunchAgent)`, `끄기`(켜져 있는 쪽을 모두 끔), `종료`.
//! - LaunchAgent: `~/Library/LaunchAgents/io.github.junjuny0227.agentpet.probe.plist`(`RunAtLoad`)를 쓰고
//!   `launchctl bootstrap gui/<uid> <plist>`. RunAtLoad라서 bootstrap 직후 두 번째 인스턴스가 뜬다.

use std::ffi::{c_char, c_int, c_void};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use objc2_foundation::{NSString, NSURL};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
use winit::window::WindowId;

const BUDGET: Duration = Duration::from_millis(100);
const LABEL: &str = "io.github.junjuny0227.agentpet.probe";
const REFRESH: Duration = Duration::from_secs(2);

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn getuid() -> u32;
}
const RTLD_LAZY: c_int = 0x1;

// ---------- 로그 ----------

fn log_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Logs/agentpet-probe"))
}

fn log_path() -> Option<PathBuf> {
    match std::env::var_os("PROBE_APP_LOG") {
        Some(p) => Some(PathBuf::from(p)),
        None => Some(log_dir()?.join("probe-app.log")),
    }
}

/// UTC ISO 8601(ms). 날짜 계산은 Howard Hinnant의 civil_from_days.
fn utc_now() -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = d.as_secs() as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        d.subsec_millis()
    )
}

/// 로그에 한 줄 덧붙인다. 실패해도 조용히 넘어간다(hook은 어떤 경우에도 출력이 없어야 한다).
fn log(msg: &str) {
    let Some(path) = log_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} pid={} {msg}", utc_now(), std::process::id());
    }
}

fn exe_path() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|e| format!("<{e}>"))
}

// ---------- hook ----------

fn exchange(sock: &Path, payload: &[u8], deadline: Instant) -> Option<String> {
    let mut stream = UnixStream::connect(sock).ok()?;
    let left = || deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero());
    stream.set_write_timeout(left()).ok()?;
    stream.write_all(payload).ok()?;
    stream.write_all(b"\n").ok()?;
    stream.set_read_timeout(left()).ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    Some(line)
}

fn hook_main() -> ! {
    let start = Instant::now();
    let deadline = start + BUDGET;
    let mut payload = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut payload);
    while payload.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        payload.pop();
    }
    let event = serde_json::from_slice::<serde_json::Value>(&payload)
        .ok()
        .and_then(|v| v.get("hook_event_name")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| "-".into());
    log(&format!("hook event={event} bytes={} exe={}", payload.len(), exe_path()));

    let sock = std::env::var_os("PROBE_SOCK")
        .map(PathBuf::from)
        .or_else(|| Some(log_dir()?.join("probe.sock")));
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(sock.and_then(|s| exchange(&s, &payload, deadline)));
    });
    let left = deadline.saturating_duration_since(Instant::now());
    if let Ok(Some(reply)) = rx.recv_timeout(left) {
        if !reply.trim().is_empty() {
            print!("{reply}");
            let _ = std::io::stdout().flush();
        }
    }
    std::process::exit(0);
}

// ---------- Translocation ----------

/// `SecTranslocateIsTranslocatedURL(CFURLRef, bool *, CFErrorRef *) -> Boolean`.
/// 공개 헤더에 없어서 dlsym으로 찾는다. 결과: "true"/"false", 함수가 없으면 "unavailable", 실패하면 "error".
fn sec_translocated(path: &str) -> &'static str {
    type IsTranslocated = unsafe extern "C" fn(*const c_void, *mut bool, *mut *mut c_void) -> u8;
    let lib = c"/System/Library/Frameworks/Security.framework/Security";
    // SAFETY: 시스템 프레임워크 경로와 심벌 이름은 NUL로 끝나는 C 문자열이다.
    let sym = unsafe {
        let h = dlopen(lib.as_ptr(), RTLD_LAZY);
        if h.is_null() {
            return "unavailable";
        }
        dlsym(h, c"SecTranslocateIsTranslocatedURL".as_ptr())
    };
    if sym.is_null() {
        return "unavailable";
    }
    // SAFETY: Security.framework가 내보내는 이 심벌의 시그니처는 위 타입과 같다(SecTranslocate.h).
    let f: IsTranslocated = unsafe { std::mem::transmute::<*mut c_void, IsTranslocated>(sym) };
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let mut out = false;
    // SAFETY: NSURL은 CFURLRef와 toll-free bridged다. url은 호출 동안 살아 있다. 오류 출력은 받지 않는다(null).
    let ok = unsafe { f(objc2::rc::Retained::as_ptr(&url).cast(), &mut out, std::ptr::null_mut()) };
    match (ok != 0, out) {
        (false, _) => "error",
        (true, true) => "true",
        (true, false) => "false",
    }
}

// ---------- 로그인 항목 ----------

fn sm_status_name(s: SMAppServiceStatus) -> String {
    match s {
        SMAppServiceStatus::NotRegistered => "NotRegistered".into(),
        SMAppServiceStatus::Enabled => "Enabled".into(),
        SMAppServiceStatus::RequiresApproval => "RequiresApproval".into(),
        SMAppServiceStatus::NotFound => "NotFound".into(),
        SMAppServiceStatus(n) => format!("Unknown({n})"),
    }
}

fn sm_status() -> SMAppServiceStatus {
    // SAFETY: mainAppService와 status는 인자 없는 조회다.
    unsafe { SMAppService::mainAppService().status() }
}

fn sm_call(register: bool) -> String {
    // SAFETY: 메인 앱 서비스 등록/해제. 오류는 NSError로 돌아온다.
    let r = unsafe {
        let svc = SMAppService::mainAppService();
        if register { svc.registerAndReturnError() } else { svc.unregisterAndReturnError() }
    };
    match r {
        Ok(()) => "ok".into(),
        Err(e) => format!("error domain={} code={} \"{}\"", e.domain(), e.code(), e.localizedDescription()),
    }
}

fn plist_path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(format!("Library/LaunchAgents/{LABEL}.plist")))
}

fn launchctl(args: &[&str]) -> String {
    match Command::new("/bin/launchctl").args(args).output() {
        Ok(o) => {
            let mut s = format!("exit={}", o.status.code().unwrap_or(-1));
            for b in [&o.stdout, &o.stderr] {
                let t = String::from_utf8_lossy(b).trim().replace('\n', " | ");
                if !t.is_empty() {
                    s += &format!(" \"{t}\"");
                }
            }
            s
        }
        Err(e) => format!("spawn error {e}"),
    }
}

fn la_enable() -> String {
    let Some(plist) = plist_path() else { return "no HOME".into() };
    let exe = exe_path().replace('&', "&amp;").replace('<', "&lt;");
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{LABEL}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{exe}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>ProcessType</key>
	<string>Interactive</string>
</dict>
</plist>
"#
    );
    if let Some(dir) = plist.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&plist, body) {
        return format!("write {} failed: {e}", plist.display());
    }
    // SAFETY: getuid는 실패하지 않는다.
    let domain = format!("gui/{}", unsafe { getuid() });
    format!("wrote {} program={exe}; bootstrap {}", plist.display(), launchctl(&["bootstrap", &domain, &plist.to_string_lossy()]))
}

/// plist를 먼저 지우고 bootout한다. bootout은 launchd가 띄운 인스턴스를 끝내므로, 그 인스턴스에서 눌렀다면
/// 여기서 이 프로세스가 끝날 수 있다.
fn la_disable() -> String {
    let Some(plist) = plist_path() else { return "no HOME".into() };
    let removed = std::fs::remove_file(&plist).is_ok();
    // SAFETY: getuid는 실패하지 않는다.
    let target = format!("gui/{}/{LABEL}", unsafe { getuid() });
    format!("removed plist={removed}; bootout {}", launchctl(&["bootout", &target]))
}

fn status_text() -> String {
    let plist = plist_path().is_some_and(|p| p.exists());
    format!("SMAppService: {} · LaunchAgent plist: {}", sm_status_name(sm_status()), if plist { "있음" } else { "없음" })
}

// ---------- 메뉴바 앱 ----------

#[derive(Debug)]
enum UserEvent {
    Menu(MenuEvent),
}

struct Ui {
    _tray: TrayIcon,
    status_item: MenuItem,
    sm_item: MenuItem,
    la_item: MenuItem,
    off_item: MenuItem,
    quit_item: MenuItem,
}

struct App {
    ui: Option<Ui>,
    next_refresh: Instant,
}

impl App {
    fn init_ui(&mut self) {
        let status_item = MenuItem::new(status_text(), false, None);
        let sm_item = MenuItem::new("로그인 항목 켜기 (SMAppService)", true, None);
        let la_item = MenuItem::new("로그인 항목 켜기 (LaunchAgent)", true, None);
        let off_item = MenuItem::new("끄기", true, None);
        let quit_item = MenuItem::new("종료", true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &status_item,
            &PredefinedMenuItem::separator(),
            &sm_item,
            &la_item,
            &off_item,
            &PredefinedMenuItem::separator(),
            &quit_item,
        ])
        .expect("menu");
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon_templated(tray_icon_image())
            .with_tooltip("agent-pet probe_app")
            .build()
            .expect("tray icon");
        self.ui = Some(Ui { _tray: tray, status_item, sm_item, la_item, off_item, quit_item });
    }

    fn refresh(&mut self) {
        if let Some(ui) = &self.ui {
            ui.status_item.set_text(status_text());
        }
        self.next_refresh = Instant::now() + REFRESH;
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn new_events(&mut self, _el: &ActiveEventLoop, cause: StartCause) {
        if cause == StartCause::Init {
            self.init_ui();
        }
    }

    fn resumed(&mut self, _el: &ActiveEventLoop) {}

    fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
        let UserEvent::Menu(e) = event;
        let Some(ui) = &self.ui else { return };
        if e.id == *ui.sm_item.id() {
            log(&format!("menu sm-on register={} status={}", sm_call(true), sm_status_name(sm_status())));
        } else if e.id == *ui.la_item.id() {
            log(&format!("menu la-on {}", la_enable()));
        } else if e.id == *ui.off_item.id() {
            let before = sm_status();
            // 상태와 관계없이 항상 해제를 시도한다(등록이 없을 때의 오류는 괜찮다).
            let sm = format!("unregister={}", sm_call(false));
            log(&format!("menu off sm_before={} {sm} sm_after={}", sm_status_name(before), sm_status_name(sm_status())));
            let la = if plist_path().is_some_and(|p| p.exists()) { la_disable() } else { "plist absent".into() };
            log(&format!("menu off la: {la}"));
        } else if e.id == *ui.quit_item.id() {
            log("quit");
            el.exit();
            return;
        }
        self.refresh();
    }

    fn window_event(&mut self, _el: &ActiveEventLoop, _id: WindowId, _event: WindowEvent) {}

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if Instant::now() >= self.next_refresh {
            self.refresh();
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_refresh));
    }
}

fn tray_icon_image() -> Icon {
    const N: u32 = 32;
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = (x as f64 + 0.5 - 16.0, y as f64 + 0.5 - 16.0);
            let r2 = dx * dx + dy * dy;
            let a = if r2 <= 14.0 * 14.0 && r2 >= 8.0 * 8.0 { 255 } else { 0 }; // 고리: overlay의 원과 구별
            rgba.extend_from_slice(&[0, 0, 0, a]);
        }
    }
    Icon::from_rgba(rgba, N, N).expect("icon")
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("hook") {
        hook_main();
    }
    let exe = exe_path();
    // .app 번들 경로: 실행 파일(…/X.app/Contents/MacOS/x)에서 3단계 위.
    let bundle = std::env::current_exe()
        .ok()
        .and_then(|p| p.ancestors().nth(3).map(|a| sec_translocated(&a.display().to_string())))
        .unwrap_or("unavailable");
    let cwd = std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_else(|e| format!("<{e}>"));
    log(&format!(
        "start exe={exe} translocation={} sec_translocate_exe={} sec_translocate_bundle={} cwd={cwd} ppid={} xpc={} sm={} plist={}",
        exe.contains("/AppTranslocation/"),
        sec_translocated(&exe),
        bundle,
        std::os::unix::process::parent_id(),
        std::env::var("XPC_SERVICE_NAME").unwrap_or_else(|_| "-".into()),
        sm_status_name(sm_status()),
        plist_path().is_some_and(|p| p.exists()),
    ));

    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .with_activation_policy(ActivationPolicy::Accessory)
        .with_activate_ignoring_other_apps(false)
        .with_default_menu(false)
        .build()
        .expect("event loop");
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| {
        let _ = proxy.send_event(UserEvent::Menu(e));
    })));
    let mut app = App { ui: None, next_refresh: Instant::now() + REFRESH };
    event_loop.run_app(&mut app).expect("run app");
}
