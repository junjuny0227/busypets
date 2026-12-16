//! 로그인 항목 (계획 4 Task 10). 실제 로그인 항목은 등록하지 않는다(가짜 `LoginItem`만 쓴다).

use std::cell::{Cell, RefCell};

use busypets::login_item::{LoginItem, SmStatus, login_state, toggle, turn_on_first_run};
use busypets::ui::menu_model::LoginState;

#[test]
fn login_status_mapping() {
    assert_eq!(login_state(SmStatus::Enabled), LoginState::On);
    assert_eq!(login_state(SmStatus::NotRegistered), LoginState::Off);
    // 등록 전에는 NotFound가 온다(계획 1 질문 8).
    assert_eq!(login_state(SmStatus::NotFound), LoginState::Off);
    assert_eq!(
        login_state(SmStatus::RequiresApproval),
        LoginState::NeedsApproval
    );
}

#[test]
fn sm_status_from_raw_values() {
    // SMAppServiceStatus 원시값(0–3), 모르는 값은 NotFound로 본다.
    assert_eq!(SmStatus::from_raw(0), SmStatus::NotRegistered);
    assert_eq!(SmStatus::from_raw(1), SmStatus::Enabled);
    assert_eq!(SmStatus::from_raw(2), SmStatus::RequiresApproval);
    assert_eq!(SmStatus::from_raw(3), SmStatus::NotFound);
    assert_eq!(SmStatus::from_raw(99), SmStatus::NotFound);
}

/// 상태를 메모리에만 두는 가짜 로그인 항목.
struct Fake {
    status: Cell<SmStatus>,
    sets: RefCell<Vec<bool>>,
    opened_settings: Cell<u32>,
    fail: bool,
}

impl Fake {
    fn new(status: SmStatus) -> Self {
        Fake {
            status: Cell::new(status),
            sets: RefCell::new(Vec::new()),
            opened_settings: Cell::new(0),
            fail: false,
        }
    }
}

impl LoginItem for Fake {
    fn state(&self) -> LoginState {
        login_state(self.status.get())
    }
    fn set(&self, on: bool) -> Result<(), String> {
        self.sets.borrow_mut().push(on);
        if self.fail {
            return Err("operation not permitted".into());
        }
        self.status.set(if on {
            SmStatus::Enabled
        } else {
            SmStatus::NotRegistered
        });
        Ok(())
    }
    fn open_settings(&self) {
        self.opened_settings.set(self.opened_settings.get() + 1);
    }
}

#[test]
fn toggle_flips_state() {
    let item = Fake::new(SmStatus::NotFound);
    assert_eq!(toggle(&item), Ok(LoginState::On));
    assert_eq!(toggle(&item), Ok(LoginState::Off));
    assert_eq!(*item.sets.borrow(), vec![true, false]);
    assert_eq!(item.opened_settings.get(), 0);
}

#[test]
fn toggle_needing_approval_opens_settings() {
    let item = Fake::new(SmStatus::RequiresApproval);
    assert_eq!(toggle(&item), Ok(LoginState::NeedsApproval));
    assert_eq!(item.opened_settings.get(), 1);
    assert!(item.sets.borrow().is_empty());
}

#[test]
fn toggle_error_is_returned() {
    let mut item = Fake::new(SmStatus::NotRegistered);
    item.fail = true;
    assert!(toggle(&item).is_err());
    assert_eq!(item.state(), LoginState::Off);
}

#[test]
fn first_run_turns_on_only_when_asked() {
    let item = Fake::new(SmStatus::NotFound);
    assert_eq!(turn_on_first_run(&item, false), Ok(LoginState::Off));
    assert!(item.sets.borrow().is_empty());
    assert_eq!(turn_on_first_run(&item, true), Ok(LoginState::On));
    // 이미 켜져 있으면 다시 등록하지 않는다.
    assert_eq!(turn_on_first_run(&item, true), Ok(LoginState::On));
    assert_eq!(*item.sets.borrow(), vec![true]);
}
