//! 업데이트 설치: 자리 확인, 받은 번들 검사, 바꾸기와 되돌리기, 다시 열기 (계획 5 Task 4a).
//!
//! 순서(메뉴 \"새 버전 X 설치 후 다시 시작\"을 누른 뒤):
//! 1. 앱이 지금 실행 파일로 숨은 명령 `busypets __finish-update <pid> <준비한 .app> <바꿀 .app>`을 따로 띄우고
//!    ([`spawn_finisher`]) 스스로 끝난다(소켓 파일을 지우는 보통 종료).
//! 2. 도우미([`finish_update`])는 앱 pid가 끝나기를 기다린 뒤 준비한 번들을 다시 검사하고, 바꿀 번들 옆
//!    (`.<이름>.app.incoming`, 같은 볼륨)에 복사한 다음 `rename`으로 바꾼다: 지금 번들 → `.<이름>.app.backup`,
//!    새 번들 → 원래 자리. 둘째 `rename`이 실패하면 백업을 제자리로 돌린다.
//! 3. `updates/installing.json`에 버전을 적고 `open`으로 새 앱을 연다. 새 앱은 시작할 때 자기 버전이 같으면 이
//!    표시를 지운다([`confirm_started`]). 30초 안에 지워지지 않으면(못 뜨거나 바로 죽으면) 새 앱을 끝내고 백업을
//!    제자리로 돌린 뒤 예전 앱을 다시 연다.
//!
//! `sudo`를 쓰지 않는다. 쓸 수 없는 자리(읽기 전용 볼륨, 권한 없는 폴더), translocation, `.app` 밖의 실행 파일은
//! [`target_bundle`]이 거절하고, 그때 앱은 릴리스 페이지 안내만 한다. 스스로 받은 파일에는 격리 표시
//! (`com.apple.quarantine`)가 붙지 않는다(계획 5 Task 4a 확인 기록).

use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::brand::{APP_NAME, BUNDLE_ID};
use crate::paths::DATA_DIR_ENV;

/// 도우미 명령 이름(`busypets __finish-update …`). 사용법에는 보이지 않는다.
pub const FINISH_COMMAND: &str = "__finish-update";
/// 새 앱이 떴다는 확인을 기다리는 표시 파일(`updates/` 안).
pub const MARKER: &str = "installing.json";
/// 도우미의 기록(`updates/` 안).
pub const LOG: &str = "install.log";

/// 앱이 끝나기를 기다리는 시간.
pub const WAIT_EXIT: Duration = Duration::from_secs(30);
/// 새 앱이 확인 표시를 지우기를 기다리는 시간.
pub const WAIT_CONFIRM: Duration = Duration::from_secs(30);

pub fn updates_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("updates")
}

/// 스스로 바꿀 수 없는 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refuse {
    /// 경로에 `/AppTranslocation/`가 있다.
    Translocated,
    /// 실행 파일이 `<이름>.app/Contents/MacOS/` 안에 있지 않다(개발 빌드).
    NotBundle,
    /// 번들이 든 폴더에 쓸 수 없다(읽기 전용 볼륨, 다른 사용자의 폴더).
    NotWritable(PathBuf),
}

impl fmt::Display for Refuse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refuse::Translocated => write!(f, "the app runs translocated"),
            Refuse::NotBundle => write!(f, "not running from an .app bundle"),
            Refuse::NotWritable(p) => write!(f, "{} is not writable", p.display()),
        }
    }
}

/// 지금 실행 파일이 든 `.app` 번들. 바꿀 수 있는 자리가 아니면 Err.
pub fn target_bundle(exe: &Path) -> Result<PathBuf, Refuse> {
    if exe
        .components()
        .any(|c| c == Component::Normal(std::ffi::OsStr::new("AppTranslocation")))
    {
        return Err(Refuse::Translocated);
    }
    let macos = exe.parent().ok_or(Refuse::NotBundle)?;
    let contents = macos.parent().ok_or(Refuse::NotBundle)?;
    let bundle = contents.parent().ok_or(Refuse::NotBundle)?;
    if macos.file_name() != Some("MacOS".as_ref())
        || contents.file_name() != Some("Contents".as_ref())
        || bundle.extension() != Some("app".as_ref())
    {
        return Err(Refuse::NotBundle);
    }
    let parent = bundle.parent().ok_or(Refuse::NotBundle)?;
    if !writable(parent) {
        return Err(Refuse::NotWritable(parent.to_path_buf()));
    }
    Ok(bundle.to_path_buf())
}

/// 폴더에 파일을 만들고 지울 수 있는가(권한 비트 대신 실제로 해 본다. 읽기 전용 볼륨도 잡힌다).
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".{APP_NAME}-write-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => std::fs::remove_file(&probe).is_ok(),
        Err(_) => false,
    }
}

/// `updates/`에서 `keep_version` 폴더, 확인 표시, 기록 말고는 지운다(예전 버전의 받은 파일).
pub fn clean_updates_dir(dir: &Path, keep_version: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name();
        if name == keep_version || name == MARKER || name == LOG {
            continue;
        }
        let path = e.path();
        let _ = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
    }
}

/// 서명을 확인한 tar.gz를 `into`에 푼다(시스템 `tar`. 절대 경로와 `..`는 bsdtar가 거절한다).
pub fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    let out = Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("tar: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "tar: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/// `Info.plist`의 문자열 값(`plutil -extract <key> raw`).
pub fn plist_value(app: &Path, key: &str) -> Result<String, String> {
    let plist = app.join("Contents/Info.plist");
    let out = Command::new("/usr/bin/plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(&plist)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("plutil: {e}"))?;
    if !out.status.success() {
        return Err(format!("{}: no {key}", plist.display()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// 받은 번들 검사: 폴더에 `<이름>.app` 하나뿐, 번들 ID, 버전(`CFBundleShortVersionString`이 `version`),
/// 실행 파일 이름과 실행 권한. 코드 서명은 [`check_code_signature`]가 따로 본다.
pub fn check_bundle(app: &Path, version: &str) -> Result<(), String> {
    if app.file_name() != Some(format!("{APP_NAME}.app").as_ref()) || !app.is_dir() {
        return Err(format!("{} is not {APP_NAME}.app", app.display()));
    }
    if let Some(parent) = app.parent() {
        let n = std::fs::read_dir(parent)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .count();
        if n != 1 {
            return Err(format!(
                "{} holds {n} entries, expected 1",
                parent.display()
            ));
        }
    }
    let id = plist_value(app, "CFBundleIdentifier")?;
    if id != BUNDLE_ID {
        return Err(format!("bundle id {id:?}, expected {BUNDLE_ID:?}"));
    }
    let got = plist_value(app, "CFBundleShortVersionString")?;
    if got != version {
        return Err(format!("bundle version {got:?}, expected {version:?}"));
    }
    let exe_name = plist_value(app, "CFBundleExecutable")?;
    if exe_name != APP_NAME {
        return Err(format!("bundle executable {exe_name:?}"));
    }
    let exe = app.join("Contents/MacOS").join(&exe_name);
    if !is_executable(&exe) {
        return Err(format!("{} is not an executable file", exe.display()));
    }
    Ok(())
}

#[cfg(unix)]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(p: &Path) -> bool {
    p.is_file()
}

/// `codesign --verify --deep --strict`(ad-hoc 서명이 깨지지 않았는가).
pub fn check_code_signature(app: &Path) -> Result<(), String> {
    let out = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("codesign: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "codesign: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/// 받은 번들을 바꿀 번들 옆(`.<이름>.incoming`)에 복사한다. 같은 볼륨이라 다음 `rename`이 한 번에 된다.
pub fn stage_next_to(staged: &Path, target: &Path) -> Result<PathBuf, String> {
    let incoming = sibling(target, "incoming")?;
    remove_any(&incoming)?;
    let out = Command::new("/usr/bin/ditto")
        .arg(staged)
        .arg(&incoming)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("ditto: {e}"))?;
    if !out.status.success() {
        let _ = remove_any(&incoming);
        return Err(format!(
            "ditto: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(incoming)
}

/// `<폴더>/.<이름>.<suffix>`.
pub fn sibling(target: &Path, suffix: &str) -> Result<PathBuf, String> {
    let parent = target.parent().ok_or("target has no parent")?;
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("target name")?;
    Ok(parent.join(format!(".{name}.{suffix}")))
}

fn remove_any(p: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p),
        Ok(_) => std::fs::remove_file(p),
        Err(_) => return Ok(()),
    }
    .map_err(|e| format!("remove {}: {e}", p.display()))
}

/// 바꾸기: `target` → 백업, `incoming` → `target`. 둘째가 실패하면 백업을 제자리로 돌린다. 백업 경로를 돌려준다.
pub fn swap(incoming: &Path, target: &Path) -> Result<PathBuf, String> {
    let backup = sibling(target, "backup")?;
    remove_any(&backup)?;
    std::fs::rename(target, &backup)
        .map_err(|e| format!("move {} aside: {e}", target.display()))?;
    if let Err(e) = std::fs::rename(incoming, target) {
        let undo = std::fs::rename(&backup, target);
        return Err(format!(
            "move new app into {}: {e}{}",
            target.display(),
            match undo {
                Ok(()) => String::new(),
                Err(u) => format!("; restoring the old app failed: {u}"),
            }
        ));
    }
    Ok(backup)
}

/// 되돌리기: 지금 `target`(새 앱)을 치우고 백업을 제자리로.
pub fn rollback(target: &Path, backup: &Path) -> Result<(), String> {
    let failed = sibling(target, "failed")?;
    remove_any(&failed)?;
    if target.exists() {
        std::fs::rename(target, &failed).map_err(|e| format!("move failed app aside: {e}"))?;
    }
    std::fs::rename(backup, target).map_err(|e| format!("restore old app: {e}"))?;
    let _ = remove_any(&failed);
    Ok(())
}

/// 새 앱이 시작할 때: 확인 표시가 이 버전의 것이면 지운다(도우미가 성공으로 본다). 지웠으면 true.
pub fn confirm_started(updates_dir: &Path, version: &str) -> bool {
    let marker = updates_dir.join(MARKER);
    let Ok(text) = std::fs::read_to_string(&marker) else {
        return false;
    };
    let ours = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| {
            v.get("version")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .is_some_and(|v| v == version);
    ours && std::fs::remove_file(&marker).is_ok()
}

/// 도우미가 쓰는 바깥 동작(테스트는 가짜를 넣는다).
pub trait System {
    /// pid가 살아 있는가.
    fn alive(&self, pid: u32) -> bool;
    /// 앱을 연다.
    fn launch(&self, app: &Path) -> Result<(), String>;
    /// 그 번들의 실행 파일로 도는 프로세스를 끝낸다(되돌리기 전에).
    fn stop(&self, app: &Path);
    /// 받은 번들의 코드 서명 확인.
    fn check_signature(&self, app: &Path) -> Result<(), String>;
}

/// 도우미 한 번의 입력.
pub struct Finish<'a> {
    pub pid: u32,
    pub staged: &'a Path,
    pub target: &'a Path,
    pub updates_dir: &'a Path,
    pub wait_exit: Duration,
    pub wait_confirm: Duration,
    pub poll: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 새 앱이 떴다.
    Updated(String),
    /// 새 앱이 확인하지 않아 예전 앱으로 돌렸다.
    RolledBack(String),
}

/// 도우미 본체. 실패하면(바꾸기 전이든 뒤든) 예전 앱이 제자리에 있게 하고 다시 연다.
pub fn finish_with(f: &Finish, sys: &impl System) -> Result<Outcome, String> {
    let start = Instant::now();
    while sys.alive(f.pid) {
        if start.elapsed() > f.wait_exit {
            return Err(format!("app {} did not quit", f.pid));
        }
        std::thread::sleep(f.poll);
    }
    let result = replace_and_launch(f, sys);
    if result.is_err() {
        // 바꾸지 못했으면 예전 앱이 그대로 있다. 사용자가 다시 열 필요가 없게 연다.
        let _ = sys.launch(f.target);
    }
    result
}

fn replace_and_launch(f: &Finish, sys: &impl System) -> Result<Outcome, String> {
    let version = plist_value(f.staged, "CFBundleShortVersionString")?;
    check_bundle(f.staged, &version)?;
    sys.check_signature(f.staged)?;
    let incoming = stage_next_to(f.staged, f.target)?;
    let backup = match swap(&incoming, f.target) {
        Ok(b) => b,
        Err(e) => {
            let _ = remove_any(&incoming);
            return Err(e);
        }
    };
    let marker = f.updates_dir.join(MARKER);
    std::fs::create_dir_all(f.updates_dir).map_err(|e| e.to_string())?;
    std::fs::write(
        &marker,
        serde_json::json!({ "version": version }).to_string(),
    )
    .map_err(|e| format!("{}: {e}", marker.display()))?;

    let launched = sys.launch(f.target);
    let confirmed = launched.is_ok() && {
        let start = Instant::now();
        loop {
            if !marker.exists() {
                break true;
            }
            if start.elapsed() > f.wait_confirm {
                break false;
            }
            std::thread::sleep(f.poll);
        }
    };
    if confirmed {
        let _ = remove_any(&backup);
        let _ = remove_any(&f.updates_dir.join(&version));
        return Ok(Outcome::Updated(version));
    }
    let why = match launched {
        Err(e) => format!("launch failed: {e}"),
        Ok(()) => format!("{version} did not start within {:?}", f.wait_confirm),
    };
    sys.stop(f.target);
    let _ = std::fs::remove_file(&marker);
    rollback(f.target, &backup).map_err(|e| format!("{why}; {e}"))?;
    sys.launch(f.target)
        .map_err(|e| format!("{why}; relaunch old app: {e}"))?;
    Ok(Outcome::RolledBack(why))
}

/// 실제 macOS 동작.
pub struct MacSystem;

impl System for MacSystem {
    fn alive(&self, pid: u32) -> bool {
        Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// `open -n`은 LaunchServices로 그 경로의 앱을 새로 연다(로그인 항목, 자동화 권한이 같은 앱으로 보인다.
    /// `-n`이 없으면 같은 번들 ID의 다른 사본이 떠 있을 때 그 사본을 앞으로 가져올 뿐이다). `HOME`과
    /// `BUSYPETS_DATA_DIR`은 넘겨서 임시 폴더로 띄운 확인에서도 같은 데이터 폴더를 쓰게 한다.
    fn launch(&self, app: &Path) -> Result<(), String> {
        let mut cmd = Command::new("/usr/bin/open");
        cmd.arg("-n");
        for key in ["HOME", DATA_DIR_ENV] {
            if let Some(v) = std::env::var_os(key).filter(|v| !v.is_empty()) {
                let mut kv = std::ffi::OsString::from(format!("{key}="));
                kv.push(v);
                cmd.arg("--env").arg(kv);
            }
        }
        let status = cmd
            .arg(app)
            .stdin(Stdio::null())
            .status()
            .map_err(|e| format!("open: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("open {}: {status}", app.display()))
        }
    }

    fn stop(&self, app: &Path) {
        let exe = app.join("Contents/MacOS").join(APP_NAME);
        let _ = Command::new("/usr/bin/pkill")
            .args(["-TERM", "-fx"])
            .arg(regex_escape(&exe.to_string_lossy()))
            .status();
    }

    fn check_signature(&self, app: &Path) -> Result<(), String> {
        check_code_signature(app)
    }
}

/// `pkill -f`의 패턴(확장 정규식)으로 쓸 수 있게 특수 문자를 이스케이프한다.
pub fn regex_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if ".[]()*+?{}|^$\\".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// 숨은 명령 `__finish-update`의 본체. 기록은 `updates/install.log`에 남는다(stderr).
pub fn finish_update(pid: u32, staged: &Path, target: &Path) -> std::process::ExitCode {
    let updates = updates_dir(&crate::paths::data_dir());
    let f = Finish {
        pid,
        staged,
        target,
        updates_dir: &updates,
        wait_exit: WAIT_EXIT,
        wait_confirm: WAIT_CONFIRM,
        poll: Duration::from_millis(200),
    };
    match finish_with(&f, &MacSystem) {
        Ok(Outcome::Updated(v)) => {
            eprintln!("{APP_NAME}: updated to {v}");
            std::process::ExitCode::SUCCESS
        }
        Ok(Outcome::RolledBack(why)) => {
            eprintln!("{APP_NAME}: update rolled back: {why}");
            std::process::ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{APP_NAME}: update failed: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// 앱이 끝나기 직전에 도우미를 띄운다. 도우미는 앱과 다른 프로세스 그룹이라 앱이 끝나도 남는다.
pub fn spawn_finisher(
    exe: &Path,
    staged: &Path,
    target: &Path,
    updates: &Path,
) -> Result<(), String> {
    std::fs::create_dir_all(updates).map_err(|e| e.to_string())?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(updates.join(LOG))
        .map_err(|e| format!("{LOG}: {e}"))?;
    let log2 = log.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(exe);
    cmd.arg(FINISH_COMMAND)
        .arg(std::process::id().to_string())
        .arg(staged)
        .arg(target)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(log2);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.spawn()
        .map(drop)
        .map_err(|e| format!("start {FINISH_COMMAND}: {e}"))
}
