//! 새 버전 확인 (계획 4 Task 10).
//!
//! GitHub Releases API(`/repos/<repo>/releases/latest`)만 부른다. 보내는 것은 요청 줄과
//! `User-Agent`뿐이고 사용자 코드나 대화는 보내지 않는다(Global Constraints). 시작 1분 뒤 한 번,
//! 그 뒤 24시간마다 확인하고, 설정 `update_check = false`이면 하지 않는다. 확인은 메인 스레드가
//! 아닌 스레드(`spawn_checker`)에서 한다.

use std::time::Duration;

use semver::Version;
use serde_json::Value;

use crate::ui::menu_model::UpdateInfo;

/// 앱 시작 뒤 첫 확인까지.
pub const FIRST_CHECK_DELAY_MS: u64 = 60_000;
/// 그 뒤 확인 간격(하루).
pub const CHECK_INTERVAL_MS: u64 = 86_400_000;
/// 요청 전체 시간 제한.
const TIMEOUT: Duration = Duration::from_secs(5);
/// GitHub API 응답 크기 상한. 릴리스 하나의 JSON은 보통 수십 KB다.
const BODY_LIMIT: u64 = 1024 * 1024;
/// GitHub API는 `User-Agent`가 없으면 거절한다. 앱 이름은 패키지 이름(`busypets`)을 쓴다.
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

pub fn latest_release_url(repo: &str) -> String {
    format!("https://api.github.com/repos/{repo}/releases/latest")
}

/// 이 저장소의 릴리스 페이지(`https://github.com/<repo>/releases/…`)인가. API가 준 `html_url`은 `open`에 넘기기
/// 전에 이것으로 본다(다른 scheme, 다른 앱 URL, `-`로 시작하는 값을 열지 않는다).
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

/// `releases/latest` 응답에서 현재보다 새 정식 릴리스를 찾는다. draft·prerelease, 형식이 틀린
/// JSON이나 버전, 같거나 낮은 버전은 None.
pub fn parse_latest_release(json: &str, current: &str) -> Option<UpdateInfo> {
    let v: Value = serde_json::from_str(json).ok()?;
    if v.get("draft")?.as_bool()? || v.get("prerelease")?.as_bool()? {
        return None;
    }
    let tag = v.get("tag_name")?.as_str()?;
    let latest = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
    let current = Version::parse(current.strip_prefix('v').unwrap_or(current)).ok()?;
    if latest <= current {
        return None;
    }
    let url = v.get("html_url")?.as_str()?;
    Some(UpdateInfo {
        version: latest.to_string(),
        url: url.to_string(),
    })
}

/// `repo`의 최신 릴리스를 확인한다. 네트워크 오류, 시간 초과, HTTP 오류는 모두 None.
pub fn check_now(repo: &str, current: &str) -> Option<UpdateInfo> {
    check_url(&latest_release_url(repo), current)
}

/// `check_now`의 요청 부분(테스트는 가짜 서버 주소를 넘긴다).
pub fn check_url(url: &str, current: &str) -> Option<UpdateInfo> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let mut resp = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    let body = resp
        .body_mut()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_string()
        .ok()?;
    parse_latest_release(&body, current)
}

/// 확인 시각 계산. 시각은 UNIX epoch 밀리초로 받는다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateTimer {
    next_ms: u64,
}

impl UpdateTimer {
    pub fn new(started_ms: u64) -> Self {
        UpdateTimer {
            next_ms: started_ms + FIRST_CHECK_DELAY_MS,
        }
    }

    /// 지금 확인할 때인가. 꺼져 있으면 늘 false.
    pub fn due(&self, now_ms: u64, enabled: bool) -> bool {
        enabled && now_ms >= self.next_ms
    }

    /// 확인했다(성공·실패와 상관없이). 다음 확인은 24시간 뒤.
    pub fn mark_checked(&mut self, now_ms: u64) {
        self.next_ms = now_ms + CHECK_INTERVAL_MS;
    }

    /// 다음 확인 시각.
    pub fn next_ms(&self) -> u64 {
        self.next_ms
    }
}

/// 확인 스레드를 띄운다. `enabled`는 확인할 때마다 다시 부르므로 설정을 바꾸면 곧바로 듣는다.
/// 새 버전을 찾으면 `on_found`를 이 스레드에서 부른다(조립 쪽이 이벤트 루프로 넘긴다).
/// `check`는 보통 `|| check_now(brand::REPO, env!("CARGO_PKG_VERSION"))`이다.
pub fn spawn_checker<E, C, F>(
    enabled: E,
    check: C,
    on_found: F,
) -> std::io::Result<std::thread::JoinHandle<()>>
where
    E: Fn() -> bool + Send + 'static,
    C: Fn() -> Option<UpdateInfo> + Send + 'static,
    F: Fn(UpdateInfo) + Send + 'static,
{
    std::thread::Builder::new()
        .name(concat!(env!("CARGO_PKG_NAME"), "-update").into())
        .spawn(move || {
            let mut timer = UpdateTimer::new(now_ms());
            loop {
                let now = now_ms();
                let on = enabled();
                if timer.due(now, on) {
                    timer.mark_checked(now);
                    if let Some(info) = check() {
                        on_found(info);
                    }
                }
                // 설정이 바뀌어도 늦어도 1분 안에 다시 본다(깨어 있는 비용은 거의 없다).
                let wait = if on {
                    timer.next_ms().saturating_sub(now).clamp(1_000, 60_000)
                } else {
                    60_000
                };
                std::thread::sleep(Duration::from_millis(wait));
            }
        })
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
