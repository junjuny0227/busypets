//! 알림창 (계획 4 Task 9).
//!
//! `NSAlert`를 메인 스레드에서 모달로 띄운다. 엔진 스레드는 그동안에도 hook에 답한다(Global Constraints).
//! accessory 앱의 알림창은 앱을 활성화하지 않으면 다른 앱 창 뒤에 뜨므로, 알림창을 띄우는 동안만
//! 앱을 활성화하고 닫히면 그 전에 앞에 있던 앱을 다시 앞으로 돌린다. 알림창은 첫 실행, 앱 위치 안내,
//! 연결 안내처럼 앱이 시작할 때나 사용자가 메뉴를 누른 뒤에만 띄운다(펫 클릭으로는 띄우지 않는다).

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSApplication, NSApplicationActivationOptions, NSButton,
    NSRunningApplication, NSView, NSWorkspace,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use crate::l10n::{Lang, Msg, tr};

/// 체크박스 한 줄의 높이(pt).
const ROW_HEIGHT: f64 = 22.0;
/// 체크박스 영역의 최소 너비(pt). 알림창 본문 폭과 비슷하다.
const MIN_WIDTH: f64 = 300.0;

// `NSControlStateValueOn`/`Off`(NSCell.h). `state`·`setState:`는 objc2-app-kit의 NSCell 기능 뒤에 있어
// 메시지로 직접 보낸다.
const STATE_ON: isize = 1;
const STATE_OFF: isize = 0;

fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("알림창은 메인 스레드에서만 띄운다")
}

fn new_alert(
    mtm: MainThreadMarker,
    title: &str,
    message: &str,
    buttons: &[&str],
) -> Retained<NSAlert> {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(message));
    for b in buttons {
        alert.addButtonWithTitle(&NSString::from_str(b));
    }
    alert
}

/// 버튼을 누르지 않고 닫힌 알림창(중단 등)의 결과. 어느 버튼과도 같지 않다.
pub const NO_BUTTON: usize = usize::MAX;

/// 알림창을 모달로 띄우고 누른 버튼 번호(0부터)를 돌려준다. 버튼이 아닌 응답이면 [`NO_BUTTON`]이다
/// (첫 버튼으로 치면 "연결" 같은 동작이 사용자 선택 없이 실행된다).
fn run(mtm: MainThreadMarker, alert: &NSAlert) -> usize {
    let me = NSRunningApplication::currentApplication();
    let before = NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .filter(|app| app.processIdentifier() != me.processIdentifier());
    let app = NSApplication::sharedApplication(mtm);
    app.activate();
    let response = alert.runModal();
    if let Some(prev) = before {
        // 우리가 앞 앱일 때 넘겨주므로 협조적 활성화(macOS 14+)에서도 듣는다.
        prev.activateWithOptions(NSApplicationActivationOptions::empty());
    }
    usize::try_from(response - NSAlertFirstButtonReturn).unwrap_or(NO_BUTTON)
}

/// 버튼이 여럿인 알림창. 누른 버튼 번호(0부터, `buttons` 순서)를 돌려준다.
pub fn ask(title: &str, message: &str, buttons: &[&str]) -> usize {
    let mtm = main_thread();
    let alert = new_alert(mtm, title, message, buttons);
    run(mtm, &alert)
}

/// 확인 버튼 하나뿐인 알림창.
pub fn inform(title: &str, message: &str) {
    ask(title, message, &[tr(Msg::OkButton, Lang::system())]);
}

/// 알림창 아래(`accessoryView`)에 체크박스를 두는 알림창. `options`는 (문구, 처음 체크 상태)이다.
/// 누른 버튼 번호와 닫을 때의 체크 상태(`options` 순서)를 돌려준다.
pub fn ask_with_options(
    title: &str,
    message: &str,
    buttons: &[&str],
    options: &[(String, bool)],
) -> (usize, Vec<bool>) {
    let mtm = main_thread();
    let alert = new_alert(mtm, title, message, buttons);

    let boxes: Vec<Retained<NSButton>> = options
        .iter()
        .map(|(label, on)| {
            // SAFETY: target과 action이 없는 체크박스다(상태는 닫힌 뒤에 읽는다).
            let b = unsafe {
                NSButton::checkboxWithTitle_target_action(
                    &NSString::from_str(label),
                    None,
                    None,
                    mtm,
                )
            };
            let state = if *on { STATE_ON } else { STATE_OFF };
            // SAFETY: NSButton은 `setState:`(NSInteger)에 답한다.
            let _: () = unsafe { msg_send![&*b, setState: state] };
            b.sizeToFit();
            b
        })
        .collect();
    let width = boxes
        .iter()
        .map(|b| b.frame().size.width)
        .fold(MIN_WIDTH, f64::max);
    let height = ROW_HEIGHT * boxes.len() as f64;
    let view = NSView::initWithFrame(
        NSView::alloc(mtm),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, height)),
    );
    for (i, b) in boxes.iter().enumerate() {
        // AppKit 좌표는 아래가 원점이므로 첫 항목을 맨 위에 둔다.
        let y = height - ROW_HEIGHT * (i + 1) as f64;
        b.setFrame(NSRect::new(
            NSPoint::new(0.0, y),
            NSSize::new(width, ROW_HEIGHT),
        ));
        view.addSubview(b);
    }
    alert.setAccessoryView(Some(&view));
    // 이 알림창의 첫 버튼은 사용자 설정 파일을 바꾸는 동작(에이전트 연결)이다. 알림창은 앱을 활성화해
    // 키 입력을 가져오므로, 다른 창에 치던 Return이 그대로 첫 버튼을 누를 수 있다(2026-12-16 실제로 일어남).
    // 그래서 Return으로는 누르지 않게 하고(클릭해야 한다), 마지막 버튼("나중에")에 Esc를 준다.
    let buttons_now = alert.buttons();
    if let Some(first) = buttons_now.firstObject() {
        first.setKeyEquivalent(&NSString::from_str(""));
    }
    if buttons_now.count() > 1
        && let Some(last) = buttons_now.lastObject()
    {
        last.setKeyEquivalent(&NSString::from_str("\u{1b}"));
    }
    alert.layout();

    let button = run(mtm, &alert);
    let checked = boxes
        .iter()
        // SAFETY: NSButton은 `state`(NSInteger)에 답한다.
        .map(|b| {
            let state: isize = unsafe { msg_send![&**b, state] };
            state == STATE_ON
        })
        .collect();
    (button, checked)
}
