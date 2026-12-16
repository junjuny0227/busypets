//! 프로세스 조회(tty, GUI 상위 앱, Codex TUI) (계획 4 Task 7a).

use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication};
use pet_core::session::GuiApp;

use crate::focus::codex::{ProcScan, TuiProc};
use crate::focus::ids::valid_tty;

/// 부모를 따라 올라가는 최대 단계(엔진 `gui_ancestor`와 같다).
const MAX_DEPTH: usize = 32;

/// `pid`가 GUI 앱(`activationPolicy`가 regular)이면 그 앱. `Engine::with_gui_app`에 넘긴다.
/// `NSRunningApplication`은 스레드 안전하다(엔진 이벤트 스레드에서 부른다).
pub fn gui_app(pid: u32) -> Option<GuiApp> {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)?;
    if app.activationPolicy() != NSApplicationActivationPolicy::Regular {
        return None;
    }
    Some(GuiApp {
        pid,
        bundle_id: app.bundleIdentifier()?.to_string(),
    })
}

/// `ps` 한 줄: pid, ppid, tty, args.
struct PsRow {
    pid: u32,
    ppid: u32,
    tty: Option<String>,
    args: String,
}

fn ps_rows() -> Vec<PsRow> {
    let Ok(out) = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,tty=,args="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let pid = it.next()?.parse().ok()?;
            let ppid = it.next()?.parse().ok()?;
            let tty = it.next()?;
            let args = it.collect::<Vec<_>>().join(" ");
            Some(PsRow {
                pid,
                ppid,
                tty: valid_tty(tty).then(|| tty.to_string()),
                args,
            })
        })
        .collect()
}

/// 실행 파일 이름이 `codex`이고 `app-server`(공유 데몬)가 아닌지.
fn is_codex_tui(args: &str) -> bool {
    let mut it = args.split_whitespace();
    let exe = it.next().unwrap_or("");
    Path::new(exe).file_name().is_some_and(|n| n == "codex") && !it.any(|a| a == "app-server")
}

// <sys/proc_info.h>
const PROC_PIDVNODEPATHINFO: c_int = 9;
/// `struct vnode_info`(152바이트) 뒤에 `MAXPATHLEN`(1024) 경로가 온다. 현재 폴더 다음에 루트 폴더가 온다.
const VNODE_INFO_SIZE: usize = 152;
const MAXPATHLEN: usize = 1024;

#[repr(C, align(8))]
struct VnodePathInfo {
    cdir_info: [u8; VNODE_INFO_SIZE],
    cdir_path: [u8; MAXPATHLEN],
    rdir_info: [u8; VNODE_INFO_SIZE],
    rdir_path: [u8; MAXPATHLEN],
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
}

/// 프로세스의 현재 폴더(`proc_pidinfo`). 같은 사용자의 프로세스만 읽힌다.
pub(crate) fn proc_cwd(pid: u32) -> Option<PathBuf> {
    let mut info = VnodePathInfo {
        cdir_info: [0; VNODE_INFO_SIZE],
        cdir_path: [0; MAXPATHLEN],
        rdir_info: [0; VNODE_INFO_SIZE],
        rdir_path: [0; MAXPATHLEN],
    };
    let size = std::mem::size_of::<VnodePathInfo>() as c_int;
    // SAFETY: `info`는 커널이 채울 `struct proc_vnodepathinfo`(2352바이트)와 크기가 같은 버퍼이고, 크기를 함께 넘긴다.
    let n = unsafe {
        proc_pidinfo(
            pid as c_int,
            PROC_PIDVNODEPATHINFO,
            0,
            (&mut info as *mut VnodePathInfo).cast(),
            size,
        )
    };
    if n != size {
        return None;
    }
    let end = info.cdir_path.iter().position(|&b| b == 0)?;
    let path = std::str::from_utf8(&info.cdir_path[..end]).ok()?;
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// `pid`부터 부모를 따라 올라가 처음 만난 GUI 앱.
fn gui_ancestor(pid: u32, ppids: &HashMap<u32, u32>) -> Option<GuiApp> {
    let mut cur = pid;
    for _ in 0..MAX_DEPTH {
        if cur <= 1 {
            return None;
        }
        if let Some(app) = gui_app(cur) {
            return Some(app);
        }
        cur = *ppids.get(&cur)?;
    }
    None
}

/// 실제 프로세스 목록(`ps` + `proc_pidinfo`).
pub struct SystemProcs;

impl ProcScan for SystemProcs {
    fn codex_tuis(&self) -> Vec<TuiProc> {
        let rows = ps_rows();
        let ppids: HashMap<u32, u32> = rows.iter().map(|r| (r.pid, r.ppid)).collect();
        rows.iter()
            .filter(|r| is_codex_tui(&r.args))
            .filter_map(|r| {
                Some(TuiProc {
                    pid: r.pid,
                    cwd: proc_cwd(r.pid)?,
                    tty: r.tty.clone(),
                    gui_app: gui_ancestor(r.pid, &ppids),
                })
            })
            .collect()
    }
}
