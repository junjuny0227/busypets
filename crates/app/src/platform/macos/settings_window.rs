//! 설정 창 (2026-12-16 사용자 결정: "설정…"은 `config.toml`을 편집기로 여는 대신 이 창을 연다).
//!
//! 탭 셋(일반·에이전트·고급)을 둔 보통 NSWindow 하나를 만들어 다시 쓴다(닫아도 앱은 끝나지 않는다).
//! 값은 `ui::settings_model::SettingsView`로 받고, 조작은 `SettingsAction`으로 `sink`에 넘긴다(앱이
//! 이벤트 루프 한 곳에서 설정을 바꾼다). 앱은 accessory 정책이라 창을 띄울 때 앱을 활성화하고, 닫히면
//! 그 전에 앞에 있던 앱을 다시 앞으로 돌린다(알림창과 같은 방식). 기본 메뉴가 없어 ⌘W와 편집 단축키
//! (⌘X·⌘C·⌘V·⌘A·⌘Z·⇧⌘Z)는 창이 직접 받는다. 오버레이 패널은 그대로 key 창이 될 수 없다.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSBackingStoreType, NSButton, NSColor,
    NSControl, NSEvent, NSEventModifierFlags, NSFont, NSPopUpButton, NSResponder,
    NSRunningApplication, NSScrollView, NSTabView, NSTabViewDelegate, NSTabViewItem,
    NSTextDelegate, NSTextField, NSTextView, NSTextViewDelegate, NSView, NSWindow,
    NSWindowDelegate, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSNotification, NSObject, NSPoint, NSRect, NSSize, NSString};
use pet_core::event::AgentId;
use pet_engine::SizeStep;

use crate::l10n::{Lang, Msg, size_label, tr};
use crate::ui::menu_model::PET_TYPES;
use crate::ui::settings_model::{ListField, SettingsAction, SettingsView};

/// 창 안쪽 크기(pt).
const WIDTH: f64 = 540.0;
const HEIGHT: f64 = 470.0;
/// 일반 탭의 이름 칸 너비(오른쪽 정렬)와 조작 칸 시작.
const LABEL_W: f64 = 170.0;
const CONTROL_X: f64 = 182.0;
const MARGIN: f64 = 20.0;
const BUTTON_W: f64 = 120.0;

// `NSControlStateValueOn`/`Off`.
const STATE_ON: isize = 1;
const STATE_OFF: isize = 0;

// 조작 tag.
const TAG_PET: isize = 1;
const TAG_PET_SIZE: isize = 2;
const TAG_TEXT_SIZE: isize = 3;
const TAG_NAME_TAGS: isize = 11;
const TAG_CONFLICT: isize = 12;
const TAG_LOGIN: isize = 13;
const TAG_UPDATE: isize = 14;
const TAG_DISCONNECT_ALL: isize = 21;
const TAG_RESET_BUILD: isize = 22;
const TAG_RESET_IGNORE: isize = 23;
const TAG_OPEN_FILE: isize = 24;
/// 에이전트 단추는 `TAG_AGENT + 순번`.
const TAG_AGENT: isize = 100;

/// 목록 칸 하나.
struct ListControls {
    field: ListField,
    text: Retained<NSTextView>,
    error: Retained<NSTextField>,
    default_tag: Retained<NSTextField>,
    /// 마지막으로 설정에서 채운 글. 설정 값이 이것과 같으면 사용자가 고치던 글(틀린 줄 포함)을 그대로 둔다.
    shown: RefCell<Option<String>>,
}

struct TargetIvars {
    sink: Box<dyn Fn(SettingsAction)>,
    agents: Vec<AgentId>,
    lists: RefCell<Vec<ListControls>>,
    /// 창을 띄우기 전에 앞에 있던 앱(닫을 때 돌려준다).
    before: RefCell<Option<Retained<NSRunningApplication>>>,
}

define_class!(
    // SAFETY: NSObject는 하위 클래스 제약이 없다. ivar는 메인 스레드에서만 읽는다(MainThreadOnly).
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BusypetsSettingsTarget"]
    #[ivars = TargetIvars]
    struct SettingsTarget;

    unsafe impl NSObjectProtocol for SettingsTarget {}

    unsafe impl NSWindowDelegate for SettingsTarget {
        /// 닫기 전에 고치던 목록 칸의 편집을 끝내 저장하고, 그 전에 앞에 있던 앱을 돌려준다.
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, notification: &NSNotification) {
            if let Some(window) = notification
                .object()
                .and_then(|o| o.downcast::<NSWindow>().ok())
            {
                window.makeFirstResponder(None);
            }
            if let Some(prev) = self.ivars().before.borrow_mut().take() {
                // 우리가 앞 앱일 때 넘겨주므로 협조적 활성화(macOS 14+)에서도 듣는다.
                prev.activateWithOptions(NSApplicationActivationOptions::empty());
            }
        }
    }

    unsafe impl NSTextDelegate for SettingsTarget {
        #[unsafe(method(textDidEndEditing:))]
        fn text_did_end_editing(&self, notification: &NSNotification) {
            let Some(object) = notification.object() else {
                return;
            };
            let field = self
                .ivars()
                .lists
                .borrow()
                .iter()
                .find(|l| {
                    std::ptr::eq(
                        Retained::as_ptr(&l.text).cast::<AnyObject>(),
                        Retained::as_ptr(&object).cast::<AnyObject>(),
                    )
                })
                .map(|l| (l.field, l.text.string().to_string()));
            if let Some((field, text)) = field {
                (self.ivars().sink)(SettingsAction::SetList(field, text));
            }
        }
    }

    unsafe impl NSTextViewDelegate for SettingsTarget {}

    unsafe impl NSTabViewDelegate for SettingsTarget {
        /// 탭을 바꾸면 연결 상태와 로그인 항목을 다시 읽는다(계속 보지 않는다).
        #[unsafe(method(tabView:didSelectTabViewItem:))]
        fn did_select_tab(&self, _tab_view: &NSTabView, _item: Option<&NSTabViewItem>) {
            (self.ivars().sink)(SettingsAction::Refresh);
        }
    }

    impl SettingsTarget {
        #[unsafe(method(popupChanged:))]
        fn popup_changed(&self, sender: &NSPopUpButton) {
            let Ok(i) = usize::try_from(sender.indexOfSelectedItem()) else {
                return;
            };
            let action = match sender.tag() {
                TAG_PET => PET_TYPES.get(i).map(|p| SettingsAction::PetType(p.to_string())),
                TAG_PET_SIZE => SizeStep::ALL.get(i).map(|&k| SettingsAction::PetSize(k)),
                TAG_TEXT_SIZE => SizeStep::ALL.get(i).map(|&k| SettingsAction::TextSize(k)),
                _ => None,
            };
            if let Some(action) = action {
                (self.ivars().sink)(action);
            }
        }

        #[unsafe(method(checkChanged:))]
        fn check_changed(&self, sender: &NSButton) {
            // SAFETY: NSButton은 `state`(NSInteger)에 답한다.
            let state: isize = unsafe { msg_send![sender, state] };
            let on = state == STATE_ON;
            let action = match sender.tag() {
                TAG_NAME_TAGS => SettingsAction::NameTags(on),
                TAG_CONFLICT => SettingsAction::ConflictWarnings(on),
                TAG_LOGIN => SettingsAction::LoginItem(on),
                TAG_UPDATE => SettingsAction::UpdateCheck(on),
                _ => return,
            };
            (self.ivars().sink)(action);
        }

        #[unsafe(method(buttonPressed:))]
        fn button_pressed(&self, sender: &NSButton) {
            let tag = sender.tag();
            let action = match tag {
                TAG_DISCONNECT_ALL => SettingsAction::DisconnectAll,
                TAG_RESET_BUILD | TAG_RESET_IGNORE => {
                    let field = if tag == TAG_RESET_BUILD {
                        ListField::BuildPatterns
                    } else {
                        ListField::Ignore
                    };
                    // 고치던 글을 버리고 설정 값(기본값)으로 다시 채우게 한다.
                    if let Some(window) = sender.window() {
                        window.makeFirstResponder(None);
                    }
                    for l in self.ivars().lists.borrow().iter().filter(|l| l.field == field) {
                        *l.shown.borrow_mut() = None;
                        set_error(&l.error, None);
                    }
                    SettingsAction::ResetList(field)
                }
                TAG_OPEN_FILE => SettingsAction::OpenConfigFile,
                t if t >= TAG_AGENT => {
                    match usize::try_from(t - TAG_AGENT)
                        .ok()
                        .and_then(|i| self.ivars().agents.get(i))
                    {
                        Some(&id) => SettingsAction::ToggleAgent(id),
                        None => return,
                    }
                }
                _ => return,
            };
            (self.ivars().sink)(action);
        }
    }
);

define_class!(
    // SAFETY: NSWindow는 하위 클래스 제약이 없다. 메서드 하나만 재정의한다.
    #[unsafe(super(NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BusypetsSettingsWindow"]
    struct SettingsNSWindow;

    unsafe impl NSObjectProtocol for SettingsNSWindow {}

    impl SettingsNSWindow {
        /// 앱에 기본 메뉴가 없어 ⌘W와 편집 단축키를 여기서 받는다.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            // define_class는 `bool` 반환을 마지막 식에서만 바꾸므로 판단은 따로 둔다.
            self.handle_key(event)
        }
    }
);

impl SettingsNSWindow {
    fn handle_key(&self, event: &NSEvent) -> bool {
        if let Some(action) = key_action(event) {
            if action == sel!(performClose:) {
                self.performClose(None);
                return true;
            }
            let app = NSApplication::sharedApplication(self.mtm());
            // SAFETY: 대상이 nil이면 first responder 사슬로 보낸다. 표준 편집 동작이다.
            if unsafe { app.sendAction_to_from(action, None, Some(self)) } {
                return true;
            }
        }
        // SAFETY: 상위 클래스(NSWindow)의 같은 메서드다.
        unsafe { msg_send![super(self), performKeyEquivalent: event] }
    }
}

/// ⌘ 단축키에 맞는 동작.
fn key_action(event: &NSEvent) -> Option<Sel> {
    let flags = event.modifierFlags();
    let device = flags & NSEventModifierFlags::DeviceIndependentFlagsMask;
    if !device.contains(NSEventModifierFlags::Command)
        || device.intersects(NSEventModifierFlags::Control | NSEventModifierFlags::Option)
    {
        return None;
    }
    let shift = device.contains(NSEventModifierFlags::Shift);
    let chars = event
        .charactersIgnoringModifiers()
        .map(|c| c.to_string().to_lowercase())
        .unwrap_or_default();
    // 한글 등 ASCII가 아닌 입력 소스에서는 글자가 `ㅁ`처럼 나온다. 그때는 키 위치(ANSI 배열)로 본다.
    let key = if chars.is_ascii() && !chars.is_empty() {
        chars
    } else {
        match event.keyCode() {
            0 => "a",
            6 => "z",
            7 => "x",
            8 => "c",
            9 => "v",
            13 => "w",
            _ => return None,
        }
        .to_string()
    };
    Some(match (key.as_str(), shift) {
        ("w", false) => sel!(performClose:),
        ("x", false) => sel!(cut:),
        ("c", false) => sel!(copy:),
        ("v", false) => sel!(paste:),
        ("a", false) => sel!(selectAll:),
        ("z", false) => sel!(undo:),
        ("z", true) => sel!(redo:),
        _ => return None,
    })
}

/// 설정 창.
pub struct SettingsWindow {
    mtm: MainThreadMarker,
    window: Retained<SettingsNSWindow>,
    tabs: Retained<NSTabView>,
    target: Retained<SettingsTarget>,
    pet: Retained<NSPopUpButton>,
    pet_size: Retained<NSPopUpButton>,
    text_size: Retained<NSPopUpButton>,
    name_tags: Retained<NSButton>,
    conflict: Retained<NSButton>,
    login: Retained<NSButton>,
    login_note: Retained<NSTextField>,
    update_check: Retained<NSButton>,
    move_hint: Retained<NSTextField>,
    agent_status: Vec<Retained<NSTextField>>,
    agent_buttons: Vec<Retained<NSButton>>,
    disconnect_all: Retained<NSButton>,
}

impl SettingsWindow {
    /// 창을 만든다(아직 띄우지 않는다). 에이전트 줄 수는 `view.agents`로 정한다.
    pub fn new(
        mtm: MainThreadMarker,
        view: &SettingsView,
        lang: Lang,
        sink: Box<dyn Fn(SettingsAction)>,
    ) -> Self {
        let t = |m| tr(m, lang);
        let target = SettingsTarget::alloc(mtm).set_ivars(TargetIvars {
            sink,
            agents: view.agents.iter().map(|a| a.id).collect(),
            lists: RefCell::new(Vec::new()),
            before: RefCell::new(None),
        });
        // SAFETY: NSObject의 지정 초기화 메서드다.
        let target: Retained<SettingsTarget> = unsafe { msg_send![super(target), init] };

        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, HEIGHT));
        let this = SettingsNSWindow::alloc(mtm).set_ivars(());
        // SAFETY: NSWindow의 지정 초기화 메서드다.
        let window: Retained<SettingsNSWindow> = unsafe {
            msg_send![
                super(this),
                initWithContentRect: rect,
                styleMask: NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        // SAFETY: 창은 `SettingsWindow`가 들고 있다. 닫아도 풀지 않고 다시 띄운다.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(t(Msg::SettingsTitle)));
        window.setDelegate(Some(ProtocolObject::from_ref(&*target)));

        let content = NSView::initWithFrame(NSView::alloc(mtm), rect);
        window.setContentView(Some(&content));
        let tabs = NSTabView::initWithFrame(
            NSTabView::alloc(mtm),
            NSRect::new(
                NSPoint::new(12.0, 12.0),
                NSSize::new(WIDTH - 24.0, HEIGHT - 20.0),
            ),
        );
        content.addSubview(&tabs);
        let inner = tabs.contentRect().size;
        let page = |label: Msg| {
            let item = NSTabViewItem::new();
            item.setLabel(&NSString::from_str(t(label)));
            let v = FlippedView::new(mtm, inner);
            item.setView(Some(&v));
            tabs.addTabViewItem(&item);
            v
        };
        let general = page(Msg::TabGeneral);
        let agents_page = page(Msg::TabAgents);
        let advanced = page(Msg::TabAdvanced);
        let w = inner.width;

        // 일반
        let mut y = 22.0;
        let popup_row = |label: Msg, tag: isize, items: &[String], y: f64| {
            let l = label_view(mtm, &format!("{}:", t(label)));
            l.setAlignment(objc2_app_kit::NSTextAlignment::Right);
            place(&general, &l, 0.0, y + 3.0, LABEL_W, 20.0);
            let p = NSPopUpButton::initWithFrame_pullsDown(
                NSPopUpButton::alloc(mtm),
                NSRect::ZERO,
                false,
            );
            for item in items {
                p.addItemWithTitle(&NSString::from_str(item));
            }
            p.setTag(tag);
            set_target(&p, &target, sel!(popupChanged:));
            place(&general, &p, CONTROL_X, y, 180.0, 26.0);
            p
        };
        let pet_items: Vec<String> = view.pet_options.iter().map(|(_, l)| l.clone()).collect();
        let size_items: Vec<String> = SizeStep::ALL
            .iter()
            .map(|&k| size_label(k, lang).to_string())
            .collect();
        let pet = popup_row(Msg::PetType, TAG_PET, &pet_items, y);
        y += 34.0;
        let pet_size = popup_row(Msg::PetSize, TAG_PET_SIZE, &size_items, y);
        y += 34.0;
        let text_size = popup_row(Msg::TextSize, TAG_TEXT_SIZE, &size_items, y);
        y += 48.0;
        let check = |label: Msg, tag: isize, y: f64| {
            // SAFETY: target은 창과 함께 산다(`SettingsWindow`가 들고 있다).
            let b = unsafe {
                NSButton::checkboxWithTitle_target_action(
                    &NSString::from_str(t(label)),
                    Some(&target),
                    Some(sel!(checkChanged:)),
                    mtm,
                )
            };
            b.setTag(tag);
            place(&general, &b, CONTROL_X, y, w - CONTROL_X - MARGIN, 20.0);
            b
        };
        let name_tags = check(Msg::NameTags, TAG_NAME_TAGS, y);
        y += 26.0;
        let conflict = check(Msg::ConflictWarnings, TAG_CONFLICT, y);
        y += 40.0;
        let login = check(Msg::LoginItem, TAG_LOGIN, y);
        y += 22.0;
        let login_note = small_label(mtm, "");
        place(
            &general,
            &login_note,
            CONTROL_X + 20.0,
            y,
            w - CONTROL_X - 40.0,
            16.0,
        );
        y += 24.0;
        let update_check = check(Msg::UpdateCheck, TAG_UPDATE, y);

        // 에이전트
        let move_hint = small_label(mtm, "");
        move_hint.setTextColor(Some(&NSColor::systemOrangeColor()));
        place(
            &agents_page,
            &move_hint,
            MARGIN,
            14.0,
            w - 2.0 * MARGIN,
            16.0,
        );
        let mut agent_status = Vec::new();
        let mut agent_buttons = Vec::new();
        let mut y = 40.0;
        for (i, a) in view.agents.iter().enumerate() {
            let name = label_view(mtm, &a.name);
            name.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
            place(
                &agents_page,
                &name,
                MARGIN,
                y,
                w - 2.0 * MARGIN - BUTTON_W,
                18.0,
            );
            let status = small_label(mtm, &a.status);
            place(
                &agents_page,
                &status,
                MARGIN,
                y + 20.0,
                w - 2.0 * MARGIN - BUTTON_W,
                16.0,
            );
            let b = button(mtm, &target, &a.button, TAG_AGENT + i as isize);
            place(
                &agents_page,
                &b,
                w - MARGIN - BUTTON_W,
                y + 4.0,
                BUTTON_W,
                28.0,
            );
            agent_status.push(status);
            agent_buttons.push(b);
            y += 52.0;
        }
        y += 6.0;
        let disconnect_all = button(mtm, &target, t(Msg::DisconnectAll), TAG_DISCONNECT_ALL);
        place(
            &agents_page,
            &disconnect_all,
            w - MARGIN - 160.0,
            y,
            160.0,
            28.0,
        );
        y += 44.0;
        let hint = small_label(mtm, t(Msg::AgentsHint));
        place(&agents_page, &hint, MARGIN, y, w - 2.0 * MARGIN, 34.0);

        // 고급
        let mut lists = Vec::new();
        let mut y = 14.0;
        for (field, label, hint, tag) in [
            (
                ListField::BuildPatterns,
                Msg::BuildPatterns,
                Msg::BuildPatternsHint,
                TAG_RESET_BUILD,
            ),
            (
                ListField::Ignore,
                Msg::IgnoreList,
                Msg::IgnoreListHint,
                TAG_RESET_IGNORE,
            ),
        ] {
            let l = label_view(mtm, t(label));
            l.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
            l.sizeToFit();
            let lw = l.frame().size.width;
            place(&advanced, &l, MARGIN, y + 4.0, lw, 18.0);
            let default_tag = small_label(mtm, &format!("({})", t(Msg::UsingDefaults)));
            place(
                &advanced,
                &default_tag,
                MARGIN + lw + 6.0,
                y + 6.0,
                120.0,
                16.0,
            );
            let reset = button(mtm, &target, t(Msg::ResetToDefaults), tag);
            place(&advanced, &reset, w - MARGIN - BUTTON_W, y, BUTTON_W, 28.0);
            y += 30.0;
            let h = small_label(mtm, t(hint));
            place(&advanced, &h, MARGIN, y, w - 2.0 * MARGIN, 16.0);
            y += 20.0;
            let (scroll, text) = text_area(mtm, &target);
            place(&advanced, &scroll, MARGIN, y, w - 2.0 * MARGIN, 84.0);
            y += 88.0;
            let error = small_label(mtm, "");
            error.setTextColor(Some(&NSColor::systemRedColor()));
            error.setHidden(true);
            place(&advanced, &error, MARGIN, y, w - 2.0 * MARGIN, 30.0);
            y += 34.0;
            lists.push(ListControls {
                field,
                text,
                error,
                default_tag,
                shown: RefCell::new(None),
            });
        }
        let open = button(mtm, &target, t(Msg::OpenConfigFile), TAG_OPEN_FILE);
        place(&advanced, &open, MARGIN, y, 180.0, 28.0);
        *target.ivars().lists.borrow_mut() = lists;
        // 창을 열 때와 탭을 바꿀 때만 연결 상태를 다시 읽는다.
        tabs.setDelegate(Some(ProtocolObject::from_ref(&*target)));

        window.center();
        let this = SettingsWindow {
            mtm,
            window,
            tabs,
            target,
            pet,
            pet_size,
            text_size,
            name_tags,
            conflict,
            login,
            login_note,
            update_check,
            move_hint,
            agent_status,
            agent_buttons,
            disconnect_all,
        };
        this.update(view);
        this
    }

    /// 창을 앞으로 띄우고 key 창으로 만든다(이미 열려 있어도 앞으로 가져온다).
    pub fn show(&self) {
        let me = NSRunningApplication::currentApplication();
        if !self.window.isVisible() {
            let before = NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .filter(|app| app.processIdentifier() != me.processIdentifier());
            *self.target.ivars().before.borrow_mut() = before;
        }
        NSApplication::sharedApplication(self.mtm).activate();
        self.window.makeKeyAndOrderFront(None);
        // 협조적 활성화가 늦거나 거절돼도 창은 다른 앱 창 위에 보이게 한다.
        self.window.orderFrontRegardless();
    }

    pub fn is_visible(&self) -> bool {
        self.window.isVisible()
    }

    /// 창 번호(화면 확인에서 창만 찍을 때).
    pub fn window_number(&self) -> isize {
        self.window.windowNumber()
    }

    /// 값을 다시 채운다. 사용자가 고치고 있는 목록 칸은 건드리지 않는다.
    pub fn update(&self, view: &SettingsView) {
        let pick = |p: &NSPopUpButton, i: Option<usize>| {
            p.selectItemAtIndex(i.map_or(-1, |i| i as isize));
        };
        pick(
            &self.pet,
            view.pet_options.iter().position(|(v, _)| *v == view.pet),
        );
        pick(
            &self.pet_size,
            SizeStep::ALL.iter().position(|&k| k == view.pet_size),
        );
        pick(
            &self.text_size,
            SizeStep::ALL.iter().position(|&k| k == view.text_size),
        );
        set_check(&self.name_tags, view.name_tags);
        set_check(&self.conflict, view.conflict_warnings);
        set_check(&self.login, view.login_on);
        self.login.setEnabled(view.login_enabled);
        set_error(&self.login_note, view.login_note.as_deref());
        set_check(&self.update_check, view.update_check);
        set_error(&self.move_hint, view.move_hint.as_deref());
        for ((line, status), b) in view
            .agents
            .iter()
            .zip(&self.agent_status)
            .zip(&self.agent_buttons)
        {
            status.setStringValue(&NSString::from_str(&line.status));
            b.setTitle(&NSString::from_str(&line.button));
            b.setEnabled(line.enabled);
        }
        self.disconnect_all.setEnabled(view.disconnect_all_enabled);

        let editing = self.window.firstResponder();
        for l in self.target.ivars().lists.borrow().iter() {
            let (text, default) = match l.field {
                ListField::BuildPatterns => (&view.build_text, view.build_default),
                ListField::Ignore => (&view.ignore_text, view.ignore_default),
            };
            l.default_tag.setHidden(!default);
            let is_editing = editing.as_ref().is_some_and(|r| {
                std::ptr::eq(
                    Retained::as_ptr(r).cast::<AnyObject>(),
                    Retained::as_ptr(&l.text).cast(),
                )
            });
            if is_editing || l.shown.borrow().as_deref() == Some(text.as_str()) {
                continue;
            }
            // 설정 값이 바뀌었다(저장, 기본값으로, 손으로 고친 파일): 글을 바꾸고 오류를 지운다.
            l.text.setString(&NSString::from_str(text));
            *l.shown.borrow_mut() = Some(text.clone());
            set_error(&l.error, None);
        }
    }

    /// 목록 칸 아래 오류 글. None이면 숨긴다.
    pub fn show_list_error(&self, field: ListField, error: Option<&str>) {
        for l in self
            .target
            .ivars()
            .lists
            .borrow()
            .iter()
            .filter(|l| l.field == field)
        {
            set_error(&l.error, error);
        }
    }

    /// 탭을 고른다(0 일반, 1 에이전트, 2 고급). 화면 확인용.
    pub fn select_tab(&self, index: isize) {
        self.tabs.selectTabViewItemAtIndex(index);
    }

    /// 목록 칸에 키 입력을 준다. 화면 확인용.
    pub fn focus_list(&self, field: ListField) {
        if let Some(l) = self
            .target
            .ivars()
            .lists
            .borrow()
            .iter()
            .find(|l| l.field == field)
        {
            self.window.makeFirstResponder(Some(&l.text));
        }
    }
}

define_class!(
    // SAFETY: NSView는 하위 클래스 제약이 없다. 위에서 아래로 놓으려고 뒤집기만 한다.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BusypetsSettingsPage"]
    struct FlippedView;

    unsafe impl NSObjectProtocol for FlippedView {}

    impl FlippedView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl FlippedView {
    fn new(mtm: MainThreadMarker, size: NSSize) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), size);
        // SAFETY: NSView의 지정 초기화 메서드다.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

fn place(parent: &NSView, view: &NSView, x: f64, y: f64, w: f64, h: f64) {
    view.setFrame(NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)));
    parent.addSubview(view);
}

fn label_view(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    NSTextField::labelWithString(&NSString::from_str(text), mtm)
}

fn small_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let l = NSTextField::wrappingLabelWithString(&NSString::from_str(text), mtm);
    l.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    l.setTextColor(Some(&NSColor::secondaryLabelColor()));
    l
}

fn button(
    mtm: MainThreadMarker,
    target: &SettingsTarget,
    title: &str,
    tag: isize,
) -> Retained<NSButton> {
    // SAFETY: target은 창과 함께 산다(`SettingsWindow`가 들고 있다).
    let b = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(sel!(buttonPressed:)),
            mtm,
        )
    };
    b.setTag(tag);
    b
}

fn set_target(control: &NSControl, target: &SettingsTarget, action: Sel) {
    // SAFETY: target은 창과 함께 산다(`SettingsWindow`가 들고 있다). action은 target의 메서드다.
    unsafe {
        control.setTarget(Some(target));
        control.setAction(Some(action));
    }
}

fn set_check(b: &NSButton, on: bool) {
    let state = if on { STATE_ON } else { STATE_OFF };
    // SAFETY: NSButton은 `setState:`(NSInteger)에 답한다.
    let _: () = unsafe { msg_send![b, setState: state] };
}

/// 안내·오류 글. None이면 숨긴다.
fn set_error(label: &NSTextField, text: Option<&str>) {
    label.setStringValue(&NSString::from_str(text.unwrap_or("")));
    label.setHidden(text.is_none());
}

/// 여러 줄 글 칸(일반 글, 고정폭, 자동 고침 없음, 되돌리기 있음).
fn text_area(
    mtm: MainThreadMarker,
    delegate: &SettingsTarget,
) -> (Retained<NSScrollView>, Retained<NSTextView>) {
    let scroll = NSTextView::scrollableTextView(mtm);
    scroll.setBorderType(objc2_app_kit::NSBorderType::BezelBorder);
    let text = scroll
        .documentView()
        .and_then(|v| v.downcast::<NSTextView>().ok())
        .expect("scrollableTextView의 문서 view는 NSTextView다");
    text.setRichText(false);
    text.setAllowsUndo(true);
    text.setAutomaticQuoteSubstitutionEnabled(false);
    text.setAutomaticDashSubstitutionEnabled(false);
    text.setAutomaticTextReplacementEnabled(false);
    text.setAutomaticSpellingCorrectionEnabled(false);
    text.setContinuousSpellCheckingEnabled(false);
    if let Some(font) = NSFont::userFixedPitchFontOfSize(12.0) {
        text.setFont(Some(&font));
    }
    text.setTextContainerInset(NSSize::new(4.0, 4.0));
    text.setDelegate(Some(ProtocolObject::from_ref(delegate)));
    (scroll, text)
}
