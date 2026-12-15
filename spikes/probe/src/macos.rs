//! objc2로 NSWindow·NSApplication을 직접 설정하는 함수 모음 (스펙 6.6절).
//! `overlay`(Task 5)와 Task 6, 7이 함께 쓴다.
//!
//! winit 0.30은 내부에서 objc2 0.5를 쓰고 이 모듈은 objc2 0.6을 쓴다. 둘은 타입을 공유하지 않으므로,
//! winit 창에서는 `raw-window-handle`의 `ns_view` 포인터만 받아 NSView → NSWindow로 올라간다.

use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSColor, NSEvent, NSPanel, NSPopUpMenuWindowLevel,
    NSScreen, NSScreenSaverWindowLevel, NSStatusWindowLevel, NSView, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGContext, CGDataProvider, CGImage,
    CGImageAlphaInfo, CGImageByteOrderInfo, CGImageComponentInfo, CGImagePixelFormatInfo,
};
use objc2_io_surface::{
    IOSurfaceLockOptions, IOSurfaceRef, kIOSurfaceBytesPerElement, kIOSurfaceHeight, kIOSurfacePixelFormat,
    kIOSurfaceWidth,
};
use objc2_quartz_core::{CALayer, CATransaction, kCAFilterNearest};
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

/// 화면 `screen`(`NSScreen.screens` 순서, 0 = 주 모니터 = 메뉴 막대가 있는 화면)의 아래쪽 `height` pt 띠로
/// 창을 옮긴다. 그 번호의 화면이 없으면 주 모니터. 이미 그 자리면 아무것도 하지 않고 false.
pub fn place_bottom_strip(window: &Window, height: f64, screen: usize) -> bool {
    let w = ns_window(window);
    let screens = NSScreen::screens(mtm());
    let Some(screen) = (screen < screens.count()).then(|| screens.objectAtIndex(screen)).or_else(|| screens.firstObject())
    else {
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

/// 화면 목록(확인용): 번호, frame(pt), 배율.
pub fn screens_info() -> Vec<(usize, CGRect, f64)> {
    let screens = NSScreen::screens(mtm());
    (0..screens.count()).map(|i| {
        let s = screens.objectAtIndex(i);
        (i, s.frame(), s.backingScaleFactor())
    }).collect()
}

fn root_layer(window: &Window) -> Retained<CALayer> {
    let view = ns_view(window);
    view.setWantsLayer(true);
    // SAFETY: -[NSView layer]는 CALayer를 돌려준다(layer-backed로 만든 뒤).
    let root: Option<Retained<CALayer>> = unsafe { msg_send![&*view, layer] };
    root.expect("layer-backed view")
}

fn premultiplied_info() -> CGBitmapInfo {
    CGBitmapInfo(
        CGImageAlphaInfo::PremultipliedFirst.0
            | CGImageComponentInfo::Integer.0
            | CGImageByteOrderInfo::Order32Little.0
            | CGImagePixelFormatInfo::Packed.0,
    )
}

/// premultiplied ARGB(메모리상 BGRA) 픽셀로 CGImage를 만든다. 픽셀은 복사하지 않는다.
/// `stride`는 한 줄의 픽셀 수(`w`보다 크면 더 큰 버퍼의 일부를 가리킨다). `info`는 provider가 해제될 때
/// `release`에 그대로 넘어간다.
///
/// SAFETY: `data`부터 `(h-1)*stride + w`픽셀이 `release`가 불릴 때까지 살아 있고 바뀌지 않아야 한다.
unsafe fn image_from(
    cs: &CGColorSpace,
    data: *const u32,
    (w, h, stride): (usize, usize, usize),
    info: *mut c_void,
    release: unsafe extern "C-unwind" fn(*mut c_void, NonNull<c_void>, usize),
) -> CFRetained<CGImage> {
    let len = ((h - 1) * stride + w) * size_of::<u32>();
    let provider = unsafe { CGDataProvider::with_data(info, data.cast::<c_void>(), len, Some(release)) }
        .expect("CGDataProvider");
    // SAFETY: 크기·stride·형식이 버퍼와 맞다.
    unsafe {
        CGImage::new(
            w,
            h,
            8,
            32,
            stride * 4,
            Some(cs),
            premultiplied_info(),
            Some(&provider),
            ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
    .expect("CGImage")
}

/// 픽셀 사각형 [x0, y0, x1, y1) (물리 픽셀, 왼쪽 위 원점).
pub type Rect = [usize; 4];

/// 띠 버퍼 하나. CGImage가 이 버퍼를 복사 없이 가리키는 동안(`busy`)은 건드리지 않는다.
struct PoolBuf {
    busy: AtomicBool,
    px: UnsafeCell<Vec<u32>>,
    /// 이 버퍼에 지난번에 그린 영역. 다음에 쓸 때 이 영역만 지운다.
    dirty: UnsafeCell<Vec<Rect>>,
}

// SAFETY: `px`와 `dirty`는 메인 스레드에서 `busy`가 false일 때만 만진다. 다른 스레드(provider 해제)는
// `busy`만 바꾼다.
unsafe impl Sync for PoolBuf {}
unsafe impl Send for PoolBuf {}

/// 방식 (a) `--present strip`: 띠 전체를 CGImage 하나로 만들어 CALayer 하나의 `contents`에 넣는다.
///
/// softbuffer 0.4.8의 macOS 백엔드는 CGImage를 `kCGImageAlphaNoneSkipFirst`로 만들어 알파를 버린다
/// (투명 창이 검게 칠해진다). 그래서 같은 방식을 쓰되 premultiplied 알파로 만든다.
/// Task 5와 달리 매 프레임 버퍼를 새로 만들거나 복사하지 않는다. 버퍼 몇 개를 돌려 쓰고(CA가 놓아준 것만),
/// 띠 전체를 지우지 않고 그 버퍼에 지난번 그린 사각형만 지운다.
pub struct StripPresenter {
    root: Retained<CALayer>,
    layer: Retained<CALayer>,
    color_space: CFRetained<CGColorSpace>,
    pool: Vec<Arc<PoolBuf>>,
}

impl StripPresenter {
    pub fn new(window: &Window) -> Self {
        let root = root_layer(window);
        let layer = CALayer::new();
        layer.setAnchorPoint(CGPoint::new(0.0, 0.0));
        root.addSublayer(&layer);
        let color_space = CGColorSpace::new_device_rgb().expect("device RGB");
        Self { root, layer, color_space, pool: Vec::new() }
    }

    /// 놀고 있는 버퍼 하나를 골라 `draw(픽셀, 지난번 그린 사각형 목록)`로 그리게 하고 띄운다.
    /// `draw`는 목록의 사각형을 지우고, 새로 그린 사각형으로 목록을 바꿔야 한다.
    pub fn present(&mut self, w: usize, h: usize, scale: f64, draw: impl FnOnce(&mut [u32], &mut Vec<Rect>)) {
        unsafe extern "C-unwind" fn release(info: *mut c_void, _data: NonNull<c_void>, _size: usize) {
            // SAFETY: 아래 Arc::into_raw로 넘긴 그 포인터다.
            let buf = unsafe { Arc::from_raw(info.cast::<PoolBuf>().cast_const()) };
            buf.busy.store(false, Ordering::Release);
        }
        // 크기가 바뀌면(화면 변경) 놀고 있는 옛 버퍼는 버린다.
        self.pool.retain(|b| b.busy.load(Ordering::Acquire) || unsafe { (*b.px.get()).len() } == w * h);
        let buf = match self.pool.iter().find(|b| !b.busy.load(Ordering::Acquire)) {
            Some(b) => b.clone(),
            None => {
                let b = Arc::new(PoolBuf {
                    busy: AtomicBool::new(false),
                    px: UnsafeCell::new(vec![0; w * h]),
                    dirty: UnsafeCell::new(Vec::new()),
                });
                self.pool.push(b.clone());
                eprintln!("strip: pool buffers = {} ({}x{})", self.pool.len(), w, h);
                b
            }
        };
        buf.busy.store(true, Ordering::Release);
        // SAFETY: busy를 방금 켰고 메인 스레드다. CA는 아직 이 버퍼를 가리키는 이미지를 갖고 있지 않다.
        let (px, dirty) = unsafe { (&mut *buf.px.get(), &mut *buf.dirty.get()) };
        draw(px, dirty);
        let data = px.as_ptr();
        let info = Arc::into_raw(buf).cast_mut().cast::<c_void>();
        // SAFETY: release가 불릴 때까지 busy라 버퍼를 바꾸지 않는다.
        let image = unsafe { image_from(&self.color_space, data, (w, h, w), info, release) };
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

/// 방식 (b)의 contents를 바꾸는 법.
#[derive(Clone, Copy, PartialEq)]
pub enum LayerMode {
    /// `--present layers`: `contents`는 그 펫의 시트 전체 CGImage(처음에 한 번), 매 프레임 `contentsRect`(시트 안
    /// 프레임 위치)만 바꾼다.
    Sheet,
    /// `--present frames`: 매 프레임 그 프레임만 잘라 낸 CGImage(`CGImageCreateWithImageInRect`)를 새로 만들어
    /// `contents`로 넣는다.
    SubImage,
    /// `--present cells`: 시작할 때 프레임마다 CGImage를 하나씩 만들어 두고(시트 버퍼 안을 stride로 가리킴,
    /// 픽셀 복사 없음) 매 프레임 그중 하나를 `contents`로 넣는다.
    Cells,
    /// `--present surfaces`: 시트를 펫마다 IOSurface 하나에 복사해 `contents`로 넣고(WindowServer와 같은 메모리를
    /// 나눠 쓴다), 매 프레임 `contentsRect`만 바꾼다. 앱 쪽 시트 사본은 필요 없다.
    Surface,
}

/// premultiplied ARGB(메모리상 BGRA) 픽셀을 새 IOSurface에 복사한다.
fn surface_from(px: &[u32], w: usize, h: usize) -> CFRetained<IOSurfaceRef> {
    let num = |v: i32| CFNumber::new_i32(v);
    // SAFETY: IOSurface 속성 키는 IOSurface 프레임워크의 상수 문자열이다.
    let keys: [&CFString; 4] =
        unsafe { [kIOSurfaceWidth, kIOSurfaceHeight, kIOSurfaceBytesPerElement, kIOSurfacePixelFormat] };
    let vals = [num(w as i32), num(h as i32), num(4), num(i32::from_be_bytes(*b"BGRA"))];
    let vals: Vec<&CFNumber> = vals.iter().map(|v| &**v).collect();
    let props = CFDictionary::<CFString, CFNumber>::from_slices(&keys, &vals);
    // SAFETY: 속성 사전의 키와 값 형식이 IOSurfaceCreate가 기대하는 것과 맞다.
    let surf = unsafe { IOSurfaceRef::new(props.as_opaque()) }.expect("IOSurfaceCreate");
    // SAFETY: lock과 unlock 사이에서만 base address에 쓴다. 줄 간격은 bytes_per_row를 따른다.
    unsafe {
        surf.lock(IOSurfaceLockOptions::empty(), ptr::null_mut());
        let base = surf.base_address().cast::<u8>().as_ptr();
        let bpr = surf.bytes_per_row();
        for y in 0..h {
            ptr::copy_nonoverlapping(px[y * w..].as_ptr().cast::<u8>(), base.add(y * bpr), w * 4);
        }
        surf.unlock(IOSurfaceLockOptions::empty(), ptr::null_mut());
    }
    surf
}

/// 방식 (b): 펫마다 작은 CALayer를 두고 `frame`(펫 위치)과 내용만 바꾼다. 픽셀을 그리지 않는다.
/// 바꾸는 것은 모두 한 CATransaction에 넣고 암묵 애니메이션(actions)을 끈다.
pub struct PetLayers {
    root: Retained<CALayer>,
    layers: Vec<Retained<CALayer>>,
    mode: LayerMode,
    /// `SubImage`: 펫마다 시트 전체 CGImage(잘라 낼 원본).
    sheets: Vec<CFRetained<CGImage>>,
    /// `Cells`: 펫마다 프레임별 CGImage.
    cells: Vec<Vec<CFRetained<CGImage>>>,
    /// 시트 크기(픽셀). 모든 펫이 같은 배치다.
    sheet: (usize, usize),
    /// layer 좌표의 y가 아래에서 위로 가는가(루트 layer가 뒤집혀 있지 않으면). contentsRect도 같이 따른다.
    rect_from_bottom: bool,
}

impl PetLayers {
    /// `sheets[i]`: i번 펫의 시트(premultiplied ARGB). `frames`: 시트 안 프레임 [x, y, w, h] 픽셀.
    /// CGImage마다 Arc를 하나 잡고 있다가 provider가 해제될 때 놓는다(픽셀 복사 없음).
    pub fn new(
        window: &Window,
        sheets: &[Arc<[u32]>],
        sheet: (usize, usize),
        frames: &[[usize; 4]],
        mode: LayerMode,
    ) -> Self {
        unsafe extern "C-unwind" fn release(info: *mut c_void, _data: NonNull<c_void>, _size: usize) {
            // SAFETY: 아래에서 Box::into_raw로 넘긴 Arc다.
            drop(unsafe { Box::from_raw(info.cast::<Arc<[u32]>>()) });
        }
        let root = root_layer(window);
        let cs = CGColorSpace::new_device_rgb().expect("device RGB");
        // SAFETY: Arc가 살아 있는 동안 시트 픽셀은 바뀌지 않는다(불변). 범위는 시트 안이다.
        let image = |px: &Arc<[u32]>, [x, y, w, h]: [usize; 4]| unsafe {
            let info = Box::into_raw(Box::new(px.clone())).cast::<c_void>();
            image_from(&cs, px.as_ptr().add(y * sheet.0 + x), (w, h, sheet.0), info, release)
        };
        let (mut whole, mut cells) = (Vec::new(), Vec::new());
        let layers = sheets
            .iter()
            .map(|px| {
                assert_eq!(px.len(), sheet.0 * sheet.1);
                let l = CALayer::new();
                l.setAnchorPoint(CGPoint::new(0.0, 0.0));
                // SAFETY: kCAFilterNearest는 QuartzCore의 상수 문자열이다.
                l.setMagnificationFilter(unsafe { kCAFilterNearest });
                l.setMinificationFilter(unsafe { kCAFilterNearest });
                match mode {
                    LayerMode::Sheet => {
                        let img = image(px, [0, 0, sheet.0, sheet.1]);
                        // SAFETY: contents에는 CGImage를 넣을 수 있다.
                        unsafe { l.setContents(Some(img.as_ref())) };
                    }
                    LayerMode::SubImage => whole.push(image(px, [0, 0, sheet.0, sheet.1])),
                    LayerMode::Cells => cells.push(frames.iter().map(|&f| image(px, f)).collect()),
                    LayerMode::Surface => {
                        let surf = surface_from(px, sheet.0, sheet.1);
                        let obj: &AnyObject = (*surf).as_ref();
                        // SAFETY: contents에는 IOSurface를 넣을 수 있다(CALayer 문서).
                        unsafe { l.setContents(Some(obj)) };
                    }
                }
                l.setHidden(true);
                root.addSublayer(&l);
                l
            })
            .collect();
        let rect_from_bottom = !root.isGeometryFlipped();
        eprintln!(
            "layers: root geometryFlipped={} contentsAreFlipped={}",
            root.isGeometryFlipped(),
            root.contentsAreFlipped()
        );
        Self { root, layers, mode, sheets: whole, cells, sheet, rect_from_bottom }
    }

    /// 펫마다 (띠 기준 위치·크기 pt, 왼쪽 위 원점, 시트 안 프레임 [x, y, w, h] 픽셀, 프레임 번호).
    pub fn update(&self, pets: &[(CGRect, [usize; 4], usize)]) {
        let strip_h = self.root.bounds().size.height;
        let (sw, sh) = (self.sheet.0 as f64, self.sheet.1 as f64);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        for (i, (l, &(r, f, k))) in self.layers.iter().zip(pets).enumerate() {
            let y = if self.rect_from_bottom { strip_h - r.origin.y - r.size.height } else { r.origin.y };
            l.setFrame(CGRect::new(CGPoint::new(r.origin.x, y), r.size));
            match self.mode {
                LayerMode::Sheet | LayerMode::Surface => {
                    let (fx, fy, fw, fh) = (f[0] as f64 / sw, f[1] as f64 / sh, f[2] as f64 / sw, f[3] as f64 / sh);
                    let fy = if self.rect_from_bottom { 1.0 - fy - fh } else { fy };
                    l.setContentsRect(CGRect::new(CGPoint::new(fx, fy), CGSize::new(fw, fh)));
                }
                LayerMode::SubImage => {
                    let rect = CGRect::new(
                        CGPoint::new(f[0] as f64, f[1] as f64),
                        CGSize::new(f[2] as f64, f[3] as f64),
                    );
                    let sub = CGImage::with_image_in_rect(Some(&self.sheets[i]), rect).expect("sub image");
                    // SAFETY: contents에는 CGImage를 넣을 수 있다.
                    unsafe { l.setContents(Some(sub.as_ref())) };
                }
                LayerMode::Cells => {
                    // SAFETY: contents에는 CGImage를 넣을 수 있다.
                    unsafe { l.setContents(Some(self.cells[i][k].as_ref())) };
                }
            }
            l.setHidden(false);
        }
        CATransaction::commit();
    }
}

/// 확인용: 창 view의 layer 트리를 프로세스 안에서(`renderInContext`) 그려 premultiplied ARGB 픽셀로 돌려준다.
/// 화면 기록 권한이 없어도 된다. 결과의 위아래는 CG 좌표계 그대로라 방식끼리 비교하는 데만 쓴다.
pub fn snapshot(window: &Window, scale: f64) -> (Vec<u32>, usize, usize) {
    let root = root_layer(window);
    let b = root.bounds();
    let (w, h) = ((b.size.width * scale) as usize, (b.size.height * scale) as usize);
    let mut px = vec![0u32; w * h];
    let cs = CGColorSpace::new_device_rgb().expect("device RGB");
    // SAFETY: px는 이 함수 안에서 살아 있고 크기·stride가 맞다.
    let ctx = unsafe {
        CGBitmapContextCreate(px.as_mut_ptr().cast(), w, h, 8, w * 4, Some(&cs), premultiplied_info().0)
    }
    .expect("CGBitmapContext");
    CGContext::scale_ctm(Some(&ctx), scale, scale);
    root.renderInContext(&ctx);
    drop(ctx);
    (px, w, h)
}
