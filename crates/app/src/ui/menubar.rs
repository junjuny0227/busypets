//! 메뉴바 아이템 (계획 4 Task 8). `tray-icon`(메뉴는 `muda`)으로 템플릿 아이콘과 제목을 띄우고,
//! `menu_model`의 모델을 실제 메뉴로 그린다. NSStatusItem을 objc2로 직접 만들지 않는다.
//!
//! - macOS에서는 이벤트 루프가 돈 뒤 메인 스레드에서 만들어야 하므로 winit
//!   `new_events(StartCause::Init)`에서 [`MenuBar::new`]를 부른다.
//! - 갱신(계획 1 질문 6): 열린 메뉴에서도 `set_text`로 행이 바로 바뀐다. snapshot이 바뀔 때와 1초
//!   tick마다 [`MenuBar::update`]에 새 모델을 넘긴다. 앞 모델과 비교해 바뀐 행만 고치고, 행 수가 바뀌면
//!   메뉴를 다시 만든다.
//! - 다시 만들면 앞 `muda::Menu`가 drop되며 `cancelTrackingWithoutAnimation`을 불러 열린 메뉴가 닫힌다
//!   (화면 확인 2026-12-16). 그래서 메뉴가 열려 있는 동안은 다시 만들지 않고 제자리 고침만 한 뒤, 닫힐 때
//!   다시 만든다([`menu_model::plan`]). 열림·닫힘은 `NSMenuDidBeginTrackingNotification`·
//!   `NSMenuDidEndTrackingNotification`으로 안다. muda가 NSMenu delegate를 이미 쓰므로 delegate는
//!   바꾸지 않는다.
//! - 체크 항목은 `muda`가 누를 때 스스로 체크를 뒤집는다. 실제 상태는 모델이 정하므로 갱신 때마다
//!   모든 체크를 모델 값으로 다시 맞춘다.
//! - 세션 행의 색 점은 NSMenuItem의 상태 이미지(`onStateImage`, 체크 표시 자리)로 그린다. macOS 27.2에서
//!   메뉴 항목 `image`(muda `IconMenuItem`)는 켜진 행이어도 그려지지 않았고, 상태 이미지는 꺼진 행에서도
//!   색 그대로 보였다(2026-12-16 화면 확인). muda는 NSMenuItem을 내주지 않으므로 메뉴의 순번으로 찾는다.
#![cfg(target_os = "macos")]

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::Path;
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSBitmapImageRep, NSColorSpace, NSControlStateValueOn, NSDeviceRGBColorSpace, NSImage, NSMenu,
    NSMenuDidBeginTrackingNotification, NSMenuDidEndTrackingNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObject, NSSize};

use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers};
use tray_icon::menu::{
    CheckMenuItem, ContextMenu, IsMenuItem, Menu, MenuEvent, MenuEventHandler,
    MenuItem as TextItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use super::menu_model::{self, MenuId, MenuItem, MenuModel, MenuPlan};

/// 세션 행 색 점의 크기(pt). 2배율 픽셀로 그린다.
const DOT_PT: usize = 12;
/// 팔레트에 없는 색 번호의 점 색.
const DOT_FALLBACK: u32 = 0x8a8a8a;
/// 충돌 카드 세부 행의 들여쓰기.
const DETAIL_INDENT: &str = "    ";

/// 모델 행 하나에 대응하는 muda 항목.
enum Row {
    /// Header, Action
    Text(TextItem),
    /// Conflict: 제목 행과 세부 행
    Pair(TextItem, TextItem),
    /// Session: 한 줄. 색 점은 [`MenuBar::sync_dots`]가 상태 이미지로 넣는다.
    Session(TextItem),
    Check(CheckMenuItem),
    Sub(Submenu, Vec<Row>),
    /// 구분선(고칠 것이 없다. 항목은 메뉴가 들고 있다)
    Sep,
}

/// [`TrackingObserver`]의 상태.
struct TrackingIvars {
    /// 지금 메뉴바 아이템에 달린 NSMenu. 다른 메뉴의 알림은 무시한다.
    menu: Cell<*const c_void>,
    open: Cell<bool>,
    on_open: RefCell<Option<Box<dyn Fn()>>>,
    on_close: RefCell<Option<Box<dyn Fn()>>>,
}

define_class!(
    // SAFETY: NSObject는 하위 클래스 제약이 없다. ivar는 메인 스레드에서만 읽는다(MainThreadOnly).
    // 메뉴 알림은 메뉴를 추적하는 메인 스레드에서 온다.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BusypetsMenuTrackingObserver"]
    #[ivars = TrackingIvars]
    struct TrackingObserver;

    unsafe impl NSObjectProtocol for TrackingObserver {}

    impl TrackingObserver {
        #[unsafe(method(menuDidBeginTracking:))]
        fn did_begin(&self, note: &NSNotification) {
            if self.is_ours(note) {
                self.ivars().open.set(true);
                if let Some(f) = &*self.ivars().on_open.borrow() {
                    f();
                }
            }
        }

        #[unsafe(method(menuDidEndTracking:))]
        fn did_end(&self, note: &NSNotification) {
            if self.is_ours(note) {
                self.ivars().open.set(false);
                if let Some(f) = &*self.ivars().on_close.borrow() {
                    f();
                }
            }
        }
    }
);

impl TrackingObserver {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TrackingIvars {
            menu: Cell::new(std::ptr::null()),
            open: Cell::new(false),
            on_open: RefCell::new(None),
            on_close: RefCell::new(None),
        });
        // SAFETY: NSObject의 지정 초기화 메서드다.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: 두 selector는 위에서 `NSNotification` 하나를 받는 메서드로 정의했다. 관찰자는
        // `MenuBar`의 drop에서 지운다.
        unsafe {
            center.addObserver_selector_name_object(
                &this,
                sel!(menuDidBeginTracking:),
                Some(NSMenuDidBeginTrackingNotification),
                None,
            );
            center.addObserver_selector_name_object(
                &this,
                sel!(menuDidEndTracking:),
                Some(NSMenuDidEndTrackingNotification),
                None,
            );
        }
        this
    }

    fn is_ours(&self, note: &NSNotification) -> bool {
        note.object()
            .is_some_and(|o| Retained::as_ptr(&o).cast::<c_void>() == self.ivars().menu.get())
    }
}

/// 메뉴바 아이템과 그 메뉴.
pub struct MenuBar {
    tray: TrayIcon,
    rows: Vec<Row>,
    /// 지금 메뉴에 보이는 모델(`rows`와 구조가 같다).
    shown: MenuModel,
    /// 메뉴가 열려 있어 미룬 새 모델. 닫히면 이것으로 다시 만든다.
    pending: Option<MenuModel>,
    title: String,
    /// 에이전트 색 번호 → 점 이미지. 펫 팩 에이전트 팔레트의 본체 색(`0xRRGGBB`)으로 그린다.
    dots: Vec<Retained<NSImage>>,
    /// 팔레트에 없는 색 번호의 점.
    dot_fallback: Retained<NSImage>,
    /// `rows`가 붙은 최상위 NSMenu(색 점을 넣을 NSMenuItem을 찾는다).
    ns_menu: Retained<NSMenu>,
    tracking: Retained<TrackingObserver>,
}

impl Drop for MenuBar {
    fn drop(&mut self) {
        // SAFETY: `TrackingObserver::new`에서 등록한 관찰자를 지운다.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(&self.tracking) };
    }
}

impl MenuBar {
    /// 메뉴바 아이템을 만든다. `icon_png`는 RGBA8 템플릿 아이콘(`assets/icons/menubar-template@2x.png`,
    /// 2배율로 그린다). 메인 스레드에서, 이벤트 루프가 돈 뒤(`StartCause::Init`)에 부른다.
    pub fn new(
        icon_png: &Path,
        title: &str,
        model: MenuModel,
        dot_colors: Vec<u32>,
    ) -> Result<MenuBar, String> {
        let mtm = MainThreadMarker::new().ok_or("메뉴바는 메인 스레드에서 만든다")?;
        let icon = load_template_icon(icon_png)?;
        let menu = Menu::new();
        let rows = build_rows(&model.items, &|item| menu.append(item))?;
        let ns_menu = retain_ns_menu(&menu)?;
        let tracking = TrackingObserver::new(mtm);
        tracking.ivars().menu.set(menu.ns_menu());
        let tray = TrayIconBuilder::new()
            .with_icon_templated(icon)
            .with_title(title)
            .with_menu(Box::new(menu))
            .build()
            .map_err(|e| format!("메뉴바 아이템을 만들지 못함: {e}"))?;
        let bar = MenuBar {
            tray,
            rows,
            shown: model,
            pending: None,
            title: title.to_string(),
            dots: dot_colors.iter().map(|&rgb| dot_image(rgb)).collect(),
            dot_fallback: dot_image(DOT_FALLBACK),
            ns_menu,
            tracking,
        };
        bar.sync_dots();
        Ok(bar)
    }

    /// 메뉴가 열릴 때 부를 함수. 조립 쪽은 여기서 메인 루프를 깨워 메뉴에만 보이는 값(연결 상태, 로그인 항목)을
    /// 다시 읽는다. 알림 안에서 바로 메뉴를 바꾸지 않는다.
    pub fn set_open_handler(&self, f: impl Fn() + 'static) {
        *self.tracking.ivars().on_open.borrow_mut() = Some(Box::new(f));
    }

    /// 메뉴가 닫힐 때 부를 함수. 조립 쪽은 여기서 메인 루프를 깨워 미룬 갱신([`MenuBar::needs_flush`])을
    /// 넣는다. 알림 안에서 바로 메뉴를 바꾸지 않는다(아직 추적이 끝나는 중이다).
    pub fn set_close_handler(&self, f: impl Fn() + 'static) {
        *self.tracking.ivars().on_close.borrow_mut() = Some(Box::new(f));
    }

    /// 메뉴가 열려 있는가.
    pub fn is_open(&self) -> bool {
        self.tracking.ivars().open.get()
    }

    /// 열려 있는 동안 미룬 구조 변경이 있고 메뉴가 닫혔다. [`MenuBar::update`]를 부르면 다시 만든다.
    pub fn needs_flush(&self) -> bool {
        self.pending.is_some() && !self.is_open()
    }

    /// 메뉴 동작을 받을 함수. 정보 행처럼 동작이 없는 행은 부르지 않는다.
    /// 조립 쪽은 여기서 `EventLoopProxy::send_event`로 메인 루프에 넘긴다.
    pub fn set_handler(f: impl Fn(MenuId) + Send + Sync + 'static) {
        let handler: MenuEventHandler = Arc::new(move |e: MenuEvent| {
            if let Some(id) = MenuId::from_key(e.id().as_ref()) {
                f(id);
            }
        });
        MenuEvent::set_event_handler(Some(handler));
    }

    /// 제목과 메뉴를 새 모델로 고친다. 구조가 같으면 바뀐 행만 고친다. 구조가 바뀌면 메뉴가 닫혀 있을 때만
    /// 다시 만들고, 열려 있으면 남아 있는 행만 제자리에서 고친 뒤 닫힐 때까지 미룬다.
    pub fn update(&mut self, title: &str, model: MenuModel) -> Result<(), String> {
        if title != self.title {
            self.tray.set_title(Some(title));
            self.title = title.to_string();
        }
        match menu_model::plan(&self.shown, &model, self.is_open()) {
            MenuPlan::Rebuild => {
                let menu = Menu::new();
                self.rows = build_rows(&model.items, &|item| menu.append(item))?;
                self.ns_menu = retain_ns_menu(&menu)?;
                self.tracking.ivars().menu.set(menu.ns_menu());
                self.tray.set_menu(Some(Box::new(menu)));
                self.shown = model;
                self.pending = None;
            }
            MenuPlan::Patch(paths) => {
                for path in &paths {
                    if let (Some(row), Some(item)) = (self.row_at(path), item_at(&model, path)) {
                        apply(row, item);
                    }
                }
                self.shown = model;
                self.pending = None;
            }
            MenuPlan::Defer(pairs) => {
                for (old, new) in &pairs {
                    let Some(item) = item_at(&model, new) else {
                        continue;
                    };
                    if let Some(row) = self.row_at(old) {
                        apply(row, item);
                    }
                    if let Some(slot) = item_at_mut(&mut self.shown, old) {
                        *slot = item.clone();
                    }
                }
                self.pending = Some(model);
            }
        }
        sync_checks(&self.rows, &self.shown.items);
        self.sync_dots();
        Ok(())
    }

    /// 세션 점 색(`0xRRGGBB`, 에이전트 색 번호 순)을 바꾼다(펫 종류를 바꿨을 때). 지금 행에 곧바로 넣는다.
    pub fn set_dot_colors(&mut self, colors: &[u32]) {
        self.dots = colors.iter().map(|&rgb| dot_image(rgb)).collect();
        self.sync_dots();
    }

    /// 세션 행마다 지금 보이는 모델의 색 점을 상태 이미지로 넣는다. 세션 행은 최상위에만 있다.
    fn sync_dots(&self) {
        let mut index = 0;
        for (row, item) in self.rows.iter().zip(&self.shown.items) {
            if let (Row::Session(_), MenuItem::Session { color, .. }) = (row, item) {
                let dot = self.dots.get(*color as usize).unwrap_or(&self.dot_fallback);
                if let Some(ns_item) = self.ns_menu.itemAtIndex(index) {
                    // SAFETY: 이미지는 `MenuBar`가 들고 있고 NSMenuItem은 이미지를 retain한다.
                    unsafe { ns_item.setOnStateImage(Some(dot)) };
                    ns_item.setState(NSControlStateValueOn);
                }
            }
            index += match row {
                Row::Pair(..) => 2,
                _ => 1,
            };
        }
    }

    /// 체크를 지금 보이는 모델 값으로 다시 맞춘다. 메뉴 동작 뒤마다 부른다: 모델이 그대로면(동작이 아무것도
    /// 바꾸지 못했을 때) [`MenuBar::update`]가 불리지 않아 `muda`가 뒤집은 체크가 남는다.
    pub fn resync_checks(&self) {
        sync_checks(&self.rows, &self.shown.items);
    }

    /// 마지막으로 받은 모델(미룬 것이 있으면 그것).
    pub fn model(&self) -> &MenuModel {
        self.pending.as_ref().unwrap_or(&self.shown)
    }

    fn row_at(&self, path: &[usize]) -> Option<&Row> {
        match *path {
            [i] => self.rows.get(i),
            [i, j] => match self.rows.get(i)? {
                Row::Sub(_, rows) => rows.get(j),
                _ => None,
            },
            _ => None,
        }
    }
}

/// 모델 안 경로의 행(최상위 `[i]`, 하위 메뉴 안 `[i, j]`).
fn item_at<'a>(model: &'a MenuModel, path: &[usize]) -> Option<&'a MenuItem> {
    match *path {
        [i] => model.items.get(i),
        [i, j] => match model.items.get(i)? {
            MenuItem::Submenu { items, .. } => items.get(j),
            _ => None,
        },
        _ => None,
    }
}

fn item_at_mut<'a>(model: &'a mut MenuModel, path: &[usize]) -> Option<&'a mut MenuItem> {
    match *path {
        [i] => model.items.get_mut(i),
        [i, j] => match model.items.get_mut(i)? {
            MenuItem::Submenu { items, .. } => items.get_mut(j),
            _ => None,
        },
        _ => None,
    }
}

/// 같은 모양의 행에 새 문구·상태를 넣는다(세션 행의 색 점은 [`MenuBar::sync_dots`]).
fn apply(row: &Row, item: &MenuItem) {
    match (row, item) {
        (Row::Text(t), MenuItem::Header(text)) => t.set_text(text),
        (Row::Text(t), MenuItem::Action { label, enabled, .. }) => {
            t.set_text(label);
            t.set_enabled(*enabled);
        }
        (Row::Pair(a, b), MenuItem::Conflict { title, detail }) => {
            a.set_text(title);
            b.set_text(format!("{DETAIL_INDENT}{detail}"));
        }
        (Row::Session(t), MenuItem::Session { text, detail, .. }) => {
            t.set_text(session_line(text, detail));
        }
        (
            Row::Check(c),
            MenuItem::Toggle {
                label,
                checked,
                enabled,
                ..
            },
        ) => {
            c.set_text(label);
            c.set_checked(*checked);
            c.set_enabled(*enabled);
        }
        (Row::Sub(s, _), MenuItem::Submenu { label, .. }) => s.set_text(label),
        _ => {}
    }
}

/// muda는 누른 체크 항목을 스스로 뒤집는다. 모델 값으로 다시 맞춘다.
fn sync_checks(rows: &[Row], items: &[MenuItem]) {
    for (row, item) in rows.iter().zip(items) {
        match (row, item) {
            (Row::Check(c), MenuItem::Toggle { checked, .. }) if c.is_checked() != *checked => {
                c.set_checked(*checked);
            }
            (Row::Sub(_, rows), MenuItem::Submenu { items, .. }) => sync_checks(rows, items),
            _ => {}
        }
    }
}

fn session_line(text: &str, detail: &str) -> String {
    format!("{text} — {detail}")
}

type Append<'a> = dyn Fn(&dyn IsMenuItem) -> tray_icon::menu::Result<()> + 'a;

/// 모델 행들을 만들어 `append`로 붙인다. 정보 행(Header, Conflict, Session)은 누를 수 없게 둔다.
fn build_rows(items: &[MenuItem], append: &Append) -> Result<Vec<Row>, String> {
    let err = |e: tray_icon::menu::Error| format!("메뉴 항목을 붙이지 못함: {e}");
    let mut rows = Vec::with_capacity(items.len());
    for item in items {
        let row = match item {
            MenuItem::Header(text) => {
                let t = TextItem::new(text, false, None);
                append(&t).map_err(err)?;
                Row::Text(t)
            }
            MenuItem::Conflict { title, detail } => {
                let a = TextItem::new(title, false, None);
                let b = TextItem::new(format!("{DETAIL_INDENT}{detail}"), false, None);
                append(&a).map_err(err)?;
                append(&b).map_err(err)?;
                Row::Pair(a, b)
            }
            MenuItem::Session { text, detail, .. } => {
                let t = TextItem::new(session_line(text, detail), false, None);
                append(&t).map_err(err)?;
                Row::Session(t)
            }
            MenuItem::Toggle {
                id,
                label,
                checked,
                enabled,
            } => {
                let c = CheckMenuItem::with_id(id.key(), label, *enabled, *checked, None);
                append(&c).map_err(err)?;
                Row::Check(c)
            }
            MenuItem::Action { id, label, enabled } => {
                // "설정…"은 macOS 관례대로 ⌘,(메뉴가 열려 있을 때).
                let accel = (*id == MenuId::OpenSettings)
                    .then(|| Accelerator::new(Modifiers::META, Code::Comma));
                let t = TextItem::with_id(id.key(), label, *enabled, accel);
                append(&t).map_err(err)?;
                Row::Text(t)
            }
            MenuItem::Submenu { label, items } => {
                let s = Submenu::new(label, true);
                let children = build_rows(items, &|child| s.append(child))?;
                append(&s).map_err(err)?;
                Row::Sub(s, children)
            }
            MenuItem::Separator => {
                let p = PredefinedMenuItem::separator();
                append(&p).map_err(err)?;
                Row::Sep
            }
        };
        rows.push(row);
    }
    Ok(rows)
}

/// muda `Menu` 뒤의 NSMenu를 retain한다.
fn retain_ns_menu(menu: &Menu) -> Result<Retained<NSMenu>, String> {
    // SAFETY: muda의 macOS `ns_menu`는 그 메뉴가 들고 있는 NSMenu 포인터다.
    unsafe { Retained::retain(menu.ns_menu().cast::<NSMenu>()) }
        .ok_or_else(|| "메뉴의 NSMenu가 없음".to_string())
}

/// 에이전트 색 점(가장자리를 부드럽게 한 원, sRGB `0xRRGGBB`). 2배율 픽셀로 그린다.
fn dot_image(rgb: u32) -> Retained<NSImage> {
    let [_, r, g, b] = rgb.to_be_bytes();
    let n = DOT_PT * 2;
    let c = (n as f32 - 1.0) / 2.0;
    let radius = n as f32 / 2.0 - 2.0;
    let size = NSSize::new(DOT_PT as f64, DOT_PT as f64);
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    // SAFETY: planes가 null이면 NSBitmapImageRep이 버퍼를 스스로 잡는다. 크기 값은 상수다.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            n as isize,
            n as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            (n * 4) as isize,
            32,
        )
    };
    let Some(rep) = rep else {
        return image;
    };
    let data = rep.bitmapData();
    if data.is_null() {
        return image;
    }
    // SAFETY: 위에서 n×n, 픽셀당 4바이트, 행 n*4바이트로 만든 버퍼다.
    let px = unsafe { std::slice::from_raw_parts_mut(data, n * n * 4) };
    for y in 0..n {
        for x in 0..n {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let a = (radius + 0.5 - d).clamp(0.0, 1.0);
            // 기본 형식은 알파를 미리 곱한 RGBA다.
            let pm = |v: u8| (v as f32 * a).round() as u8;
            px[(y * n + x) * 4..][..4].copy_from_slice(&[
                pm(r),
                pm(g),
                pm(b),
                (a * 255.0).round() as u8,
            ]);
        }
    }
    // 팔레트 값은 sRGB다. 장치 RGB로 둔 채 그리면 색이 달라진다.
    let rep = rep
        .bitmapImageRepByRetaggingWithColorSpace(&NSColorSpace::sRGBColorSpace())
        .unwrap_or(rep);
    rep.setSize(size);
    image.addRepresentation(&rep);
    image
}

/// RGBA8 PNG 템플릿 아이콘을 2배율 아이콘으로 읽는다(템플릿은 알파만 쓴다).
fn load_template_icon(path: &Path) -> Result<Icon, String> {
    let head = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // PNG IHDR: 8바이트 서명 + 길이 4 + "IHDR" 4 뒤에 너비, 높이(big endian).
    let (w, h) = match head.get(16..24) {
        Some(b) if head.starts_with(b"\x89PNG\r\n\x1a\n") => (
            u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            u32::from_be_bytes([b[4], b[5], b[6], b[7]]),
        ),
        _ => return Err(format!("{}: PNG가 아님", path.display())),
    };
    let mut bgra = vec![0u8; w as usize * h as usize * 4];
    pet_render::decode_into(path, &mut bgra, w as usize * 4).map_err(|e| e.to_string())?;
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    Icon::from_rgba_with_scale(bgra, w, h, 2.0).map_err(|e| format!("{}: {e}", path.display()))
}
