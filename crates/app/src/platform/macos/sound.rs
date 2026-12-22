//! 소리 알림의 macOS 쪽: macOS에 든 소리 재생과 맨 앞 앱 조회.

use objc2_app_kit::{NSSound, NSWorkspace};
use objc2_foundation::NSString;
use pet_engine::ActiveApp;

use crate::attention::Chime;
use crate::brand::APP_NAME;

/// 소리를 내고 기다리지 않는다. 시스템 출력 음량을 따른다.
pub fn play(chime: Chime) {
    let name = match chime {
        Chime::Waiting => "Ping",
        Chime::Done => "Glass",
    };
    let played = NSSound::soundNamed(&NSString::from_str(name)).is_some_and(|s| s.play());
    if !played {
        eprintln!("{APP_NAME}: sound {name} did not play");
    }
}

/// 지금 맨 앞 앱.
pub fn front_app() -> Option<ActiveApp> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(ActiveApp {
        pid: u32::try_from(app.processIdentifier()).ok()?,
        bundle_id: app.bundleIdentifier().map(|b| b.to_string()),
    })
}
