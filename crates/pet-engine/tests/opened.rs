//! 세션 열림 감시(`opened`) 테스트. 임시 폴더와 가짜 프로세스 표만 쓴다.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use pet_core::event::{AgentId, SessionKey};
use pet_engine::opened::{
    OPEN_GRACE_MS, OpenProcs, OpenSource, OpenWatcher, Opened, POLL_MS, default_sources,
    is_app_data_dir, is_codex_tui_args, is_uuid, parse_crash_name, parse_inuse_lock, read_head,
    workspace_cwd,
};

const UUID_A: &str = "01a27d90-ce7e-7b42-8c50-19ded702155b";
const UUID_B: &str = "5aefb692-18ca-49fe-bd66-d4e62fcd62c5";

fn now_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros() as u64
}

#[derive(Clone, Debug)]
struct P {
    start_us: u64,
    cwd: PathBuf,
    args: String,
    codex_tui: bool,
}

/// 가짜 프로세스 표. 테스트가 프로세스를 더하고 지운다.
#[derive(Clone, Default)]
struct Fake(Arc<Mutex<HashMap<u32, P>>>);

impl Fake {
    fn add(&self, pid: u32, start_us: u64, cwd: &Path, args: &str, codex_tui: bool) {
        self.0.lock().unwrap().insert(
            pid,
            P {
                start_us,
                cwd: cwd.to_path_buf(),
                args: args.into(),
                codex_tui,
            },
        );
    }
    fn remove(&self, pid: u32) {
        self.0.lock().unwrap().remove(&pid);
    }
}

impl OpenProcs for Fake {
    fn start_us(&self, pid: u32) -> Option<u64> {
        self.0.lock().unwrap().get(&pid).map(|p| p.start_us)
    }
    fn cwd(&self, pid: u32) -> Option<PathBuf> {
        self.0.lock().unwrap().get(&pid).map(|p| p.cwd.clone())
    }
    fn args(&self, pid: u32) -> Option<String> {
        self.0.lock().unwrap().get(&pid).map(|p| p.args.clone())
    }
    fn codex_tuis(&self) -> Vec<u32> {
        let m = self.0.lock().unwrap();
        let mut v: Vec<u32> = m
            .iter()
            .filter(|(_, p)| p.codex_tui)
            .map(|(k, _)| *k)
            .collect();
        v.sort();
        v
    }
}

struct Dirs {
    _tmp: tempfile::TempDir,
    codex: PathBuf,
    copilot: PathBuf,
    agy: PathBuf,
    lab: PathBuf,
}

fn dirs() -> Dirs {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let d = Dirs {
        codex: root.join("codex-refs"),
        copilot: root.join("session-state"),
        agy: root.join("crashes"),
        lab: root.join("lab"),
        _tmp: tmp,
    };
    for p in [&d.codex, &d.copilot, &d.agy, &d.lab] {
        std::fs::create_dir_all(p).unwrap();
    }
    d
}

fn watcher(d: &Dirs, procs: &Fake) -> OpenWatcher {
    OpenWatcher::new(
        vec![
            OpenSource {
                agent: AgentId::Codex,
                dir: d.codex.clone(),
            },
            OpenSource {
                agent: AgentId::Copilot,
                dir: d.copilot.clone(),
            },
            OpenSource {
                agent: AgentId::Antigravity,
                dir: d.agy.clone(),
            },
        ],
        Box::new(procs.clone()),
    )
}

fn key(agent: AgentId, id: &str) -> SessionKey {
    SessionKey {
        agent,
        id: id.into(),
    }
}

/// 폴더 mtime이 바뀌었음을 확실히 하려고 조금 기다린다.
fn settle() {
    std::thread::sleep(std::time::Duration::from_millis(20));
}

#[test]
fn names_parse() {
    assert!(is_uuid(UUID_A));
    assert!(!is_uuid("01a27d90-ce7e-7b42-8c50-19ded702155"));
    assert!(!is_uuid("01a27d90-ce7e-7b42-8c50-19ded702155b.lock"));
    assert!(!is_uuid(".coordination.lock"));
    assert_eq!(
        parse_crash_name("crash_96995_7456dafd-c7c6-41ba-9d7c-d36b47659594.log"),
        Some(96995)
    );
    assert_eq!(parse_crash_name("crash_x_7456dafd.log"), None);
    assert_eq!(parse_crash_name("cli-20261216_154141.log"), None);
    assert_eq!(parse_inuse_lock("inuse.95978.lock"), Some(95978));
    assert_eq!(parse_inuse_lock("inuse.95978.hold"), None);
    assert_eq!(parse_inuse_lock("inuse..lock"), None);
}

#[test]
fn workspace_yaml_cwd() {
    let text = "id: x\ncwd: /Users/dev/lab\ngit_root: /Users/dev/lab\nclient_name: github/cli\n";
    assert_eq!(workspace_cwd(text), Some(PathBuf::from("/Users/dev/lab")));
    assert_eq!(workspace_cwd("garbage\n\u{0}\u{1}"), None);
    assert_eq!(workspace_cwd("cwd: relative/path\n"), None);
    assert_eq!(workspace_cwd(""), None);
}

#[test]
fn read_head_is_bounded() {
    let d = dirs();
    let p = d.lab.join("big.yaml");
    let mut text = String::from("cwd: /a\n");
    text.push_str(&"x".repeat(1 << 20));
    std::fs::write(&p, &text).unwrap();
    let head = read_head(&p, 4096).unwrap();
    assert_eq!(head.len(), 4096);
    assert_eq!(workspace_cwd(&head), Some(PathBuf::from("/a")));
    assert_eq!(read_head(&d.lab.join("missing"), 10), None);
}

#[test]
fn default_sources_follow_env() {
    let home = Path::new("/Users/dev");
    let none = |_: &str| None;
    let s = default_sources(home, &none);
    let dirs: Vec<(AgentId, PathBuf)> = s.iter().map(|o| (o.agent, o.dir.clone())).collect();
    assert_eq!(
        dirs,
        vec![
            (
                AgentId::Codex,
                PathBuf::from("/Users/dev/.codex/tui-thread-reference-capabilities")
            ),
            (
                AgentId::Copilot,
                PathBuf::from("/Users/dev/.copilot/session-state")
            ),
            (
                AgentId::Antigravity,
                PathBuf::from("/Users/dev/.gemini/antigravity-cli/crashes")
            ),
        ]
    );
    let env = |k: &str| match k {
        "BUSYPETS_CODEX_SESSIONS" => Some("/t/codex".to_string()),
        "COPILOT_HOME" => Some("/t/cop".to_string()),
        _ => None,
    };
    let s = default_sources(home, &env);
    assert_eq!(s[0].dir, PathBuf::from("/t/codex"));
    assert_eq!(s[1].dir, PathBuf::from("/t/cop/session-state"));
}

#[test]
fn codex_ref_file_opens_session_with_tui_pid() {
    let d = dirs();
    let procs = Fake::default();
    // 데몬이 아닌 codex 둘: 오래된 TUI와 방금 띄운 TUI. 새 파일은 방금 띄운 쪽 것이다.
    procs.add(100, now_us() - 3_600_000_000, &d.codex, "codex", true);
    procs.add(200, now_us() - 500_000, &d.lab, "codex", true);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.codex.join(UUID_A), "").unwrap();
    std::fs::write(d.codex.join(".coordination.lock"), "").unwrap();
    assert!(w.poll(POLL_MS).is_empty(), "waits for the grace");
    let got = w.poll(POLL_MS + OPEN_GRACE_MS);
    assert_eq!(
        got,
        vec![Opened {
            key: key(AgentId::Codex, UUID_A),
            cwd: d.lab.clone(),
            pid: 200,
            start_us: procs.start_us(200).unwrap(),
        }]
    );
    // 같은 파일은 다시 내지 않는다.
    assert!(w.poll(2 * POLL_MS + OPEN_GRACE_MS).is_empty());
}

#[test]
fn codex_tui_started_after_file_is_not_used() {
    let d = dirs();
    let procs = Fake::default();
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.codex.join(UUID_A), "").unwrap();
    // 파일보다 한참 뒤에 시작한 프로세스는 그 파일을 만들 수 없다.
    procs.add(300, now_us() + 60_000_000, &d.lab, "codex", true);
    assert!(w.poll(POLL_MS).is_empty());
}

#[test]
fn ignores_files_from_before_start() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(200, now_us() - 500_000, &d.lab, "codex", true);
    procs.add(300, now_us(), &d.lab, "copilot", false);
    std::fs::write(d.codex.join(UUID_A), "").unwrap();
    std::fs::create_dir_all(d.copilot.join(UUID_B)).unwrap();
    std::fs::write(d.copilot.join(UUID_B).join("inuse.300.lock"), "300").unwrap();
    std::fs::write(d.agy.join("crash_300_x.log"), "").unwrap();
    let mut w = watcher(&d, &procs);
    settle();
    // 이미 있던 파일에 덧붙여도 새 세션이 아니다.
    std::fs::write(d.codex.join(UUID_A), "more").unwrap();
    assert!(w.poll(POLL_MS).is_empty());
    assert!(w.poll(2 * POLL_MS).is_empty());
}

#[test]
fn poll_waits_for_interval() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(200, now_us() - 500_000, &d.lab, "codex", true);
    let mut w = watcher(&d, &procs);
    assert!(w.poll(POLL_MS).is_empty());
    settle();
    std::fs::write(d.codex.join(UUID_A), "").unwrap();
    assert!(w.poll(POLL_MS + 1).is_empty(), "too soon");
    assert!(
        w.poll(2 * POLL_MS).is_empty(),
        "found, waiting for the grace"
    );
    assert_eq!(w.poll(2 * POLL_MS + OPEN_GRACE_MS).len(), 1);
}

fn copilot_session(d: &Dirs, id: &str, pid: Option<u32>, cwd: &Path, client: &str) {
    let dir = d.copilot.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("workspace.yaml"),
        format!("id: {id}\ncwd: {}\nclient_name: {client}\n", cwd.display()),
    )
    .unwrap();
    if let Some(p) = pid {
        std::fs::write(dir.join(format!("inuse.{p}.lock")), p.to_string()).unwrap();
    }
}

#[test]
fn copilot_session_dir_opens_session() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(300, now_us(), Path::new("/elsewhere"), "copilot", false);
    let mut w = watcher(&d, &procs);
    settle();
    copilot_session(&d, UUID_B, Some(300), &d.lab, "github/cli");
    assert!(w.poll(POLL_MS).is_empty());
    let got = w.poll(POLL_MS + OPEN_GRACE_MS);
    assert_eq!(
        got,
        vec![Opened {
            key: key(AgentId::Copilot, UUID_B),
            cwd: d.lab.clone(),
            pid: 300,
            start_us: procs.start_us(300).unwrap(),
        }]
    );
}

#[test]
fn copilot_waits_for_inuse_lock() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(300, now_us(), &d.lab, "copilot", false);
    let mut w = watcher(&d, &procs);
    settle();
    copilot_session(&d, UUID_B, None, &d.lab, "github/cli");
    assert!(w.poll(POLL_MS).is_empty());
    // 폴더 안 파일은 상위 폴더 mtime을 바꾸지 않는다: 기다리는 항목으로 다시 본다.
    std::fs::write(d.copilot.join(UUID_B).join("inuse.300.lock"), "300").unwrap();
    let mut got = w.poll(2 * POLL_MS);
    got.extend(w.poll((2 * POLL_MS).max(POLL_MS + OPEN_GRACE_MS)));
    assert_eq!(got.len(), 1);
}

#[test]
fn copilot_headless_and_other_clients_are_skipped() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(300, now_us(), &d.lab, "copilot -p hello", false);
    procs.add(301, now_us(), &d.lab, "copilot", false);
    let mut w = watcher(&d, &procs);
    settle();
    copilot_session(&d, UUID_B, Some(300), &d.lab, "github/cli");
    copilot_session(&d, UUID_A, Some(301), &d.lab, "vscode/other");
    assert!(w.poll(POLL_MS).is_empty());
    assert!(w.poll(POLL_MS + OPEN_GRACE_MS).is_empty());
}

/// VS Code의 Copilot 에이전트 호스트(`copilot-runtime --headless --stdio`)는 `workspace.yaml` 없이
/// 잠금 파일만 둔 세션 폴더를 만든다. 대화형 CLI가 아니므로 펫을 띄우지 않는다(실측 2026-12-19).
#[test]
fn copilot_editor_runtime_is_skipped() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(
        302,
        now_us(),
        Path::new("/"),
        "/Applications/Visual Studio Code.app/Contents/Resources/app/node_modules.asar.unpacked/@microsoft/copilot-sdk-darwin-arm64/prebuilds/darwin-arm64/copilot-runtime --headless --no-auto-update --log-level info --stdio --no-auto-login",
        false,
    );
    let mut w = watcher(&d, &procs);
    settle();
    let dir = d.copilot.join(UUID_B);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("inuse.302.lock"), "302").unwrap();
    assert!(w.poll(POLL_MS).is_empty());
    assert!(w.poll(POLL_MS + OPEN_GRACE_MS).is_empty());
}

#[test]
fn agy_crash_file_opens_pid_session() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(
        400,
        now_us(),
        &d.lab,
        "agy --settings {\"trustedWorkspaces\":[]}",
        false,
    );
    procs.add(401, now_us(), &d.lab, "agy -p hello", false);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.agy.join("crash_400_7456dafd.log"), "").unwrap();
    std::fs::write(d.agy.join("crash_401_aaaa.log"), "").unwrap();
    assert!(w.poll(POLL_MS).is_empty());
    let got = w.poll(POLL_MS + OPEN_GRACE_MS);
    assert_eq!(
        got,
        vec![Opened {
            key: key(AgentId::Antigravity, "pid-400"),
            cwd: d.lab.clone(),
            pid: 400,
            start_us: procs.start_us(400).unwrap(),
        }]
    );
}

#[test]
fn gone_process_is_dropped() {
    let d = dirs();
    let procs = Fake::default();
    let mut w = watcher(&d, &procs);
    settle();
    // 프로세스가 이미 없으면(agy가 곧바로 끝남) 펫을 만들지 않는다.
    std::fs::write(d.agy.join("crash_999_x.log"), "").unwrap();
    assert!(w.poll(POLL_MS).is_empty());
    assert!(w.poll(POLL_MS + 20_000).is_empty());
}

/// Orca가 사용량을 읽으려고 agy를 띄우는 폴더(2026-12-17 실측).
const ORCA_PROBE: &str = "/Users/dev/Library/Application Support/orca/rate-limit-pty-cwd";

#[test]
fn app_data_dir_rule() {
    for p in [
        ORCA_PROBE,
        "/Users/dev/Library/Application Support/Some App",
        "/Users/dev/Library/Caches/com.example.app/tmp",
        "/Users/dev/Library/Containers/com.example.app/Data",
        "/Users/dev/Library/Group Containers/group.example/x",
        "/Library/Application Support/Vendor",
        "/Users/dev/Library/Caches",
    ] {
        assert!(is_app_data_dir(Path::new(p)), "{p}");
    }
    for p in [
        "/Users/dev/Developer/project",
        "/Users/dev/Library",
        "/Users/dev/Library/Mobile Documents/com~apple~CloudDocs/project",
        "/Users/dev/code/Library/Caches/x",
        "/Users/dev",
        "/",
        "Library/Caches/x",
    ] {
        assert!(!is_app_data_dir(Path::new(p)), "{p}");
    }
}

#[test]
fn app_data_cwd_sessions_are_skipped() {
    let d = dirs();
    let procs = Fake::default();
    // pty로 띄워 대화형처럼 보이는 agy(`-p` 없음)와 앱 캐시 폴더의 Copilot.
    procs.add(400, now_us(), Path::new(ORCA_PROBE), "agy", false);
    procs.add(300, now_us(), Path::new("/elsewhere"), "copilot", false);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.agy.join("crash_400_x.log"), "").unwrap();
    copilot_session(
        &d,
        UUID_B,
        Some(300),
        Path::new("/Users/dev/Library/Caches/some.app/run"),
        "github/cli",
    );
    assert!(w.poll(POLL_MS).is_empty());
    assert!(w.poll(POLL_MS + OPEN_GRACE_MS).is_empty());
    assert!(w.poll(POLL_MS + 10 * OPEN_GRACE_MS).is_empty());
}

#[test]
fn exit_within_grace_never_shown() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(400, now_us(), &d.lab, "agy", false);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.agy.join("crash_400_x.log"), "").unwrap();
    assert!(w.poll(POLL_MS).is_empty());
    // 기다리는 사이 끝났다(짧은 탐침).
    procs.remove(400);
    assert!(w.poll(POLL_MS + OPEN_GRACE_MS).is_empty());
    assert!(w.poll(POLL_MS + 10 * OPEN_GRACE_MS).is_empty());
}

#[test]
fn reused_pid_within_grace_never_shown() {
    let d = dirs();
    let procs = Fake::default();
    let start = now_us();
    procs.add(400, start, &d.lab, "agy", false);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.agy.join("crash_400_x.log"), "").unwrap();
    assert!(w.poll(POLL_MS).is_empty());
    procs.add(400, start + 5_000_000, &d.lab, "vim", false);
    assert!(w.poll(POLL_MS + OPEN_GRACE_MS).is_empty());
}

#[test]
fn living_past_grace_is_shown_once() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(400, now_us(), &d.lab, "agy", false);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.agy.join("crash_400_x.log"), "").unwrap();
    assert!(w.poll(POLL_MS).is_empty());
    // 기다림은 폴더를 보는 간격과 따로 부를 때마다 확인한다.
    assert!(w.poll(POLL_MS + OPEN_GRACE_MS - 1).is_empty());
    let got = w.poll(POLL_MS + OPEN_GRACE_MS);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].key, key(AgentId::Antigravity, "pid-400"));
    assert!(w.poll(POLL_MS + 3 * OPEN_GRACE_MS).is_empty());
}

#[test]
fn take_held_by_key_or_pid() {
    let d = dirs();
    let procs = Fake::default();
    procs.add(400, now_us(), &d.lab, "agy", false);
    procs.add(300, now_us(), &d.lab, "copilot", false);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.agy.join("crash_400_x.log"), "").unwrap();
    copilot_session(&d, UUID_B, Some(300), &d.lab, "github/cli");
    assert!(w.poll(POLL_MS).is_empty());
    // 다른 에이전트의 같은 pid는 아니다.
    assert_eq!(w.take_held(&key(AgentId::Codex, "x"), Some(400)), None);
    // agy hook은 대화 id로 오지만 agy pid가 같다.
    let agy = w.take_held(&key(AgentId::Antigravity, "conv-1"), Some(400));
    assert_eq!(
        agy.map(|o| o.key),
        Some(key(AgentId::Antigravity, "pid-400"))
    );
    // Copilot hook은 같은 세션 id로 온다.
    let cop = w.take_held(&key(AgentId::Copilot, UUID_B), None);
    assert_eq!(cop.map(|o| o.pid), Some(300));
    // 꺼낸 세션은 기다림이 끝나도 다시 내지 않는다.
    assert!(w.poll(POLL_MS + OPEN_GRACE_MS).is_empty());
}

/// 기다림이 끝날 때까지 폴더를 본 결과를 키 순으로.
fn opened_after_grace(w: &mut OpenWatcher, at: u64) -> Vec<(String, u32)> {
    let mut got: Vec<(String, u32)> = w
        .poll(at)
        .into_iter()
        .chain(w.poll(at + OPEN_GRACE_MS))
        .map(|o| (o.key.id, o.pid))
        .collect();
    got.sort();
    got
}

#[test]
fn codex_tuis_started_together_match_in_start_order() {
    // 작업 공간 복원(cmux, Orca): TUI 둘이 0.5초 차이로 뜨고 파일은 시작한 차례로 생긴다.
    let d = dirs();
    let procs = Fake::default();
    let t = now_us();
    procs.add(100, t - 1_500_000, &d.lab.join("a"), "codex", true);
    procs.add(200, t - 1_000_000, &d.lab.join("b"), "codex", true);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.codex.join(UUID_B), "").unwrap();
    settle();
    std::fs::write(d.codex.join(UUID_A), "").unwrap();
    // 먼저 생긴 파일(B)이 먼저 시작한 TUI(100)의 것이다. 이름 순(A 먼저)으로 풀지 않는다.
    assert_eq!(
        opened_after_grace(&mut w, POLL_MS),
        vec![(UUID_A.to_string(), 200), (UUID_B.to_string(), 100)]
    );
}

#[test]
fn codex_first_file_goes_to_earliest_new_tui() {
    let d = dirs();
    let procs = Fake::default();
    let t = now_us();
    procs.add(100, t - 1_500_000, &d.lab.join("a"), "codex", true);
    procs.add(200, t - 1_000_000, &d.lab.join("b"), "codex", true);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.codex.join(UUID_A), "").unwrap();
    // 200의 파일은 아직 없다: 지금 파일은 먼저 시작한 100의 것이다.
    assert_eq!(
        opened_after_grace(&mut w, POLL_MS),
        vec![(UUID_A.to_string(), 100)]
    );
    settle();
    std::fs::write(d.codex.join(UUID_B), "").unwrap();
    assert_eq!(
        opened_after_grace(&mut w, 3 * POLL_MS + OPEN_GRACE_MS),
        vec![(UUID_B.to_string(), 200)]
    );
}

#[test]
fn codex_new_in_claimed_tui_hands_over_to_same_pid() {
    // `/new`·`/resume`: 이미 세션을 준 TUI가 새 파일을 만든다. 다른 TUI는 없다.
    let d = dirs();
    let procs = Fake::default();
    procs.add(100, now_us() - 500_000, &d.lab, "codex", true);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.codex.join(UUID_A), "").unwrap();
    assert_eq!(
        opened_after_grace(&mut w, POLL_MS),
        vec![(UUID_A.to_string(), 100)]
    );
    settle();
    std::fs::write(d.codex.join(UUID_B), "").unwrap();
    assert_eq!(
        opened_after_grace(&mut w, 3 * POLL_MS + OPEN_GRACE_MS),
        vec![(UUID_B.to_string(), 100)]
    );
}

#[test]
fn codex_ambiguous_source_is_not_guessed() {
    // 앱을 켜기 전 TUI(50)와 앱이 세션을 준 TUI(100). 새 파일이 어느 쪽 `/new`인지 알 수 없으면
    // 틀린 pid(창, 생존 확인)를 주지 않고 첫 hook에 맡긴다.
    let d = dirs();
    let procs = Fake::default();
    procs.add(
        50,
        now_us() - 3_600_000_000,
        &d.lab.join("old"),
        "codex",
        true,
    );
    procs.add(100, now_us() - 500_000, &d.lab, "codex", true);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.codex.join(UUID_A), "").unwrap();
    assert_eq!(
        opened_after_grace(&mut w, POLL_MS),
        vec![(UUID_A.to_string(), 100)]
    );
    settle();
    std::fs::write(d.codex.join(UUID_B), "").unwrap();
    let mut got = Vec::new();
    for i in 0..10 {
        got.extend(w.poll(3 * POLL_MS + i * POLL_MS));
    }
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn codex_non_tui_subcommands_are_not_tuis() {
    for a in [
        "codex",
        "/Users/dev/.local/bin/codex --model o3",
        "codex resume --last",
        "codex fork",
        "codex fix the exec path",
    ] {
        assert!(is_codex_tui_args(a), "{a}");
    }
    for a in [
        "codex exec hi",
        "codex e hi",
        "codex review",
        "codex login",
        "codex logout",
        "codex mcp list",
        "codex mcp-server",
        "/x/codex app-server --listen unix://",
        "codex --full-auto exec hi",
        "codex completion zsh",
    ] {
        assert!(!is_codex_tui_args(a), "{a}");
    }
}

/// 파일 생성 시각을 바꾸는 API(`FileTimesExt::set_created`)가 macOS 것이라 macOS에서만 돈다.
#[cfg(target_os = "macos")]
#[test]
fn codex_slow_new_tui_beats_claimed_tui() {
    use std::os::macos::fs::FileTimesExt;

    // 신뢰 확인에 오래 머문 새 TUI(파일보다 10초 넘게 먼저 시작)는 세션을 받은 다른 TUI가 있어도 그
    // 파일의 주인이다(앱을 켠 뒤 시작했고 아직 세션이 없다).
    let d = dirs();
    let procs = Fake::default();
    procs.add(100, now_us() - 500_000, &d.lab, "codex", true);
    let mut w = watcher(&d, &procs);
    settle();
    std::fs::write(d.codex.join(UUID_A), "").unwrap();
    assert_eq!(
        opened_after_grace(&mut w, POLL_MS),
        vec![(UUID_A.to_string(), 100)]
    );
    let t = now_us();
    procs.add(300, t + 1_000_000, &d.lab.join("slow"), "codex", true);
    settle();
    let f = d.codex.join(UUID_B);
    std::fs::write(&f, "").unwrap();
    let born = SystemTime::UNIX_EPOCH + std::time::Duration::from_micros(t + 20_000_000);
    std::fs::File::options()
        .write(true)
        .open(&f)
        .unwrap()
        .set_times(
            std::fs::FileTimes::new()
                .set_created(born)
                .set_modified(born),
        )
        .unwrap();
    assert_eq!(
        opened_after_grace(&mut w, 3 * POLL_MS + OPEN_GRACE_MS),
        vec![(UUID_B.to_string(), 300)]
    );
}
