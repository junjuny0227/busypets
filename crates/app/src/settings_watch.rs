//! 설정 파일 다시 읽기 (계획 4 Task 11).
//!
//! 앱은 2초마다 `config.toml`의 수정 시각을 보고, 바뀌었으면 다시 읽어 엔진과 화면에 반영한다.
//! 파일이 틀리면 기본값을 쓰고 메뉴 맨 위에 "설정 파일 오류"를 보여 준다(`Err`).

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use pet_engine::{AppConfig, load_config, save_config};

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

/// `config.toml`을 읽는다. 없으면 기본값, 엔진 `load_config`가 읽지 못하는 파일(틀린 TOML, 틀린 값
/// 형식, UTF-8 아님)이면 `Err`다.
pub fn read_config(path: &Path) -> Result<AppConfig, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(AppConfig::default()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let text = std::str::from_utf8(&bytes).map_err(|_| format!("{}: not UTF-8", path.display()))?;
    let cfg = load_config(path);
    // `load_config`는 틀린 파일에서도 조용히 기본값을 준다. 기본값이 아니면 읽은 것이다.
    if cfg != AppConfig::default() || text.trim().is_empty() || readable_by_engine(&bytes) {
        Ok(cfg)
    } else {
        Err(format!("{}: invalid config", path.display()))
    }
}

/// 엔진과 같은 기준으로 읽을 수 있는지 본다. 앱 crate는 TOML 파서를 직접 두지 않으므로, 사본을
/// 임시 폴더에 두고 `save_config`가 "읽지 못하는 원본"의 백업(`.broken`)을 만드는지 본다.
/// 원본과 그 폴더는 건드리지 않는다. 읽은 값이 기본값일 때만 부른다(드물다).
fn readable_by_engine(bytes: &[u8]) -> bool {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "busypets-config-probe-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let probe = dir.join("config.toml");
    let ok = std::fs::create_dir_all(&dir).is_ok()
        && std::fs::write(&probe, bytes).is_ok()
        && save_config(&probe, &AppConfig::default()).is_ok()
        && !dir.join("config.toml.broken").exists();
    let _ = std::fs::remove_dir_all(&dir);
    ok
}
