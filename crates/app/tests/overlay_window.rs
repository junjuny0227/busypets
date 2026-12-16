//! 오버레이 창 속성 확인(계획 4 Task 6). AppKit 창은 메인 스레드에서만 만들 수 있으므로
//! `harness = false`로 `main()`에서 차례로 확인한다. 화면 세션이 없으면 `BUSYPETS_SKIP_GUI_TESTS=1`로 건너뛴다.
//!
//! macOS가 아니면 확인할 것이 없다. 파일 머리의 `#![cfg]` 대신 `main`을 둘로 나눈 것은 `harness = false`
//! 테스트가 다른 OS에서도 `main`을 가져야 빌드되기 때문이다.

#[cfg(target_os = "macos")]
mod macos {
    use busypets::platform::OverlayEvent;
    use busypets::platform::macos::overlay::OverlayWindow;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSScreenSaverWindowLevel, NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use winit::event_loop::EventLoop;
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("harness = false라 메인 스레드다");
        let event_loop = EventLoop::<OverlayEvent>::with_user_event()
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_activate_ignoring_other_apps(false)
            .with_default_menu(false)
            .build()
            .expect("event loop");
        let proxy = event_loop.create_proxy();

        let overlay = OverlayWindow::new(mtm, proxy.clone());
        overlay_window_has_spec_level_and_behavior(&overlay);
        drop(overlay);
        let overlay = OverlayWindow::new(mtm, proxy);
        overlay_window_is_not_key_after_order_front(mtm, &overlay);
    }

    fn overlay_window_has_spec_level_and_behavior(overlay: &OverlayWindow) {
        let panel = overlay.panel();
        assert_eq!(panel.level(), NSScreenSaverWindowLevel);
        assert_eq!(panel.level(), 1000);
        let behavior = panel.collectionBehavior();
        for flag in [
            NSWindowCollectionBehavior::CanJoinAllSpaces,
            NSWindowCollectionBehavior::FullScreenAuxiliary,
            NSWindowCollectionBehavior::Stationary,
            NSWindowCollectionBehavior::IgnoresCycle,
        ] {
            assert!(
                behavior.contains(flag),
                "collectionBehavior에 {flag:?}가 없다"
            );
        }
        assert!(!panel.canBecomeKeyWindow());
        assert!(!panel.canBecomeMainWindow());
        // 처음부터 non-activating panel로 만든다(만든 뒤 클래스를 바꾸지 않는다).
        let mask = panel.styleMask();
        assert!(mask.contains(NSWindowStyleMask::NonactivatingPanel));
        assert!(!mask.contains(NSWindowStyleMask::Titled));
        assert!(!panel.hasShadow());
        assert!(!panel.isOpaque());
        assert!(!panel.hidesOnDeactivate());
        // 기본은 클릭 통과다.
        assert!(panel.ignoresMouseEvents());
        overlay.set_accepts_mouse(true);
        assert!(!panel.ignoresMouseEvents());
        overlay.set_accepts_mouse(false);
        assert!(panel.ignoresMouseEvents());
        // 루트 view는 layer-backed다.
        let _root = overlay.root_layer();
        let band = overlay.place_bottom_band(200.0).expect("화면");
        assert_eq!(band.size_pt.1, 200.0);
        assert!(band.size_pt.0 > 0.0 && band.scale_factor >= 1.0);
        assert_eq!(panel.frame().size.height, 200.0);
        println!("overlay_window_has_spec_level_and_behavior ... ok");
    }

    fn overlay_window_is_not_key_after_order_front(mtm: MainThreadMarker, overlay: &OverlayWindow) {
        let panel = overlay.panel();
        assert!(panel.isVisible(), "new()가 orderFrontRegardless로 띄운다");
        assert!(!panel.isKeyWindow());
        panel.makeKeyWindow();
        assert!(
            !panel.isKeyWindow(),
            "makeKeyWindow 뒤에도 key 창이 되지 않는다"
        );
        assert!(!panel.isMainWindow());
        assert!(NSApplication::sharedApplication(mtm).keyWindow().is_none());
        println!("overlay_window_is_not_key_after_order_front ... ok");
    }
}

fn main() {
    if std::env::var_os("BUSYPETS_SKIP_GUI_TESTS").is_some_and(|v| v == "1") {
        println!("overlay_window: BUSYPETS_SKIP_GUI_TESTS=1, 건너뜀");
        return;
    }
    #[cfg(target_os = "macos")]
    macos::run();
}
