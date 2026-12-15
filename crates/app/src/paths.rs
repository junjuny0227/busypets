//! 데이터 폴더와 설정 파일 위치.

use std::path::PathBuf;

use crate::brand::APP_NAME;

/// 데이터 폴더를 덮어쓰는 환경 변수(테스트·확인용).
pub const DATA_DIR_ENV: &str = "BUSYPETS_DATA_DIR";

/// `BUSYPETS_DATA_DIR`가 있으면 그 값. 없으면 macOS는 `~/Library/Application Support/busypets`,
/// 그 밖은 `directories`의 표준 데이터 위치(Linux `~/.local/share/busypets`).
pub fn data_dir() -> PathBuf {
    match std::env::var_os(DATA_DIR_ENV) {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => platform_data_dir(),
    }
}

/// `<data_dir>/config.toml`.
pub fn config_path() -> PathBuf {
    data_dir().join("config.toml")
}

// hook 경로에서도 불리므로 macOS는 HOME만 읽는다.
#[cfg(target_os = "macos")]
fn platform_data_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .or_else(|| directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()))
        .unwrap_or_else(std::env::temp_dir);
    home.join("Library/Application Support").join(APP_NAME)
}

#[cfg(not(target_os = "macos"))]
fn platform_data_dir() -> PathBuf {
    directories::ProjectDirs::from("io.github", "junjuny0227", APP_NAME)
        .map(|p| p.data_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join(APP_NAME))
}
