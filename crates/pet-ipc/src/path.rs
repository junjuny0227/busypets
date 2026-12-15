//! 소켓 파일 위치.

use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Unix 소켓 경로 길이 제한(macOS `sun_path` 104바이트)보다 여유를 둔 상한.
const MAX_SOCKET_PATH_BYTES: usize = 100;
/// 대체 폴더 이름 앞부분: `<temp_dir>/busypets-<uid>/`.
const FALLBACK_DIR_PREFIX: &str = "busypets-";

/// `<data_dir>/pet.sock`. 100바이트를 넘으면 `<temp_dir>/busypets-<uid>/pet.sock`.
/// 파일을 만들거나 바꾸지 않는 순수한 경로 계산이라 hook과 앱이 같은 값을 얻는다.
/// 대체 폴더를 준비(0700, 소유자 확인)하는 일은 [`prepare_socket_dir`]가 한다.
pub fn socket_path(data_dir: &Path) -> PathBuf {
    let path = data_dir.join("pet.sock");
    if path.as_os_str().len() <= MAX_SOCKET_PATH_BYTES {
        return path;
    }
    std::env::temp_dir()
        .join(format!("{FALLBACK_DIR_PREFIX}{}", owner_uid(data_dir)))
        .join("pet.sock")
}

/// 서버가 bind하기 전에 부른다(`Server::bind`가 부른다). `path`가 대체 경로
/// (`<temp_dir>/busypets-*/…`)면 그 폴더를 0700으로 만들고, 이미 있으면 심볼릭 링크가 아닌
/// 폴더이고 현재 사용자 소유인지 확인한다(아니면 `PermissionDenied`). 다른 사용자가 미리 만든
/// 폴더에 소켓을 두지 않기 위해서다. 기본 경로(`<data_dir>/pet.sock`)는 아무것도 하지 않는다.
pub fn prepare_socket_dir(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(dir) if is_fallback_dir(dir) => prepare_private_dir(dir),
        _ => Ok(()),
    }
}

fn is_fallback_dir(dir: &Path) -> bool {
    let named = dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with(FALLBACK_DIR_PREFIX));
    named && dir.parent() == Some(std::env::temp_dir().as_path())
}

fn prepare_private_dir(dir: &Path) -> io::Result<()> {
    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    // 새로 만들었어도 다시 확인한다(만들기와 확인 사이에 바뀌었을 수 있다).
    let meta = std::fs::symlink_metadata(dir)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(denied(dir, "is not a real directory"));
    }
    if meta.uid() != current_uid(dir)? {
        return Err(denied(dir, "is owned by another user"));
    }
    // 우리 폴더인데 다른 사용자가 읽거나 쓸 수 있으면 0700으로 되돌린다.
    if meta.mode() & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn denied(dir: &Path, why: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("socket directory {} {why}", dir.display()),
    )
}

// libc 없이 현재 프로세스의 uid를 얻는다: `dir`의 부모(temp_dir)에 새 파일을 만들어 소유자를 본다.
// 고유한 이름에 `create_new`라 남의 파일(심볼릭 링크 포함)을 열지 않는다.
fn current_uid(dir: &Path) -> io::Result<u32> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let parent = dir.parent().unwrap_or(Path::new("."));
    let probe = parent.join(format!(
        ".busypets-uid-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)?;
    let uid = file.metadata().map(|m| m.uid());
    let _ = std::fs::remove_file(&probe);
    uid
}

// libc 없이 uid를 얻는다: data_dir(없으면 가장 가까운 있는 상위 폴더)의 소유자.
// data_dir은 사용자 홈 아래 앱 데이터 폴더라 그 소유자가 곧 현재 사용자이고,
// hook과 앱이 같은 data_dir에서 같은 값을 얻는다. 아무것도 읽을 수 없으면 0.
fn owner_uid(data_dir: &Path) -> u32 {
    data_dir
        .ancestors()
        .find_map(|dir| std::fs::metadata(dir).ok())
        .map_or(0, |meta| meta.uid())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_dir_is_created_0700() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("busypets-1");
        prepare_private_dir(&dir).unwrap();
        let meta = std::fs::symlink_metadata(&dir).unwrap();
        assert!(meta.is_dir());
        assert_eq!(meta.mode() & 0o777, 0o700);
        // 다시 불러도 된다.
        prepare_private_dir(&dir).unwrap();
    }

    #[test]
    fn private_dir_rejects_symlink() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("elsewhere");
        std::fs::create_dir(&target).unwrap();
        let dir = root.path().join("busypets-1");
        std::os::unix::fs::symlink(&target, &dir).unwrap();
        let err = prepare_private_dir(&dir).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn private_dir_rejects_plain_file() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("busypets-1");
        std::fs::write(&dir, b"x").unwrap();
        let err = prepare_private_dir(&dir).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn private_dir_tightens_loose_mode() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("busypets-1");
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        prepare_private_dir(&dir).unwrap();
        let mode = std::fs::metadata(&dir).unwrap().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn default_path_is_left_alone() {
        let root = tempfile::tempdir().unwrap();
        let missing = root.path().join("nope").join("pet.sock");
        prepare_socket_dir(&missing).unwrap();
        assert!(!root.path().join("nope").exists());
    }
}
