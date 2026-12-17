//! 포커스를 뺏지 않는 오버레이 창(계획 4 Task 6, 스펙 6.6 "포커스").
//!
//! 창은 winit 창이 아니라 objc2로 직접 만든 `NSPanel` 하위 클래스다. **처음부터**
//! `NonactivatingPanel | Borderless`로 만들고 `canBecomeKeyWindow`·`canBecomeMainWindow`는 NO다.
//! 만든 뒤 클래스를 바꾸지 않는다(winit의 KVO 관찰 때문에 종료 때 crash, 계획 1 질문 5).
//! winit은 이벤트 루프와 메뉴바에만 쓴다. 클릭과 끌기는 content view(`ClickView`)의 `mouseDown:`·
//! `mouseDragged:`·`mouseUp:`이 `EventLoopProxy`로 `OverlayEvent::Press`·`Drag`·`Release`를 보낸다. AppKit은 누른
//! 창에 커서가 띠 밖으로 나가도 끌기·떼기를 계속 보낸다(그동안 창은 마우스를 받는 채로 둔다, `Pointer::on_cursor`).
//!
//! 펫을 끄는 동안 창은 띠에서 위로 화면 높이까지 커진다([`OverlayWindow::set_lift`], 2026-12-17 사용자 결정).
//! 그래서 이벤트 좌표는 창이 아니라 띠(왼쪽 위 원점) 기준으로 넘긴다: 창 크기가 바뀌는 사이에 온 이벤트도 같은
//! 기준이다.

use std::cell::Cell;
use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSEvent, NSPanel, NSResponder, NSScreen, NSScreenSaverWindowLevel,
    NSView, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_foundation::{
    CFAbsoluteTimeGetCurrent, CFRetained, CFRunLoop, CFRunLoopTimer, kCFRunLoopCommonModes,
};
use objc2_foundation::{NSObject, NSPoint, NSRect, NSSize};
use objc2_quartz_core::CALayer;
use winit::event_loop::EventLoopProxy;

use crate::platform::{BandGeometry, OverlayEvent};

define_class!(
    // SAFETY: NSPanel은 하위 클래스 제약이 없다. 메서드 두 개만 재정의한다.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BusypetsOverlayPanel"]
    struct OverlayPanel;

    unsafe impl NSObjectProtocol for OverlayPanel {}

    impl OverlayPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            false
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

/// `ClickView`가 클릭을 넘기는 곳과 띠 왼쪽 위(AppKit 전역 좌표 x, 위 끝 y).
struct ClickIvars {
    sink: Box<dyn Fn(OverlayEvent)>,
    band_top_left: Cell<(f64, f64)>,
}

define_class!(
    // SAFETY: NSView는 하위 클래스 제약이 없다. ivar는 메인 스레드에서만 읽는다(MainThreadOnly).
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BusypetsOverlayClickView"]
    #[ivars = ClickIvars]
    struct ClickView;

    unsafe impl NSObjectProtocol for ClickView {}

    impl ClickView {
        /// 앞 앱이 아니어도 첫 클릭을 바로 받는다(후보 2).
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        /// 왼쪽 위 원점(그리기 좌표가 띠 좌표와 같은 방향).
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let (x_pt, y_pt) = self.at(event);
            (self.ivars().sink)(OverlayEvent::Press { x_pt, y_pt });
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let (x_pt, y_pt) = self.at(event);
            (self.ivars().sink)(OverlayEvent::Drag { x_pt, y_pt });
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            let (x_pt, y_pt) = self.at(event);
            (self.ivars().sink)(OverlayEvent::Release { x_pt, y_pt });
        }
    }
);

impl ClickView {
    /// 이벤트 자리(띠 왼쪽 위 원점 pt). 띠 밖이면 띠 밖 값이다(창을 키운 동안 띠 위는 음수 y).
    fn at(&self, event: &NSEvent) -> (f64, f64) {
        let p = event.locationInWindow();
        let origin = self
            .window()
            .map_or(NSPoint::new(0.0, 0.0), |w| w.frame().origin);
        band_point(
            self.ivars().band_top_left.get(),
            (origin.x + p.x, origin.y + p.y),
        )
    }

    fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        sink: Box<dyn Fn(OverlayEvent)>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ClickIvars {
            sink,
            band_top_left: Cell::new((0.0, 0.0)),
        });
        // SAFETY: NSView의 지정 초기화 메서드다.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

/// AppKit 전역 좌표 `screen`(왼쪽 아래 원점)을 띠 좌표(띠 왼쪽 위 `top_left` 원점, y가 아래로)로.
fn band_point(top_left: (f64, f64), screen: (f64, f64)) -> (f64, f64) {
    (screen.0 - top_left.0, top_left.1 - screen.1)
}

/// 주 모니터 아래 띠에 뜨는 투명 오버레이 창.
pub struct OverlayWindow {
    panel: Retained<OverlayPanel>,
    view: Retained<ClickView>,
}

impl OverlayWindow {
    /// 창을 만들고 Global Constraints의 레벨, collectionBehavior, 투명 배경을 건 뒤
    /// `orderFrontRegardless`로 띄운다(앱을 활성화하지 않는다). 처음에는 클릭이 통과한다.
    pub fn new<T>(mtm: MainThreadMarker, proxy: EventLoopProxy<T>) -> Self
    where
        T: From<OverlayEvent> + 'static,
    {
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1.0, 1.0));
        let this = OverlayPanel::alloc(mtm).set_ivars(());
        // SAFETY: NSPanel(NSWindow)의 지정 초기화 메서드다.
        let panel: Retained<OverlayPanel> = unsafe {
            msg_send![
                super(this),
                initWithContentRect: rect,
                styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        // SAFETY: 창은 `Retained`가 소유한다. 닫을 때 AppKit이 한 번 더 놓지 않게 한다.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setLevel(NSScreenSaverWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setHasShadow(false);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHidesOnDeactivate(false);
        panel.setIgnoresMouseEvents(true);

        let sink: Box<dyn Fn(OverlayEvent)> = Box::new(move |e| {
            // 이벤트 루프가 끝났으면 버린다.
            let _ = proxy.send_event(T::from(e));
        });
        let view = ClickView::new(mtm, rect, sink);
        view.setWantsLayer(true);
        panel.setContentView(Some(&view));
        panel.orderFrontRegardless();
        Self { panel, view }
    }

    /// 창 자체(속성 확인용).
    pub fn panel(&self) -> &NSPanel {
        &self.panel
    }

    /// content view의 루트 CALayer. 펫 레이어는 이 아래에 둔다.
    pub fn root_layer(&self) -> Retained<CALayer> {
        self.view.layer().expect("setWantsLayer(true)로 만든 view")
    }

    /// true면 클릭을 받고, false면 아래 창으로 통과시킨다(`setIgnoresMouseEvents`의 반대).
    pub fn set_accepts_mouse(&self, on: bool) {
        self.panel.setIgnoresMouseEvents(!on);
    }

    /// 주 모니터(`NSScreen.screens[0]`)의 `frame`(visibleFrame 아님) 아래쪽 `height_pt` 띠로 창을 옮긴다(키운 창도
    /// 띠로 줄인다). 화면이 하나도 없으면(로그인 직후, 덮개 닫은 노트북 등) 옮기지 않고 None이다.
    pub fn place_bottom_band(&self, height_pt: f64) -> Option<BandGeometry> {
        let mtm = MainThreadMarker::from(&*self.panel);
        let screens = NSScreen::screens(mtm);
        let screen = screens.firstObject()?;
        let sf = screen.frame();
        let rect = NSRect::new(sf.origin, NSSize::new(sf.size.width, height_pt));
        self.view
            .ivars()
            .band_top_left
            .set((rect.origin.x, rect.origin.y + rect.size.height));
        self.panel.setFrame_display(rect, true);
        Some(BandGeometry {
            origin_pt: (rect.origin.x, rect.origin.y),
            size_pt: (rect.size.width, rect.size.height),
            scale_factor: screen.backingScaleFactor(),
        })
    }

    /// 띠 위 끝에서 주 모니터 `visibleFrame` 위 끝(메뉴 막대 아래)까지의 높이(pt, 물리 픽셀에 맞춰 내림).
    /// 끄는 펫을 이만큼 띠 위로 올릴 수 있다. 화면이 없으면 0.
    pub fn lift_room(&self, band: &BandGeometry) -> f64 {
        let mtm = MainThreadMarker::from(&*self.panel);
        let Some(screen) = NSScreen::screens(mtm).firstObject() else {
            return 0.0;
        };
        let v = screen.visibleFrame();
        crate::ui::overlay_view::lift_room_pt(band, v.origin.y + v.size.height)
    }

    /// 창을 띠 `band`에서 위로 `lift_pt`만큼 키운다(0이면 띠 그대로). 띠 아래 끝·폭은 그대로이고, 띠 좌표의 그림은
    /// 창 안에서 `lift_pt`만큼 아래에 놓인다(`OverlayView`가 레이어를 그만큼 내린다). 레벨·클릭 통과·key 창이
    /// 되지 않는 성질은 그대로다.
    pub fn set_lift(&self, band: &BandGeometry, lift_pt: f64) {
        let rect = NSRect::new(
            NSPoint::new(band.origin_pt.0, band.origin_pt.1),
            NSSize::new(band.size_pt.0, band.size_pt.1 + lift_pt.max(0.0)),
        );
        self.panel.setFrame_display(rect, true);
    }

    /// 커서 위치(띠 왼쪽 위 원점 pt). 띠 밖이면 None. 클릭 통과 중에도 읽을 수 있다(권한 필요 없음).
    pub fn cursor_in_band(&self) -> Option<(f64, f64)> {
        let (x, y) = self.cursor_rel();
        let f = self.panel.frame();
        let h = self.view.ivars().band_top_left.get().1 - f.origin.y;
        (x >= 0.0 && x < f.size.width && y >= 0.0 && y < h).then_some((x, y))
    }

    /// 커서 위치(띠 왼쪽 위 원점 pt, 띠 밖 값도). 창을 키운 동안에도 띠 기준이다.
    pub fn cursor_rel(&self) -> (f64, f64) {
        let p = NSEvent::mouseLocation();
        band_point(self.view.ivars().band_top_left.get(), (p.x, p.y))
    }
}

impl Drop for OverlayWindow {
    fn drop(&mut self) {
        self.panel.orderOut(None);
        self.panel.close();
    }
}

/// 메인 런루프를 정한 때에 깨우는 타이머(계획 4 Task 12 CPU). 울리면 런루프가 한 바퀴 돌고 winit이 `about_to_wait`를
/// 부른다. 이벤트 루프는 `ControlFlow::Wait`로 두고 이것으로 깨운다.
///
/// winit 0.30의 `ControlFlow::WaitUntil` 타이머는 반복 간격이 100ns라, 울릴 때마다 CoreFoundation이 다음 시각을 그
/// 간격씩 더해 찾느라 메인 스레드가 돈다(늦게 울린 만큼, 12fps에서 CPU 약 0.3%). 이 타이머는 반복 간격이 1년이라
/// 그 일이 한 번이다.
pub struct WakeTimer {
    timer: CFRetained<CFRunLoopTimer>,
    /// 마지막으로 맞춘 시각(`now_ms`와 같은 ms). 같으면 다시 맞추지 않는다.
    armed_ms: Option<u64>,
}

/// 울려도 할 일은 없다(런루프가 깨는 것만 쓴다).
unsafe extern "C-unwind" fn wake_main_loop(_timer: *mut CFRunLoopTimer, _info: *mut c_void) {}

impl WakeTimer {
    const FAR_S: f64 = 365.0 * 24.0 * 3600.0;

    /// 메인 런루프(common modes: 메뉴가 열려 있을 때도 돈다)에 멈춘 타이머를 단다.
    pub fn new(_mtm: MainThreadMarker) -> Option<WakeTimer> {
        // SAFETY: 콜백은 인자를 쓰지 않는 함수이고 context는 없다(null).
        let timer = unsafe {
            CFRunLoopTimer::new(
                None,
                CFAbsoluteTimeGetCurrent() + Self::FAR_S,
                Self::FAR_S,
                0,
                0,
                Some(wake_main_loop),
                std::ptr::null_mut(),
            )
        }?;
        // SAFETY: kCFRunLoopCommonModes는 CoreFoundation의 상수다.
        let modes = unsafe { kCFRunLoopCommonModes };
        CFRunLoop::main()?.add_timer(Some(&timer), modes);
        Some(WakeTimer {
            timer,
            armed_ms: None,
        })
    }

    /// `at_ms`(`now_ms` 기준 ms)에 깨운다. 지금이 `now_ms`다. None이면 멈춘다. 이미 지난 시각이면 바로 깨운다.
    pub fn set(&mut self, at_ms: Option<u64>, now_ms: u64) {
        let due = at_ms.is_some_and(|t| t <= now_ms);
        if at_ms == self.armed_ms && !due {
            return;
        }
        self.armed_ms = at_ms;
        let date = match at_ms {
            Some(t) => CFAbsoluteTimeGetCurrent() + t.saturating_sub(now_ms) as f64 / 1000.0,
            None => CFAbsoluteTimeGetCurrent() + Self::FAR_S,
        };
        self.timer.set_next_fire_date(date);
    }
}

impl Drop for WakeTimer {
    fn drop(&mut self) {
        self.timer.invalidate();
    }
}
