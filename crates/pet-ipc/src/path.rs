//! 소켓 파일 위치.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Unix 소켓 경로 길이 제한(macOS `sun_path` 104바이트)보다 여유를 둔 상한.
const MAX_SOCKET_PATH_BYTES: usize = 100;

/// `<data_dir>/pet.sock`. 100바이트를 넘으면 `$TMPDIR/busypets-<uid>.sock`.
pub fn socket_path(data_dir: &Path) -> PathBuf {
    let path = data_dir.join("pet.sock");
    if path.as_os_str().len() <= MAX_SOCKET_PATH_BYTES {
        return path;
    }
    std::env::temp_dir().join(format!("busypets-{}.sock", owner_uid(data_dir)))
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
