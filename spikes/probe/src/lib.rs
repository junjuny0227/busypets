//! 여러 bin이 함께 쓰는 실험 코드. `overlay`(Task 5)와 Task 6, 7이 `probe::macos`를 쓴다.
//! `sheet`는 pixelfx 시트 읽기와 팔레트 치환(Task 6의 `palette`, `overlay --sheet`).

#[cfg(target_os = "macos")]
pub mod macos;
pub mod sheet;
