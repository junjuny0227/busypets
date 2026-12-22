//! 완료 확인 ③: 앞 앱이 된 터미널 앱으로 확인할 세션 고르기(스펙 6.3 "완료 확인").

use pet_core::event::SessionKey;
use pet_core::session::SessionInfo;

/// 앞 앱이 된 앱. 앱이 `NSWorkspaceDidActivateApplicationNotification`에서 읽어 넘긴다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveApp {
    pub pid: u32,
    pub bundle_id: Option<String>,
}

/// 세션이 그 앱에서 도는지. `WindowHint.gui_app`(pid 또는 번들 ID)을 먼저 보고, 없으면 hook 환경의
/// `__CFBundleIdentifier`를 본다(Orca처럼 부모 사슬이 GUI 앱에 닿지 않는 터미널).
pub fn runs_in(info: &SessionInfo, app: &ActiveApp) -> bool {
    let Some(w) = &info.window else {
        return false;
    };
    match &w.gui_app {
        Some(g) => g.pid == app.pid || app.bundle_id.as_deref() == Some(g.bundle_id.as_str()),
        None => app
            .bundle_id
            .as_deref()
            .is_some_and(|b| w.env.get("__CFBundleIdentifier").map(String::as_str) == Some(b)),
    }
}

/// 그 앱에서 도는 확인 안 된 완료 세션이 정확히 하나면 그 세션. 둘 이상이면 앱 단위로는 어느 탭을 봤는지
/// 모르므로 None(펫 클릭으로 확인한다).
pub fn app_ack_target(sessions: &[SessionInfo], app: &ActiveApp) -> Option<SessionKey> {
    let mut hits = sessions
        .iter()
        .filter(|s| s.done_since_ms.is_some() && runs_in(s, app));
    let first = hits.next()?;
    hits.next().is_none().then(|| first.key.clone())
}
