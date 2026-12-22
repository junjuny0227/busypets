//! 새 버전 확인과 자동 업데이트 (계획 4 Task 10, 계획 5 Task 4a).
//!
//! 릴리스마다 GitHub Release에 `latest.json`(버전, 플랫폼별 업데이트 파일 URL과 minisign 서명)을 올린다.
//! 앱은 `https://github.com/<repo>/releases/latest/download/latest.json`만 읽는다. 보내는 것은 요청 줄과
//! `User-Agent`뿐이고 사용자 코드나 대화는 보내지 않는다(Global Constraints). 시작 1분 뒤 한 번, 그 뒤 1시간마다
//! 확인하고, 설정 `update_check = false`이면 하지 않는다. 메뉴 "업데이트 확인"은 설정과 관계없이 바로 확인한다. 확인은 메인 스레드가 아닌 스레드(`spawn_checker`)에서 한다.
//!
//! 새 버전이 있고 앱이 스스로 바꿀 수 있는 자리에 있으면(쓰기 가능한 폴더의 `.app`, translocation 아님,
//! [`install::target_bundle`]) 같은 스레드에서 업데이트 파일을 받아 **풀기 전에** 앱에 넣은 공개 키
//! ([`PUBLIC_KEY`])로 서명을 확인하고, 데이터 폴더의 `updates/<버전>/`에 풀어 번들을 검사한다
//! ([`install::check_bundle`]). 메뉴는 그때 \"새 버전 X 설치 후 다시 시작\"이 되고, 누르면
//! [`install`]이 앱을 바꾸고 다시 연다. 바꿀 수 없는 자리거나 받기·검증이 실패하면 예전처럼 \"새 버전 X 있음\"
//! (릴리스 페이지 열기)만 보인다.
//!
//! 허용하는 주소: `https://github.com`, 내려받기 리디렉션의 `https://objects.githubusercontent.com`,
//! `https://release-assets.githubusercontent.com`. 리디렉션은 손으로 따라가며 매번 이 목록을 본다.
//! 디버그 빌드만 `BUSYPETS_UPDATE_URL`로 `latest.json` 주소를 바꿀 수 있고 그때만 `http://127.0.0.1`을 받는다.

pub mod install;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use semver::Version;
use serde_json::Value;

use crate::brand::{APP_NAME, REPO};
use crate::ui::menu_model::UpdateInfo;

/// 앱 시작 뒤 첫 확인까지.
pub const FIRST_CHECK_DELAY_MS: u64 = 60_000;
/// 그 뒤 확인 간격(1시간, 2026-12-22 사용자 결정). 1KB쯤의 `latest.json`만 읽는다.
pub const CHECK_INTERVAL_MS: u64 = 3_600_000;
/// 새 버전을 찾았지만 준비하지 못했을 때 다음 자동 확인까지(하루). 수십 MB를 매시간 다시 받지 않는다.
pub const RETRY_PREPARE_MS: u64 = 86_400_000;
/// `latest.json` 요청 전체 시간 제한.
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(10);
/// 업데이트 파일 요청 전체 시간 제한(느린 회선에서 수십 MB).
const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(600);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// `latest.json` 크기 상한.
pub const MANIFEST_LIMIT: u64 = 64 * 1024;
/// 업데이트 파일 크기 상한. 0.1.0 유니버설 앱의 tar.gz는 수십 MB다.
pub const ARCHIVE_LIMIT: u64 = 256 * 1024 * 1024;
/// 리디렉션을 따라가는 횟수 상한(`latest/download` → `download/vX` → 저장소 CDN).
const MAX_REDIRECTS: usize = 5;
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

/// 업데이트 서명 공개 키(minisign). 비밀 키는 GitHub Actions secret `BUSYPETS_UPDATE_KEY`에만 있다.
pub const PUBLIC_KEY: &str = include_str!("../../../packaging/update-public.key");

/// 내려받기와 리디렉션에 허용하는 호스트(https만).
pub const ALLOWED_HOSTS: [&str; 3] = [
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// 디버그 빌드 확인용: `latest.json` 주소를 바꾼다(`http://127.0.0.1:<port>/…`도 받는다). 릴리스 빌드는 보지 않는다.
pub const UPDATE_URL_ENV: &str = "BUSYPETS_UPDATE_URL";
/// 디버그 빌드 확인용: 업데이트가 준비되면 메뉴를 누르지 않고 바로 설치한다. 릴리스 빌드는 보지 않는다.
pub const AUTO_INSTALL_ENV: &str = "BUSYPETS_UPDATE_AUTO_INSTALL";

pub fn manifest_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases/latest/download/latest.json")
}

/// 디버그 빌드에서 [`UPDATE_URL_ENV`]가 있으면 그 값.
pub fn debug_manifest_override() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var(UPDATE_URL_ENV).ok().filter(|u| !u.is_empty())
}

/// 디버그 빌드에서 [`AUTO_INSTALL_ENV`]가 `1`인가.
pub fn debug_auto_install() -> bool {
    cfg!(debug_assertions) && std::env::var(AUTO_INSTALL_ENV).is_ok_and(|v| v == "1")
}

/// 이 저장소의 릴리스 페이지(`https://github.com/<repo>/releases/…`)인가. `open`에 넘기기 전에 이것으로 본다
/// (다른 scheme, 다른 앱 URL, `-`로 시작하는 값을 열지 않는다).
pub fn is_release_page(url: &str, repo: &str) -> bool {
    url.strip_prefix(&format!("https://github.com/{repo}/releases/"))
        .is_some_and(|rest| {
            !rest.split('/').any(|seg| seg == "..")
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_graphic() && !matches!(b, b'\\' | b'"' | b'\''))
        })
}

/// 열 다운로드 페이지: `url`이 이 저장소의 릴리스 페이지면 그대로, 아니면 최신 릴리스 페이지.
pub fn download_page(url: &str, repo: &str) -> String {
    if is_release_page(url, repo) {
        url.to_string()
    } else {
        format!("https://github.com/{repo}/releases/latest")
    }
}

/// 버전의 릴리스 페이지.
pub fn release_page(repo: &str, version: &str) -> String {
    format!("https://github.com/{repo}/releases/tag/v{version}")
}

/// 이 기계의 `latest.json` 플랫폼 키(`darwin-aarch64`, `darwin-x86_64`). 모르는 OS·아키텍처는 None.
pub fn platform_key() -> Option<&'static str> {
    platform_key_for(std::env::consts::OS, std::env::consts::ARCH)
}

pub fn platform_key_for(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("macos", "aarch64") => Some("darwin-aarch64"),
        ("macos", "x86_64") => Some("darwin-x86_64"),
        _ => None,
    }
}

/// `latest.json`에서 읽은 이 플랫폼의 업데이트.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub version: Version,
    pub url: String,
    /// minisign 서명 파일 내용(`untrusted comment:` 줄부터 네 줄).
    pub signature: String,
}

/// `latest.json`을 읽는다. 형식이 틀렸거나 플랫폼 항목이 없으면 Err.
pub fn parse_manifest(json: &str, platform: &str) -> Result<Manifest, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("latest.json: {e}"))?;
    let version = v
        .get("version")
        .and_then(Value::as_str)
        .ok_or("latest.json: no version")?;
    let version = Version::parse(version.strip_prefix('v').unwrap_or(version))
        .map_err(|e| format!("latest.json version: {e}"))?;
    let entry = v
        .get("platforms")
        .and_then(|p| p.get(platform))
        .ok_or_else(|| format!("latest.json: no {platform}"))?;
    let field = |k: &str| {
        entry
            .get(k)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("latest.json: {platform}.{k} missing"))
    };
    Ok(Manifest {
        version,
        url: field("url")?,
        signature: field("signature")?,
    })
}

/// `latest`가 `current`보다 새 버전인가(semver). 현재 버전을 읽지 못하면 false.
pub fn is_newer(latest: &Version, current: &str) -> bool {
    Version::parse(current.strip_prefix('v').unwrap_or(current)).is_ok_and(|c| *latest > c)
}

/// 허용 주소인가: https이고 호스트가 [`ALLOWED_HOSTS`] 중 하나(포트·사용자 정보 없음). `allow_local`이면
/// `http://127.0.0.1[:port]/…`도 받는다(디버그 빌드의 확인용 서버).
pub fn allowed_url(url: &str, allow_local: bool) -> bool {
    let host_of = |rest: &str| rest.split(['/', '?', '#']).next().unwrap_or("").to_string();
    if let Some(rest) = url.strip_prefix("https://") {
        let host = host_of(rest);
        return ALLOWED_HOSTS.contains(&host.as_str());
    }
    if allow_local && let Some(rest) = url.strip_prefix("http://") {
        let host = host_of(rest);
        let (name, port) = host.split_once(':').unwrap_or((&host, ""));
        return name == "127.0.0.1" && port.bytes().all(|b| b.is_ascii_digit());
    }
    false
}

/// 업데이트 파일 주소가 이 저장소의 릴리스 내려받기인가(`allow_local`이면 127.0.0.1도).
pub fn allowed_archive_url(url: &str, repo: &str, allow_local: bool) -> bool {
    let prefix = format!("https://github.com/{repo}/releases/download/");
    (url.starts_with(&prefix) && !url[prefix.len()..].split('/').any(|s| s == ".."))
        || (allow_local && allowed_url(url, true) && url.starts_with("http://"))
}

/// 서명의 trusted comment(서명된다): `busypets <version>`. 릴리스 도구(`busypets-update-sign`)와 같다.
pub fn expected_comment(version: &str) -> String {
    format!("{APP_NAME} {version}")
}

/// 받은 데이터를 공개 키로 검증한다. 키 id, prehashed Ed25519, trusted comment의 버전을 본다.
pub fn verify_signature(
    public_key: &str,
    data: &[u8],
    signature: &str,
    version: &str,
) -> Result<(), String> {
    let (pk, sig) = decode_signature(public_key, signature, version)?;
    pk.verify(data, &sig, false)
        .map_err(|e| format!("bad signature: {e}"))
}

/// 파일을 조각으로 읽으며 검증한다(큰 파일을 메모리에 다 올리지 않는다). [`verify_signature`]와 같은 확인.
pub fn verify_file(
    public_key: &str,
    path: &Path,
    signature: &str,
    version: &str,
) -> Result<(), String> {
    let (pk, sig) = decode_signature(public_key, signature, version)?;
    let mut stream = pk
        .verify_stream(&sig)
        .map_err(|e| format!("bad signature: {e}"))?;
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        stream.update(&buf[..n]);
    }
    stream.finalize().map_err(|e| format!("bad signature: {e}"))
}

/// 공개 키와 서명을 읽고 trusted comment가 `version`의 것인지 본다(서명 검증 전에 싸게 거른다. comment도
/// 서명되므로 검증이 끝나야 믿을 수 있다).
fn decode_signature(
    public_key: &str,
    signature: &str,
    version: &str,
) -> Result<(minisign_verify::PublicKey, minisign_verify::Signature), String> {
    let pk = minisign_verify::PublicKey::decode(public_key.trim())
        .map_err(|e| format!("public key: {e}"))?;
    let sig = minisign_verify::Signature::decode(signature.trim())
        .map_err(|e| format!("signature: {e}"))?;
    if sig.trusted_comment() != expected_comment(version) {
        return Err(format!(
            "signature is for {:?}, not {:?}",
            sig.trusted_comment(),
            expected_comment(version)
        ));
    }
    Ok((pk, sig))
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .max_redirects(0)
        .build()
        .into()
}

/// GET을 하고 리디렉션을 손으로 따라간다. 처음 주소와 모든 리디렉션 주소가 [`allowed_url`]이어야 한다.
fn get(
    url: &str,
    timeout: Duration,
    allow_local: bool,
) -> Result<ureq::http::Response<ureq::Body>, String> {
    let agent = agent(timeout);
    let mut url = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        if !allowed_url(&url, allow_local) {
            return Err(format!("refusing {url}"));
        }
        let resp = agent
            .get(&url)
            .header("User-Agent", USER_AGENT)
            .call()
            .map_err(|e| format!("{url}: {e}"))?;
        if !resp.status().is_redirection() {
            if !resp.status().is_success() {
                return Err(format!("{url}: HTTP {}", resp.status()));
            }
            return Ok(resp);
        }
        let location = resp
            .headers()
            .get("location")
            .and_then(|l| l.to_str().ok())
            .ok_or_else(|| format!("{url}: redirect without location"))?;
        url = if location.starts_with('/') {
            // 같은 호스트의 경로.
            let scheme_end = url.find("://").map_or(0, |i| i + 3);
            let host_end = url[scheme_end..]
                .find('/')
                .map_or(url.len(), |i| scheme_end + i);
            format!("{}{location}", &url[..host_end])
        } else {
            location.to_string()
        };
    }
    Err("too many redirects".into())
}

/// 작은 본문(`latest.json`)을 받는다.
pub fn fetch_text(url: &str, allow_local: bool) -> Result<String, String> {
    let mut resp = get(url, MANIFEST_TIMEOUT, allow_local)?;
    resp.body_mut()
        .with_config()
        .limit(MANIFEST_LIMIT)
        .read_to_string()
        .map_err(|e| format!("{url}: {e}"))
}

/// 큰 본문을 파일로 받는다(크기 상한 [`ARCHIVE_LIMIT`]).
pub fn fetch_to_file(url: &str, out: &Path, allow_local: bool) -> Result<u64, String> {
    let mut resp = get(url, ARCHIVE_TIMEOUT, allow_local)?;
    let mut reader = resp.body_mut().with_config().limit(ARCHIVE_LIMIT).reader();
    let mut f = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let n = std::io::copy(&mut reader, &mut f).map_err(|e| format!("{url}: {e}"))?;
    f.flush().map_err(|e| e.to_string())?;
    Ok(n)
}

/// 한 번의 확인에 필요한 값.
#[derive(Clone, Debug)]
pub struct CheckContext {
    pub manifest_url: String,
    pub allow_local: bool,
    pub current_version: String,
    /// 지금 실행 파일(설치 자리를 정한다).
    pub exe: PathBuf,
    /// `<데이터 폴더>/updates`.
    pub updates_dir: PathBuf,
    pub public_key: String,
}

impl CheckContext {
    /// 앱의 기본값: 이 저장소의 `latest.json`(디버그 빌드는 [`UPDATE_URL_ENV`]로 바꿀 수 있다).
    pub fn for_app(exe: PathBuf, data_dir: &Path) -> Self {
        let over = debug_manifest_override();
        CheckContext {
            allow_local: over.is_some(),
            manifest_url: over.unwrap_or_else(|| manifest_url(REPO)),
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            exe,
            updates_dir: install::updates_dir(data_dir),
            public_key: PUBLIC_KEY.to_string(),
        }
    }
}

/// 새 버전을 확인하고, 스스로 바꿀 수 있으면 받아서 검증·풀기·검사까지 한다. 새 버전이 없으면 `Ok(None)`, 확인이
/// 실패하면 Err. 받기·검증이 실패하면 `staged: None`(릴리스 페이지 안내만).
pub fn check_and_prepare(ctx: &CheckContext) -> Result<Option<UpdateInfo>, String> {
    let platform = platform_key().ok_or("no update for this platform")?;
    let json = fetch_text(&ctx.manifest_url, ctx.allow_local)?;
    let manifest = parse_manifest(&json, platform)?;
    if !is_newer(&manifest.version, &ctx.current_version) {
        return Ok(None);
    }
    let version = manifest.version.to_string();
    let mut info = UpdateInfo {
        version: version.clone(),
        url: release_page(REPO, &version),
        staged: None,
    };
    match install::target_bundle(&ctx.exe) {
        Ok(_) => match prepare(ctx, &manifest) {
            Ok(app) => {
                eprintln!("{APP_NAME}: update {version} ready at {}", app.display());
                info.staged = Some(app);
            }
            Err(e) => eprintln!("{APP_NAME}: update {version}: {e}"),
        },
        Err(why) => eprintln!("{APP_NAME}: update {version} found; cannot self-update: {why}"),
    }
    Ok(Some(info))
}

/// 받기 → 서명 확인(풀기 전) → `updates/<버전>/unpacked`에 풀기 → 번들 검사. 검사한 `.app` 경로를 돌려준다.
/// 같은 버전을 이미 준비했으면(검사 표시 파일이 있으면) 다시 받지 않는다.
pub fn prepare(ctx: &CheckContext, m: &Manifest) -> Result<PathBuf, String> {
    let version = m.version.to_string();
    if !allowed_archive_url(&m.url, REPO, ctx.allow_local) {
        return Err(format!("refusing archive url {}", m.url));
    }
    let dir = ctx.updates_dir.join(&version);
    let unpacked = dir.join("unpacked");
    let app = unpacked.join(format!("{APP_NAME}.app"));
    let verified = dir.join("verified");
    if verified.is_file() && install::check_bundle(&app, &version).is_ok() {
        return Ok(app);
    }
    install::clean_updates_dir(&ctx.updates_dir, &version);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let archive = dir.join("update.tar.gz");
    fetch_to_file(&m.url, &archive, ctx.allow_local)?;
    if let Err(e) = verify_file(&ctx.public_key, &archive, &m.signature, &version) {
        let _ = std::fs::remove_file(&archive);
        return Err(e);
    }
    if unpacked.exists() {
        std::fs::remove_dir_all(&unpacked).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
    install::unpack(&archive, &unpacked)?;
    let _ = std::fs::remove_file(&archive);
    install::check_bundle(&app, &version)?;
    install::check_code_signature(&app)?;
    std::fs::write(&verified, &version).map_err(|e| e.to_string())?;
    Ok(app)
}

/// 확인 시각 계산. 시각은 UNIX epoch 밀리초로 받는다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateTimer {
    next_ms: u64,
}

impl UpdateTimer {
    pub fn new(started_ms: u64) -> Self {
        Self::with_delay(started_ms, FIRST_CHECK_DELAY_MS)
    }

    /// 첫 확인까지 `delay_ms`(디버그 빌드의 확인용 주소는 곧바로 확인한다).
    pub fn with_delay(started_ms: u64, delay_ms: u64) -> Self {
        UpdateTimer {
            next_ms: started_ms + delay_ms,
        }
    }

    /// 지금 확인할 때인가. 꺼져 있으면 늘 false.
    pub fn due(&self, now_ms: u64, enabled: bool) -> bool {
        enabled && now_ms >= self.next_ms
    }

    /// 확인했다(성공·실패와 상관없이). 다음 확인은 1시간 뒤, 새 버전을 준비하지 못했으면(`unprepared`) 하루 뒤.
    pub fn mark_checked(&mut self, now_ms: u64, unprepared: bool) {
        self.next_ms = now_ms
            + if unprepared {
                RETRY_PREPARE_MS
            } else {
                CHECK_INTERVAL_MS
            };
    }

    /// 다음 확인 시각.
    pub fn next_ms(&self) -> u64 {
        self.next_ms
    }
}

/// 확인 한 번의 결과([`spawn_checker`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckReport {
    /// 사용자가 메뉴에서 눌러 한 확인인가. 그러면 새 버전이 없거나 실패해도 알려야 한다.
    pub manual: bool,
    /// [`check_and_prepare`]의 결과.
    pub result: Result<Option<UpdateInfo>, String>,
}

/// 확인 스레드를 띄운다. `enabled`는 확인할 때마다 다시 부르므로 설정을 바꾸면 곧바로 듣는다.
/// `asked`로 요청이 오면 `enabled`와 관계없이 바로 확인하고 결과를 늘 `on_report`로 알린다. 자동 확인은 새 버전이
/// 있을 때만 알린다. `on_report`는 이 스레드에서 부른다(조립 쪽이 이벤트 루프로 넘긴다). 보내는 쪽이 사라지면
/// 스레드도 끝난다. `check`는 보통 `move || check_and_prepare(&ctx)`이다.
pub fn spawn_checker<E, C, F>(
    first_delay_ms: u64,
    enabled: E,
    asked: Receiver<()>,
    check: C,
    on_report: F,
) -> std::io::Result<std::thread::JoinHandle<()>>
where
    E: Fn() -> bool + Send + 'static,
    C: Fn() -> Result<Option<UpdateInfo>, String> + Send + 'static,
    F: Fn(CheckReport) + Send + 'static,
{
    std::thread::Builder::new()
        .name(concat!(env!("CARGO_PKG_NAME"), "-update").into())
        .spawn(move || {
            let mut timer = UpdateTimer::with_delay(now_ms(), first_delay_ms);
            let mut manual = false;
            loop {
                let on = enabled();
                if manual || timer.due(now_ms(), on) {
                    let result = check();
                    if let Err(e) = &result {
                        eprintln!("{APP_NAME}: update check: {e}");
                    }
                    let found = result.as_ref().ok().and_then(Option::as_ref);
                    timer.mark_checked(now_ms(), found.is_some_and(|i| i.staged.is_none()));
                    if manual || found.is_some() {
                        on_report(CheckReport { manual, result });
                    }
                }
                // 설정이 바뀌어도 늦어도 1분 안에 다시 본다(깨어 있는 비용은 거의 없다).
                let wait = if on {
                    timer
                        .next_ms()
                        .saturating_sub(now_ms())
                        .clamp(1_000, 60_000)
                } else {
                    60_000
                };
                manual = match asked.recv_timeout(Duration::from_millis(wait)) {
                    Ok(()) => true,
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
            }
        })
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
