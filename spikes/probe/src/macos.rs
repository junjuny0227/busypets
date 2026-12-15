//! objc2로 NSWindow·NSApplication을 직접 설정하는 함수 모음 (스펙 6.6절).
//! `overlay`(Task 5)와 Task 6, 7이 함께 쓴다.
//!
//! winit 0.30은 내부에서 objc2 0.5를 쓰고 이 모듈은 objc2 0.6을 쓴다. 둘은 타입을 공유하지 않으므로,
//! winit 창에서는 `raw-window-handle`의 `ns_view` 포인터만 받아 NSView → NSWindow로 올라간다.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{self, NonNull, slice_from_raw_parts_mut};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSColor, NSEvent, NSPanel, NSPopUpMenuWindowLevel,
    NSScreen, NSScreenSaverWindowLevel, NSStatusWindowLevel, NSView, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, CGImageComponentInfo, CGImagePixelFormatInfo,
};
use objc2_quartz_core::{CALayer, CATransaction};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

fn mtm() -> MainThreadMarker {
    MainThreadMarker::new().expect("AppKit은 메인 스레드에서만 다룬다")
}

fn ns_view(window: &Window) -> Retained<NSView> {
    let handle = window.window_handle().expect("window handle");
    let RawWindowHandle::AppKit(h) = handle.as_raw() else {
        panic!("AppKit 창이 아니다");
    };
    // SAFETY: winit의 AppKitWindowHandle은 살아 있는 NSView를 가리킨다.
    let view: &NSView = unsafe { h.ns_view.cast::<NSView>().as_ref() };
    view.retain()
}

fn ns_window(window: &Window) -> Retained<NSWindow> {
    ns_view(window).window().expect("NSView가 창에 붙어 있지 않다")
}

/// Dock 아이콘을 숨긴다(activation policy = accessory).
pub fn set_accessory_policy() {
    NSApplication::sharedApplication(mtm()).setActivationPolicy(NSApplicationActivationPolicy::Accessory);
}

/// 창 레벨 후보. 기본은 `ScreenSaver`(1000).
#[derive(Clone, Copy, Debug)]
pub enum Level {
    ScreenSaver,
    Status,
    PopUp,
}

impl Level {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "screensaver" => Some(Self::ScreenSaver),
            "status" => Some(Self::Status),
            "popup" => Some(Self::PopUp),
            _ => None,
        }
    }

    fn raw(self) -> isize {
        match self {
            Self::ScreenSaver => NSScreenSaverWindowLevel,
            Self::Status => NSStatusWindowLevel,
            Self::PopUp => NSPopUpMenuWindowLevel,
        }
    }
}

/// 6.6절 설정: 전체화면 앱 위 레벨(기본 NSScreenSaverWindowLevel), 모든 Space·전체화면 보조·고정·창 순환 제외,
/// 그림자 없음, 투명 배경. 끝에 앱을 활성화하지 않고 창을 앞에 띄운다(`orderFrontRegardless`).
pub fn configure_overlay(window: &Window) {
    let w = ns_window(window);
    w.setLevel(Level::ScreenSaver.raw());
    w.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    w.setHasShadow(false);
    w.setOpaque(false);
    w.setBackgroundColor(Some(&NSColor::clearColor()));
    w.setHidesOnDeactivate(false);
    w.orderFrontRegardless();
}

pub fn set_level(window: &Window, level: Level) {
    ns_window(window).setLevel(level.raw());
}

/// 창 레벨의 실제 값(확인용).
pub fn level_of(window: &Window) -> isize {
    ns_window(window).level()
}

define_class!(
    // SAFETY: NSPanel은 하위 클래스 제약이 없다. ivar를 더하지 않는다(set_class 조건).
    #[unsafe(super(NSPanel, NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "ProbeOverlayPanel"]
    struct OverlayPanel;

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

/// `--panel` 대안: winit 창의 클래스를 NSPanel 하위 클래스로 바꾸고 `nonactivatingPanel`을 켠다.
/// 키 창·메인 창이 되지 않으므로 클릭해도 다른 앱의 포커스를 뺏지 않기를 기대한다.
/// winit 창(WinitWindow)은 NSPanel의 상위 클래스가 아니어서 `set_class`의 조건 1을 어긴다.
/// 인스턴스 크기가 같을 때만 바꾼다(tauri-nspanel과 같은 방식). 크기가 다르면 바꾸지 않고 false.
pub fn make_nonactivating_panel(window: &Window) -> bool {
    let w = ns_window(window);
    let old = (*w).class();
    let new = OverlayPanel::class();
    eprintln!(
        "panel: {} ({}B) -> {} ({}B)",
        old.name().to_string_lossy(),
        old.instance_size(),
        new.name().to_string_lossy(),
        new.instance_size()
    );
    if old.instance_size() != new.instance_size() {
        return false;
    }
    let obj: &AnyObject = &w;
    // SAFETY: 인스턴스 크기가 같고, 바꾼 클래스는 canBecomeKey/MainWindow만 재정의한다.
    unsafe { AnyObject::set_class(obj, new) };
    w.setStyleMask(w.styleMask() | NSWindowStyleMask::NonactivatingPanel);
    true
}

/// 주 모니터(메뉴 막대가 있는 화면, `screens[0]`)의 아래쪽 `height` pt 띠로 창을 옮긴다.
/// 이미 그 자리면 아무것도 하지 않고 false.
pub fn place_bottom_strip(window: &Window, height: f64) -> bool {
    let w = ns_window(window);
    let Some(screen) = NSScreen::screens(mtm()).firstObject() else {
        return false;
    };
    let sf = screen.frame();
    let target = CGRect::new(sf.origin, CGSize::new(sf.size.width, height));
    let cur = w.frame();
    if cur.origin.x == target.origin.x
        && cur.origin.y == target.origin.y
        && cur.size.width == target.size.width
        && cur.size.height == target.size.height
    {
        return false;
    }
    w.setFrame_display(target, true);
    true
}

/// 전역 커서 위치(`NSEvent.mouseLocation`)를 창 기준 좌표(pt, 왼쪽 위 원점)로 바꾼다. 창 밖이면 None.
/// 창이 마우스 이벤트를 무시하는 동안(hittest false)에도 읽을 수 있다.
pub fn cursor_in_window(window: &Window) -> Option<(f64, f64)> {
    let f = ns_window(window).frame();
    let p = NSEvent::mouseLocation();
    let x = p.x - f.origin.x;
    let y = f.origin.y + f.size.height - p.y;
    (x >= 0.0 && x < f.size.width && y >= 0.0 && y < f.size.height).then_some((x, y))
}

/// 픽셀 버퍼를 창 view의 하위 CALayer 내용(CGImage)으로 띄운다.
///
/// softbuffer 0.4.8의 macOS 백엔드는 CGImage를 `kCGImageAlphaNoneSkipFirst`로 만들어 알파를 버린다
/// (투명 창이 검게 칠해진다). 그래서 같은 방식을 쓰되 premultiplied 알파로 만든다.
/// 픽셀 형식: u32 하나가 premultiplied ARGB(메모리상 BGRA, little endian).
pub struct LayerPresenter {
    root: Retained<CALayer>,
    layer: Retained<CALayer>,
    color_space: CFRetained<CGColorSpace>,
}

impl LayerPresenter {
    pub fn new(window: &Window) -> Self {
        let view = ns_view(window);
        view.setWantsLayer(true);
        // SAFETY: -[NSView layer]는 CALayer를 돌려준다(layer-backed로 만든 뒤).
        let root: Option<Retained<CALayer>> = unsafe { msg_send![&*view, layer] };
        let root = root.expect("layer-backed view");
        let layer = CALayer::new();
        layer.setAnchorPoint(CGPoint::new(0.0, 0.0));
        root.addSublayer(&layer);
        let color_space = CGColorSpace::new_device_rgb().expect("device RGB");
        Self { root, layer, color_space }
    }

    pub fn present(&self, pixels: &[u32], width: usize, height: usize, scale: f64) {
        unsafe extern "C-unwind" fn release(_info: *mut c_void, data: NonNull<c_void>, size: usize) {
            let slice = slice_from_raw_parts_mut(data.cast::<u32>().as_ptr(), size / size_of::<u32>());
            // SAFETY: 아래 Box::into_raw로 넘긴 그 슬라이스다.
            drop(unsafe { Box::from_raw(slice) });
        }
        assert_eq!(pixels.len(), width * height);
        let len = pixels.len() * size_of::<u32>();
        let data: *mut [u32] = Box::into_raw(pixels.to_vec().into_boxed_slice());
        // SAFETY: 포인터와 길이가 유효하고, release가 한 번 해제한다.
        let provider =
            unsafe { CGDataProvider::with_data(ptr::null_mut(), data.cast::<c_void>(), len, Some(release)) }
                .expect("CGDataProvider");
        let info = CGBitmapInfo(
            CGImageAlphaInfo::PremultipliedFirst.0
                | CGImageComponentInfo::Integer.0
                | CGImageByteOrderInfo::Order32Little.0
                | CGImagePixelFormatInfo::Packed.0,
        );
        // SAFETY: 크기·stride·형식이 버퍼와 맞다.
        let image = unsafe {
            CGImage::new(
                width,
                height,
                8,
                32,
                width * 4,
                Some(&self.color_space),
                info,
                Some(&provider),
                ptr::null(),
                false,
                CGColorRenderingIntent::RenderingIntentDefault,
            )
        }
        .expect("CGImage");
        // 내용 교체 때 기본 0.25초 페이드를 끈다.
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.layer.setFrame(self.root.bounds());
        self.layer.setContentsScale(scale);
        // SAFETY: contents에는 CGImage를 넣을 수 있다.
        unsafe { self.layer.setContents(Some(image.as_ref())) };
        CATransaction::commit();
    }
}
