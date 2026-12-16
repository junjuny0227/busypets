//! 설정 파일 다시 읽기 (계획 4 Task 11).
//!
//! 앱은 2초마다 `config.toml`의 수정 시각을 보고, 바뀌었으면 다시 읽어 엔진과 화면에 반영한다.
//! 파일이 틀리면 기본값을 쓰고 메뉴 맨 위에 "설정 파일 오류"를 보여 준다(`Err`).

use std::path::Path;
use std::time::SystemTime;

use pet_engine::{AppConfig, try_load_config};

/// 수정 시각을 보는 간격.
pub const CHECK_MS: u64 = 2_000;

/// 수정 시각이 `last_mtime`과 다르면 다시 읽는다. 같으면 None.
/// 파일이 없어지면 기본값(`Ok`)을 한 번 돌려준다. 읽지 못하는 파일은 `Err`(쓸 값은 기본값)이다.
pub fn reload_if_changed(
    path: &Path,
    last_mtime: &mut Option<SystemTime>,
) -> Option<Result<AppConfig, String>> {
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    if mtime == *last_mtime {
        return None;
    }
    *last_mtime = mtime;
    Some(read_config(path))
}

/// `config.toml`을 읽는다. 없으면 기본값, 엔진이 읽지 못하는 파일(틀린 TOML, 틀린 값 형식, UTF-8 아님)이면
/// `Err`다(엔진 `try_load_config`와 같은 기준).
pub fn read_config(path: &Path) -> Result<AppConfig, String> {
    try_load_config(path).map_err(|e| format!("{}: {e}", path.display()))
}
