//! 로그인 항목 판단 (계획 4 Task 10).
//!
//! macOS 구현은 `platform::macos::login::MainAppLogin`(`SMAppService.mainApp`)이다. LaunchAgent는
//! 쓰지 않는다(계획 1 질문 8: 등록하자마자 두 번째 인스턴스가 뜨고, 지운 뒤에도 "백그라운드 앱
//! 활동"에 행이 남았다). 판단(`login_state`, `toggle`, `turn_on_first_run`)은 트레이트만 보므로
//! 테스트는 가짜 구현으로 하고 실제 로그인 항목은 건드리지 않는다.

use crate::ui::menu_model::LoginState;

/// `SMAppServiceStatus` 값. OS와 무관하게 두어 판단을 테스트한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmStatus {
    NotRegistered,
    Enabled,
    RequiresApproval,
    NotFound,
}

impl SmStatus {
    /// `SMAppServiceStatus` 원시값(0–3). 모르는 값은 `NotFound`로 본다.
    pub fn from_raw(raw: isize) -> SmStatus {
        match raw {
            0 => SmStatus::NotRegistered,
            1 => SmStatus::Enabled,
            2 => SmStatus::RequiresApproval,
            _ => SmStatus::NotFound,
        }
    }
}

/// 상태값 해석. 등록 전에는 `NotFound`가 오므로 꺼짐으로 본다.
pub fn login_state(status: SmStatus) -> LoginState {
    match status {
        SmStatus::Enabled => LoginState::On,
        SmStatus::NotRegistered | SmStatus::NotFound => LoginState::Off,
        SmStatus::RequiresApproval => LoginState::NeedsApproval,
    }
}

pub trait LoginItem {
    fn state(&self) -> LoginState;
    fn set(&self, on: bool) -> Result<(), String>;
    /// 시스템 설정의 로그인 항목 화면을 연다(사용자 승인이 필요할 때).
    fn open_settings(&self) {}
}

/// 메뉴의 "로그인 시 실행"을 눌렀을 때. 바뀐 뒤의 상태를 돌려준다.
/// 승인이 필요하면 등록을 다시 하지 않고 시스템 설정을 연다(메뉴 문구가 안내한다).
pub fn toggle(item: &dyn LoginItem) -> Result<LoginState, String> {
    match item.state() {
        LoginState::NeedsApproval => {
            item.open_settings();
            Ok(LoginState::NeedsApproval)
        }
        LoginState::On => item.set(false).map(|()| item.state()),
        LoginState::Off => item.set(true).map(|()| item.state()),
    }
}

/// 첫 실행 처리(Task 9 `Outcome.turn_on_login`). 켜기로 했고 꺼져 있을 때만 등록한다.
pub fn turn_on_first_run(item: &dyn LoginItem, turn_on: bool) -> Result<LoginState, String> {
    let state = item.state();
    if turn_on && state == LoginState::Off {
        item.set(true)?;
        return Ok(item.state());
    }
    Ok(state)
}
