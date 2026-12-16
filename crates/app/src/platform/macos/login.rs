//! SMAppService 로그인 항목 (계획 4 Task 10).
//!
//! `SMAppService.mainApp`은 번들 ID가 있는 `.app`에서만 동작한다(`scripts/dev-app.sh`). 번들 없는
//! 실행 파일(`cargo run`)에서는 상태가 `NotFound`이고 등록은 오류를 돌려준다.

use objc2_service_management::SMAppService;

use crate::login_item::{LoginItem, SmStatus, login_state};
use crate::ui::menu_model::LoginState;

/// 이 앱 자신의 로그인 항목(`SMAppService.mainApp`).
pub struct MainAppLogin;

impl MainAppLogin {
    pub fn status(&self) -> SmStatus {
        // SAFETY: 인자 없는 클래스 메서드와 읽기 전용 속성이다.
        let raw = unsafe { SMAppService::mainAppService().status() };
        SmStatus::from_raw(raw.0)
    }
}

impl LoginItem for MainAppLogin {
    fn state(&self) -> LoginState {
        login_state(self.status())
    }

    fn set(&self, on: bool) -> Result<(), String> {
        // SAFETY: mainAppService 인스턴스에 등록·해제를 보낸다(계획 1 질문 8에서 쓴 방식).
        let result = unsafe {
            let service = SMAppService::mainAppService();
            if on {
                service.registerAndReturnError()
            } else {
                service.unregisterAndReturnError()
            }
        };
        result.map_err(|e| e.localizedDescription().to_string())
    }

    fn open_settings(&self) {
        // SAFETY: 인자 없는 클래스 메서드.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    }
}
