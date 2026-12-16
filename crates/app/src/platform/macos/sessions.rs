//! 세션 열림 감시와 에이전트 프로세스 생존 확인에 쓰는 프로세스 조회(`proc_pidinfo`, `sysctl`).
//! 프로세스를 띄우지 않는다(tick마다 부른다).

use std::ffi::{c_int, c_void};
use std::path::{Path, PathBuf};

use pet_engine::Engine;
use pet_engine::opened::{OpenProcs, OpenWatcher, default_sources, is_codex_tui_args};

use super::focus::procs::proc_cwd;

// <sys/proc_info.h>
const PROC_PIDTBSDINFO: c_int = 3;
/// `pbi_status`의 좀비(`SZOMB`).
const SZOMB: u32 = 5;
// <sys/sysctl.h>
const CTL_KERN: c_int = 1;
const KERN_PROCARGS2: c_int = 49;

/// `struct proc_bsdinfo`(136바이트). 앞 12개 u32 중 [1]이 `pbi_status`, 뒤에 시작 시각이 온다.
#[repr(C)]
struct BsdInfo {
    head: [u32; 12],
    comm: [u8; 16],
    name: [u8; 32],
    mid: [u32; 6],
    start_sec: u64,
    start_usec: u64,
}

unsafe extern "C" {
    // libproc(libSystem).
    fn proc_pidinfo(
        pid: c_int,
        flavor: c_int,
        arg: u64,
        buffer: *mut c_void,
        buffersize: c_int,
    ) -> c_int;
    fn proc_listallpids(buffer: *mut c_void, buffersize: c_int) -> c_int;
    fn sysctl(
        name: *mut c_int,
        namelen: u32,
        oldp: *mut c_void,
        oldlenp: *mut usize,
        newp: *mut c_void,
        newlen: usize,
    ) -> c_int;
}

fn bsd_info(pid: u32) -> Option<BsdInfo> {
    if pid == 0 {
        return None;
    }
    let mut info = BsdInfo {
        head: [0; 12],
        comm: [0; 16],
        name: [0; 32],
        mid: [0; 6],
        start_sec: 0,
        start_usec: 0,
    };
    let size = std::mem::size_of::<BsdInfo>() as c_int;
    // SAFETY: `info`는 커널이 채울 `struct proc_bsdinfo`와 크기가 같은 버퍼이고, 크기를 함께 넘긴다.
    let n = unsafe {
        proc_pidinfo(
            pid as c_int,
            PROC_PIDTBSDINFO,
            0,
            (&mut info as *mut BsdInfo).cast(),
            size,
        )
    };
    (n == size).then_some(info)
}

/// 프로세스 시작 시각(UNIX epoch 마이크로초). 없거나 좀비면 None. `Engine::with_alive`에 넘긴다.
pub fn proc_start_us(pid: u32) -> Option<u64> {
    let info = bsd_info(pid)?;
    if info.head[1] == SZOMB {
        return None;
    }
    Some(info.start_sec * 1_000_000 + info.start_usec)
}

/// 프로세스 이름(`pbi_comm`, 16바이트까지).
fn proc_comm(pid: u32) -> Option<String> {
    let info = bsd_info(pid)?;
    let end = info.comm.iter().position(|&b| b == 0).unwrap_or(16);
    Some(String::from_utf8_lossy(&info.comm[..end]).into_owned())
}

/// 명령줄(`KERN_PROCARGS2`: argc, 실행 파일 경로, NUL들, argv…). 같은 사용자의 프로세스만 읽힌다.
pub fn proc_args(pid: u32) -> Option<String> {
    let mut mib = [CTL_KERN, KERN_PROCARGS2, pid as c_int];
    let mut len: usize = 0;
    // SAFETY: 크기만 묻는다(oldp NULL).
    let r = unsafe {
        sysctl(
            mib.as_mut_ptr(),
            3,
            std::ptr::null_mut(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if r != 0 || len < 4 {
        return None;
    }
    let mut buf = vec![0u8; len];
    // SAFETY: `buf`는 `len`바이트이고 그 크기를 함께 넘긴다.
    let r = unsafe {
        sysctl(
            mib.as_mut_ptr(),
            3,
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if r != 0 || len < 4 {
        return None;
    }
    buf.truncate(len);
    parse_procargs(&buf)
}

/// `KERN_PROCARGS2` 버퍼에서 argv를 공백으로 이어 붙인다.
fn parse_procargs(buf: &[u8]) -> Option<String> {
    let argc = i32::from_ne_bytes(buf.get(..4)?.try_into().ok()?);
    if argc <= 0 {
        return None;
    }
    let rest = &buf[4..];
    // 실행 파일 경로를 건너뛰고, 뒤의 NUL 채움도 건너뛴다.
    let exe_end = rest.iter().position(|&b| b == 0)?;
    let mut i = exe_end;
    while i < rest.len() && rest[i] == 0 {
        i += 1;
    }
    let args: Vec<String> = rest[i..]
        .split(|&b| b == 0)
        .take(argc as usize)
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    (!args.is_empty()).then(|| args.join(" "))
}

fn all_pids() -> Vec<u32> {
    // SAFETY: NULL 버퍼로 개수만 묻는다.
    let n = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
    if n <= 0 {
        return Vec::new();
    }
    let mut pids = vec![0 as c_int; n as usize + 64];
    let bytes = (pids.len() * std::mem::size_of::<c_int>()) as c_int;
    // SAFETY: `pids` 버퍼와 그 바이트 크기를 넘긴다.
    let got = unsafe { proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
    if got <= 0 {
        return Vec::new();
    }
    pids.truncate((got as usize).min(pids.len()));
    pids.into_iter()
        .filter(|&p| p > 0)
        .map(|p| p as u32)
        .collect()
}

/// macOS 프로세스 조회.
pub struct MacProcs;

impl OpenProcs for MacProcs {
    fn start_us(&self, pid: u32) -> Option<u64> {
        proc_start_us(pid)
    }

    fn cwd(&self, pid: u32) -> Option<PathBuf> {
        proc_cwd(pid)
    }

    fn args(&self, pid: u32) -> Option<String> {
        proc_args(pid)
    }

    /// 이름이 `codex`이고 명령줄이 대화형 TUI인 프로세스(공유 데몬 `app-server`, `exec` 등은 뺀다).
    fn codex_tuis(&self) -> Vec<u32> {
        all_pids()
            .into_iter()
            .filter(|&p| proc_comm(p).is_some_and(|c| c == "codex"))
            .filter(|&p| proc_args(p).is_some_and(|a| is_codex_tui_args(&a)))
            .collect()
    }
}

/// 엔진에 에이전트 프로세스 생존 확인과 세션 열림 감시를 붙인다(앱과 `overlay_demo`가 같은 것을 쓴다).
/// 감시 폴더는 `pet_engine::opened::default_sources`가 정한다(`OPEN_WATCH_ENABLED`로 끈다). `home`은
/// 조립 쪽의 홈 폴더(`paths::home_dir`)다. 없으면 생존 확인만 둔다.
pub fn with_session_watch(engine: Engine, home: Option<&Path>) -> Engine {
    let engine = engine.with_alive(proc_start_us);
    let Some(home) = home else {
        return engine;
    };
    let sources = default_sources(home, &|k| std::env::var(k).ok());
    if sources.is_empty() {
        return engine;
    }
    engine.with_open_watcher(OpenWatcher::new(sources, Box::new(MacProcs)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_process_is_readable() {
        let me = std::process::id();
        assert!(proc_start_us(me).is_some());
        let args = proc_args(me).unwrap();
        assert!(!args.is_empty());
        assert_eq!(proc_cwd(me), std::env::current_dir().ok());
    }

    #[test]
    fn exited_child_is_gone() {
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let pid = child.id();
        let start = proc_start_us(pid).unwrap();
        assert_eq!(proc_start_us(pid), Some(start));
        assert_eq!(proc_args(pid).as_deref(), Some("/bin/sleep 30"));
        assert_eq!(proc_comm(pid).as_deref(), Some("sleep"));
        child.kill().unwrap();
        // 거두기 전에는 좀비다: 끝난 것으로 본다.
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(proc_start_us(pid), None);
        child.wait().unwrap();
        assert_eq!(proc_start_us(pid), None);
    }

    #[test]
    fn procargs_parse() {
        let mut buf = 2i32.to_ne_bytes().to_vec();
        buf.extend_from_slice(b"/bin/agy\0\0\0agy\0-p\0HOME=/x\0");
        assert_eq!(parse_procargs(&buf).as_deref(), Some("agy -p"));
        assert_eq!(parse_procargs(&[1, 0]), None);
        assert_eq!(parse_procargs(&0i32.to_ne_bytes()), None);
    }
}
