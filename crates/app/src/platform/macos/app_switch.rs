//! 앞 앱 바뀜 관찰(스펙 6.3 "완료 확인" ③). `NSWorkspace` 알림 센터의
//! `NSWorkspaceDidActivateApplicationNotification`에서 앞 앱이 된 앱의 pid와 번들 ID를 읽어 넘긴다.
//! 이 앱 자신(펫 클릭은 앱을 활성화하지 않지만, 알림 창 등)의 활성화는 넘기지 않는다.

use std::sync::Arc;

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::{NSNotification, NSObject};
use pet_engine::{ActiveApp, Engine};

/// [`AppSwitchObserver`]의 상태.
struct Ivars {
    on_activate: Box<dyn Fn(ActiveApp)>,
}

define_class!(
    // SAFETY: NSObject는 하위 클래스 제약이 없다. ivar는 메인 스레드에서만 쓴다(MainThreadOnly).
    // NSWorkspace 알림은 메인 스레드로 온다.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BusypetsAppSwitchObserver"]
    #[ivars = Ivars]
    struct AppSwitchObserver;

    unsafe impl NSObjectProtocol for AppSwitchObserver {}

    impl AppSwitchObserver {
        #[unsafe(method(appDidActivate:))]
        fn did_activate(&self, note: &NSNotification) {
            if let Some(app) = activated(note)
                && app.pid != std::process::id()
            {
                (self.ivars().on_activate)(app);
            }
        }
    }
);

/// 알림의 `NSWorkspaceApplicationKey` 앱.
fn activated(note: &NSNotification) -> Option<ActiveApp> {
    let info = note.userInfo()?;
    // SAFETY: NSWorkspaceApplicationKey는 AppKit이 정의한 상수 NSString이다.
    let key = unsafe { NSWorkspaceApplicationKey };
    let app = info
        .objectForKey(key)?
        .downcast::<NSRunningApplication>()
        .ok()?;
    Some(ActiveApp {
        pid: u32::try_from(app.processIdentifier()).ok()?,
        bundle_id: app.bundleIdentifier().map(|b| b.to_string()),
    })
}

/// 살아 있는 동안 앞 앱 바뀜을 `on_activate`로 넘긴다. drop하면 관찰을 멈춘다.
pub struct AppSwitchWatch {
    observer: Retained<AppSwitchObserver>,
}

impl AppSwitchWatch {
    pub fn new(mtm: MainThreadMarker, on_activate: impl Fn(ActiveApp) + 'static) -> AppSwitchWatch {
        let this = AppSwitchObserver::alloc(mtm).set_ivars(Ivars {
            on_activate: Box::new(on_activate),
        });
        // SAFETY: NSObject의 지정 초기화 메서드다.
        let observer: Retained<AppSwitchObserver> = unsafe { msg_send![super(this), init] };
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: selector는 위에서 `NSNotification` 하나를 받는 메서드로 정의했다. 관찰자는 drop에서 지운다.
        unsafe {
            center.addObserver_selector_name_object(
                &observer,
                sel!(appDidActivate:),
                Some(NSWorkspaceDidActivateApplicationNotification),
                None,
            );
        }
        AppSwitchWatch { observer }
    }
}

/// 앞 앱 바뀜을 엔진의 완료 확인(`Engine::acknowledge_app`)으로 넘긴다. 앱과 `overlay_demo`가 같이 쓴다.
pub fn ack_on_app_switch(mtm: MainThreadMarker, engine: Arc<Engine>) -> AppSwitchWatch {
    AppSwitchWatch::new(mtm, move |app| engine.acknowledge_app(app))
}

impl Drop for AppSwitchWatch {
    fn drop(&mut self) {
        // SAFETY: `new`에서 등록한 관찰자를 지운다.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver(&self.observer)
        };
    }
}
