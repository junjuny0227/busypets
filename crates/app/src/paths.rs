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

/// 사용자 펫 폴더 `<data_dir>/pets`(`<id>/pet.toml`, 내장 펫 팩과 같은 형식).
pub fn user_pets_dir() -> PathBuf {
    data_dir().join("pets")
}

/// `<data_dir>/config.toml`.
pub fn config_path() -> PathBuf {
    data_dir().join("config.toml")
}

/// 홈 폴더: `HOME`, 비었으면 `directories`. 둘 다 없으면 None(대체값은 부르는 쪽이 정한다).
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .or_else(|| directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()))
}

/// 지금 실행 파일의 실제 경로(hook 명령에 넣는 값). 알 수 없으면 앱 이름.
pub fn current_exe() -> PathBuf {
    std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .unwrap_or_else(|_| PathBuf::from(APP_NAME))
}

// hook 경로에서도 불리므로 macOS는 HOME만 읽는다.
#[cfg(target_os = "macos")]
fn platform_data_dir() -> PathBuf {
    home_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Library/Application Support")
        .join(APP_NAME)
}

#[cfg(not(target_os = "macos"))]
fn platform_data_dir() -> PathBuf {
    directories::ProjectDirs::from("io.github", "junjuny0227", APP_NAME)
        .map(|p| p.data_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join(APP_NAME))
}
