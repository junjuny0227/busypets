//! busypets 앱 라이브러리. 앱 실행 파일(`main.rs`), 예제, 테스트가 함께 쓴다.
//! OS와 무관한 판단은 각 모듈의 순수 함수이고, macOS API는 `platform::macos`와 각 파일의 `cfg(target_os = "macos")`
//! 부분에 있다.

pub mod app;
pub mod attention;
pub mod brand;
pub mod focus;
pub mod hotkey;
pub mod l10n;
pub mod login_item;
pub mod onboarding;
pub mod paths;
pub mod platform;
pub mod settings_watch;
pub mod ui;
pub mod update;
