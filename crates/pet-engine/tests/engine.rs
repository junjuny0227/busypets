//! 엔진 통합 테스트. 임시 레포와 worktree 2개를 만들고, `pet-agents` fixture로 만든 요청을 `handle`에 넣는다.
//! fixture의 `/Users/dev/…` 경로는 임시 레포 경로로 바꾼다.
//!
//! `pre_edit_reply_uses_cached_touches_only`가 프로세스 환경(`PATH`)을 바꾸므로 모든 테스트를 한 줄로 돌린다.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pet_agents::all_connectors;
use pet_core::session::PetState;
use pet_core::view::Snapshot;
use pet_engine::{
    AppConfig, ConfigError, Engine, EngineConfig, ProcInfo, SizeStep, load_config, save_config,
    try_load_config,
};
use pet_ipc::{FORWARDED_ENV, HookRequest};
use serde_json::{Value, json};
use tempfile::TempDir;

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// fixture가 기록된 실험 폴더.
const LAB: &str = "/Users/dev/agent-pet/spikes/out/hook-lab";
/// Antigravity fixture가 기록된 실험 폴더.
const AGY_LAB: &str = "/Users/dev/Developer/junjuny0227/busypets/target/e2e/agy-conn-lab";

const SRC: &str = "pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

pub fn mul(a: i32, b: i32) -> i32 {
    a * b
}
";

const T0: u64 = 1_000_000;

fn git(dir: &Path, args: &[&str]) {
    let st = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(st.status.success(), "git {args:?}: {st:?}");
}

/// 레포 `api`(main)와 linked worktree `api-b`(feat-b).
struct Lab {
    _tmp: TempDir,
    root: PathBuf,
    a: PathBuf,
    b: PathBuf,
    transcript: PathBuf,
}

fn lab() -> Lab {
    lab_with(SRC)
}

/// `src/lib.rs` 내용을 정해 만드는 `lab`.
fn lab_with(src: &str) -> Lab {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let a = root.join("api");
    std::fs::create_dir_all(a.join("src")).unwrap();
    git(&a, &["init", "-q", "-b", "main"]);
    std::fs::write(a.join("src/lib.rs"), src).unwrap();
    std::fs::write(a.join(".gitignore"), "target/\n").unwrap();
    git(&a, &["add", "-A"]);
    git(&a, &["commit", "-q", "-m", "init"]);
    git(&a, &["worktree", "add", "-q", "../api-b", "-b", "feat-b"]);
    let b = root.join("api-b");
    // Codex 대화형 세션 기록 첫 줄(헤드리스 판별용).
    let transcript = root.join("codex-cli.jsonl");
    std::fs::copy(
        fixture_path("codex", "transcript-head.cli.jsonl"),
        &transcript,
    )
    .unwrap();
    Lab {
        _tmp: tmp,
        root,
        a,
        b,
        transcript,
    }
}

fn fixture_path(agent: &str, name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pet-agents/tests/fixtures")
        .join(agent)
        .join(name)
}

/// fixture 기록을 읽어 `LAB`을 `cwd`로 바꾸고 `edit`로 고친 뒤 요청으로 만든다.
fn req(agent: &str, name: &str, cwd: &Path, edit: impl FnOnce(&mut Value)) -> HookRequest {
    let text = std::fs::read_to_string(fixture_path(agent, name)).unwrap();
    let text = text
        .replace(LAB, cwd.to_str().unwrap())
        .replace(AGY_LAB, cwd.to_str().unwrap());
    let mut rec: Value = serde_json::from_str(&text).unwrap();
    edit(&mut rec);
    let arg = |flag: &str| {
        let args = rec["argv"].as_array()?;
        let i = args.iter().position(|a| a.as_str() == Some(flag))?;
        args.get(i + 1)?.as_str().map(str::to_owned)
    };
    HookRequest {
        agent: rec["agent"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| arg("--agent"))
            .unwrap(),
        event: arg("--event"),
        ppid: rec["ppid"].as_u64().map(|p| p as u32),
        env: rec["env"]
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(k, _)| FORWARDED_ENV.contains(&k.as_str()))
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default(),
        payload: rec["input"].clone(),
    }
}

const CLAUDE_A: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const CODEX_B: &str = "bbbbbbbb-0000-0000-0000-000000000002";

fn engine(app: AppConfig) -> Engine {
    engine_cfg(EngineConfig::new(
        PathBuf::from("/nonexistent-data"),
        "busypets".into(),
        app,
    ))
}

fn engine_cfg(cfg: EngineConfig) -> Engine {
    Engine::new(cfg, all_connectors())
        .with_proc_info(|_| None)
        .with_merge_check(|_, _| Ok(vec![]))
}

/// claude 요청. `entry`는 `CLAUDE_CODE_ENTRYPOINT`(`cli` 대화형, `sdk-cli` 헤드리스).
fn claude(
    name: &str,
    cwd: &Path,
    session: &str,
    entry: &str,
    f: impl FnOnce(&mut Value),
) -> HookRequest {
    req("claude", name, cwd, |r| {
        r["input"]["session_id"] = json!(session);
        r["env"]["CLAUDE_CODE_ENTRYPOINT"] = json!(entry);
        r["env"]["CLAUDE_PID"] = json!(pid_of(session).to_string());
        r["ppid"] = json!(pid_of(session) + 1000);
        f(r)
    })
}

fn pid_of(session: &str) -> u64 {
    session.bytes().map(u64::from).sum()
}

fn claude_edit(
    name: &str,
    cwd: &Path,
    session: &str,
    entry: &str,
    old: &str,
    new: &str,
) -> HookRequest {
    let file = cwd.join("src/lib.rs");
    claude(name, cwd, session, entry, |r| {
        r["input"]["tool_input"] = json!({
            "file_path": file.to_str().unwrap(),
            "old_string": old,
            "new_string": new,
            "replace_all": false,
        });
    })
}

/// claude 세션이 `src/lib.rs`의 `old`를 `new`로 고친다(Pre, 파일 쓰기, Post). Pre의 stdout을 돌려준다.
fn claude_edits(
    e: &Engine,
    cwd: &Path,
    session: &str,
    entry: &str,
    old: &str,
    new: &str,
    at: u64,
) -> String {
    let pre = e.handle(
        claude_edit("PreToolUse.json", cwd, session, entry, old, new),
        at,
    );
    replace_in_file(&cwd.join("src/lib.rs"), old, new);
    e.handle(
        claude_edit("PostToolUse.json", cwd, session, entry, old, new),
        at + 1,
    );
    pre.stdout
}

fn claude_start(e: &Engine, cwd: &Path, session: &str, entry: &str, at: u64) {
    e.handle(claude("SessionStart.json", cwd, session, entry, |_| {}), at);
}

fn replace_in_file(path: &Path, old: &str, new: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(old), "{old:?} not in {}", path.display());
    std::fs::write(path, text.replacen(old, new, 1)).unwrap();
}

fn codex(
    name: &str,
    lab: &Lab,
    cwd: &Path,
    session: &str,
    f: impl FnOnce(&mut Value),
) -> HookRequest {
    let transcript = lab.transcript.to_str().unwrap().to_owned();
    req("codex", name, cwd, |r| {
        r["input"]["session_id"] = json!(session);
        r["input"]["transcript_path"] = json!(transcript);
        f(r)
    })
}

fn codex_prompt(e: &Engine, lab: &Lab, cwd: &Path, session: &str, at: u64) {
    e.handle(
        codex("UserPromptSubmit.json", lab, cwd, session, |_| {}),
        at,
    );
}

/// codex `apply_patch` 한 덩어리(경로는 cwd 기준 상대 경로).
fn patch(old: &str, new: &str) -> String {
    let mut p = String::from("*** Begin Patch\n*** Update File: src/lib.rs\n@@\n");
    for l in old.lines() {
        p.push_str(&format!("-{l}\n"));
    }
    for l in new.lines() {
        p.push_str(&format!("+{l}\n"));
    }
    p.push_str("*** End Patch");
    p
}

fn codex_pre(
    e: &Engine,
    lab: &Lab,
    cwd: &Path,
    session: &str,
    old: &str,
    new: &str,
    at: u64,
) -> String {
    let cmd = patch(old, new);
    e.handle(
        codex("PreToolUse.json", lab, cwd, session, |r| {
            r["input"]["tool_input"]["command"] = json!(cmd);
        }),
        at,
    )
    .stdout
}

fn codex_post(e: &Engine, lab: &Lab, cwd: &Path, session: &str, old: &str, new: &str, at: u64) {
    let cmd = patch(old, new);
    replace_in_file(&cwd.join("src/lib.rs"), old, new);
    e.handle(
        codex("PostToolUse.json", lab, cwd, session, |r| {
            r["input"]["tool_input"]["command"] = json!(cmd);
        }),
        at,
    );
}

fn context(stdout: &str) -> String {
    let v: Value = serde_json::from_str(stdout).unwrap_or_else(|e| panic!("{stdout:?}: {e}"));
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn levels(s: &Snapshot) -> Vec<u8> {
    s.conflicts.iter().map(|c| c.level).collect()
}

const ADD_BODY: &str = "    a + b\n";
const ADD_A: &str = "    a + b + 1\n";
const ADD_B: &str = "    a + b + 2\n";
const MUL_BODY: &str = "    a * b\n";
const MUL_B: &str = "    a * b * 1\n";

/// claude A가 worktree a에서 `add`를 고치고, codex B가 worktree b에서 프롬프트를 받은 상태.
fn a_edited_add_b_prompted(e: &Engine, lab: &Lab) {
    claude_start(e, &lab.a, CLAUDE_A, "cli", T0);
    let a_pre = claude_edits(e, &lab.a, CLAUDE_A, "cli", ADD_BODY, ADD_A, T0 + 10);
    assert_eq!(a_pre, "", "A edits first and gets no warning");
    codex_prompt(e, lab, &lab.b, CODEX_B, T0 + 20);
}

#[test]
fn two_agents_same_function_warns_second_editor() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    a_edited_add_b_prompted(&e, &lab);

    let out = codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
    let text = context(&out);
    assert!(
        text.starts_with("⚠ busypets: Another agent is editing the same function."),
        "{text}"
    );
    assert!(text.contains("claude · "), "{text}");
    assert!(text.contains("`add()` in src/lib.rs"), "{text}");
    assert!(
        text.contains(&format!("git -C {} diff -- src/lib.rs", lab.a.display())),
        "{text}"
    );

    codex_post(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 40);
    e.recompute(T0 + 50);
    let snap = e.snapshot();
    assert_eq!(levels(&snap), vec![2]);
    let c = &snap.conflicts[0];
    assert_eq!(c.function.as_deref(), Some("add"));
    assert_eq!(c.file, "src/lib.rs");
    assert_eq!(c.warned_at_ms, Some(T0 + 30));
    for s in &snap.sessions {
        assert_eq!(s.info.state, PetState::Conflict { level: 2 });
    }
}

#[test]
fn same_file_different_function_no_warning_but_glare() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    a_edited_add_b_prompted(&e, &lab);

    let out = codex_pre(&e, &lab, &lab.b, CODEX_B, MUL_BODY, MUL_B, T0 + 30);
    assert_eq!(out, "");
    codex_post(&e, &lab, &lab.b, CODEX_B, MUL_BODY, MUL_B, T0 + 40);
    e.recompute(T0 + 50);
    let snap = e.snapshot();
    assert_eq!(levels(&snap), vec![1]);
    assert_eq!(snap.conflicts[0].warned_at_ms, None);
}

#[test]
fn same_worktree_same_file_warns() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    claude_start(&e, &lab.a, CLAUDE_A, "cli", T0);
    claude_edits(&e, &lab.a, CLAUDE_A, "cli", ADD_BODY, ADD_A, T0 + 10);
    codex_prompt(&e, &lab, &lab.a, CODEX_B, T0 + 20);

    let out = codex_pre(&e, &lab, &lab.a, CODEX_B, MUL_BODY, MUL_B, T0 + 30);
    let text = context(&out);
    assert!(
        text.starts_with("⚠ busypets: Another agent is editing src/lib.rs in this same working directory (claude · "),
        "{text}"
    );
}

#[test]
fn warnings_disabled_returns_empty_stdout() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig {
        conflict_warnings: false,
        ..AppConfig::default()
    });
    a_edited_add_b_prompted(&e, &lab);
    assert_eq!(
        codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30),
        ""
    );

    // 다시 켜면 같은 상황에서 경고한다.
    e.set_app_config(AppConfig::default());
    assert_ne!(
        codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 40),
        ""
    );
}

/// claude 세션이 셸 명령 `command`를 시작한다(PreToolUse Bash).
fn claude_bash(e: &Engine, cwd: &Path, command: &str, at: u64) {
    e.handle(
        claude("PreToolUse.json", cwd, CLAUDE_A, "cli", |r| {
            r["input"]["tool_name"] = json!("Bash");
            r["input"]["tool_input"] = json!({ "command": command });
        }),
        at,
    );
}

fn only_state(e: &Engine) -> PetState {
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1, "{:?}", snap.sessions);
    snap.sessions[0].info.state
}

/// 설정 창이나 손으로 고친 `build_patterns`는 앱을 다시 열지 않아도 다음 이벤트부터 듣는다.
#[test]
fn build_patterns_apply_live() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    claude_start(&e, &lab.a, CLAUDE_A, "cli", T0);
    claude_bash(&e, &lab.a, "nox -s tests", T0 + 10);
    assert_eq!(only_state(&e), PetState::Thinking, "not a default pattern");

    e.set_app_config(AppConfig {
        build_patterns: Some(vec!["nox".into()]),
        ..AppConfig::default()
    });
    claude_bash(&e, &lab.a, "nox -s tests", T0 + 20);
    assert_eq!(only_state(&e), PetState::Building, "new pattern is live");
    claude_bash(&e, &lab.a, "cargo test", T0 + 30);
    assert_eq!(only_state(&e), PetState::Thinking, "defaults replaced");

    // 틀린 정규식이 하나라도 있으면 앞의 패턴을 그대로 쓴다.
    e.set_app_config(AppConfig {
        build_patterns: Some(vec!["just build".into(), "(".into()]),
        ..AppConfig::default()
    });
    claude_bash(&e, &lab.a, "nox -s tests", T0 + 40);
    assert_eq!(only_state(&e), PetState::Building, "invalid set keeps old");
    claude_bash(&e, &lab.a, "just build", T0 + 50);
    assert_eq!(
        only_state(&e),
        PetState::Thinking,
        "invalid set not half-applied"
    );

    // 비우면 기본값으로 돌아간다.
    e.set_app_config(AppConfig::default());
    claude_bash(&e, &lab.a, "nox -s tests", T0 + 60);
    assert_eq!(only_state(&e), PetState::Thinking);
    claude_bash(&e, &lab.a, "cargo test", T0 + 70);
    assert_eq!(only_state(&e), PetState::Building);
}

#[test]
fn pre_edit_reply_uses_cached_touches_only() {
    let _g = serial();
    // 같은 상황을 git이 있는 환경과 없는 환경에서 각각 만들고 답을 비교한다.
    let run = |strip_git: bool| -> (String, Duration, PathBuf) {
        let lab = lab();
        let e = engine(AppConfig::default());
        a_edited_add_b_prompted(&e, &lab);
        let empty = lab.root.join("empty-bin");
        std::fs::create_dir_all(&empty).unwrap();
        let saved = std::env::var_os("PATH");
        if strip_git {
            // SAFETY: 이 파일의 테스트는 SERIAL로 한 줄로 돌고, 엔진은 스레드를 띄우지 않았다.
            unsafe { std::env::set_var("PATH", &empty) };
        }
        let started = Instant::now();
        let out = codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
        let took = started.elapsed();
        if strip_git {
            match &saved {
                Some(p) => unsafe { std::env::set_var("PATH", p) },
                None => unsafe { std::env::remove_var("PATH") },
            }
        }
        let root = lab.root.clone();
        (out.replace(root.to_str().unwrap(), "<root>"), took, root)
    };
    let (with_git, _, _) = run(false);
    let (without_git, took, _) = run(true);
    assert!(context(&with_git).contains("`add()`"), "{with_git}");
    assert_eq!(without_git, with_git);
    assert!(
        took <= Duration::from_millis(10),
        "pre-edit reply took {took:?}"
    );
}

#[test]
fn session_end_clears_conflict() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    a_edited_add_b_prompted(&e, &lab);
    codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
    codex_post(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 40);
    e.recompute(T0 + 50);
    assert_eq!(levels(&e.snapshot()), vec![2]);

    e.handle(
        claude("SessionEnd.json", &lab.a, CLAUDE_A, "cli", |_| {}),
        T0 + 60,
    );
    let snap = e.snapshot();
    assert!(snap.conflicts.is_empty(), "{:?}", snap.conflicts);
    assert_eq!(snap.sessions.len(), 1);
    assert_ne!(snap.sessions[0].info.state, PetState::Conflict { level: 2 });
}

#[test]
fn merge_conflict_raises_to_level_3() {
    let _g = serial();
    let lab = lab();
    // 실제 `git merge-tree`를 쓴다.
    let e = Engine::new(
        EngineConfig::new(
            PathBuf::from("/nonexistent-data"),
            "busypets".into(),
            AppConfig::default(),
        ),
        all_connectors(),
    )
    .with_proc_info(|_| None);
    a_edited_add_b_prompted(&e, &lab);
    codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
    codex_post(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 40);
    assert_eq!(levels(&e.snapshot()), vec![2]);

    e.recompute(T0 + 50);
    let snap = e.snapshot();
    assert_eq!(levels(&snap), vec![3]);
    assert!(
        snap.sessions
            .iter()
            .all(|s| s.info.state == PetState::Conflict { level: 3 })
    );

    // 10분 뒤 B가 같은 함수를 또 고치려 하면 3단계 문구로 경고한다.
    let out = codex_pre(
        &e,
        &lab,
        &lab.b,
        CODEX_B,
        ADD_B,
        "    a + b + 3\n",
        T0 + 30 + 600_000,
    );
    let text = context(&out);
    assert!(
        text.starts_with("⚠ busypets: A merge conflict with another agent is already certain."),
        "{text}"
    );
}

#[test]
fn merge_error_keeps_level_2() {
    let _g = serial();
    let lab = lab();
    let e = Engine::new(
        EngineConfig::new(
            PathBuf::from("/nonexistent-data"),
            "busypets".into(),
            AppConfig::default(),
        ),
        all_connectors(),
    )
    .with_proc_info(|_| None);
    a_edited_add_b_prompted(&e, &lab);
    codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
    codex_post(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 40);
    assert_eq!(levels(&e.snapshot()), vec![2]);

    // worktree b를 지워 merge-tree 준비가 실패하게 한다.
    std::fs::remove_dir_all(&lab.b).unwrap();
    e.recompute(T0 + 50);
    assert_eq!(levels(&e.snapshot()), vec![2]);
}

#[test]
fn slow_repo_checks_merge_only_after_edit() {
    let _g = serial();
    let lab = lab();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let mut cfg = EngineConfig::new(
        PathBuf::from("/nonexistent-data"),
        "busypets".into(),
        AppConfig::default(),
    );
    cfg.merge_slow_ms = 0;
    let e = Engine::new(cfg, all_connectors())
        .with_proc_info(|_| None)
        .with_merge_check(move |_, _| {
            counter.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(1));
            Ok(vec![])
        });
    a_edited_add_b_prompted(&e, &lab);
    codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
    codex_post(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 40);

    e.recompute(T0 + 50);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "first check runs and marks the repo slow"
    );
    e.recompute(T0 + 10_050);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "periodic recompute skips the slow repo"
    );
    e.recompute(T0 + 20_050);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    claude_edits(
        &e,
        &lab.a,
        CLAUDE_A,
        "cli",
        "pub fn add",
        "pub fn add ",
        T0 + 20_100,
    );
    e.recompute(T0 + 30_100);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "recompute after an edit checks again"
    );
    e.recompute(T0 + 40_100);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn headless_session_never_warns_or_conflicts() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    let b = "cccccccc-0000-0000-0000-000000000003";
    claude_start(&e, &lab.a, CLAUDE_A, "sdk-cli", T0);
    claude_edits(&e, &lab.a, CLAUDE_A, "sdk-cli", ADD_BODY, ADD_A, T0 + 10);
    claude_start(&e, &lab.b, b, "cli", T0 + 20);

    let out = claude_edits(&e, &lab.b, b, "cli", ADD_BODY, ADD_B, T0 + 30);
    assert_eq!(out, "");
    e.recompute(T0 + 50);
    let snap = e.snapshot();
    assert!(snap.conflicts.is_empty(), "{:?}", snap.conflicts);
    let a = snap
        .sessions
        .iter()
        .find(|s| s.info.key.id == CLAUDE_A)
        .unwrap();
    assert!(!a.info.visible);
    let bv = snap.sessions.iter().find(|s| s.info.key.id == b).unwrap();
    assert!(bv.info.visible);

    // 헤드리스 세션이 나중에 고쳐도 경고받지 않는다.
    let out = claude_edits(
        &e,
        &lab.a,
        CLAUDE_A,
        "sdk-cli",
        "pub fn add",
        "pub fn add ",
        T0 + 60,
    );
    assert_eq!(out, "");
}

#[test]
fn copilot_subagent_event_does_not_create_pet() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    e.handle(
        req("copilot", "userPromptSubmitted.json", &lab.a, |_| {}),
        T0,
    );
    e.handle(req("copilot", "sessionStart.json", &lab.a, |_| {}), T0 + 1);
    assert_eq!(e.snapshot().sessions.len(), 1);

    e.handle(
        req("copilot", "preToolUse.subagent.json", &lab.a, |_| {}),
        T0 + 2,
    );
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1);
    assert_eq!(snap.sessions[0].info.last_command, None);

    // 열린 `task`가 있으면 그 세션에 붙는다.
    e.handle(
        req("copilot", "preToolUse.json", &lab.a, |r| {
            r["input"]["toolName"] = json!("task");
            r["input"]["toolArgs"] = json!("{\"description\":\"count\"}");
        }),
        T0 + 3,
    );
    e.handle(
        req("copilot", "preToolUse.subagent.json", &lab.a, |_| {}),
        T0 + 4,
    );
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1);
    assert_eq!(
        snap.sessions[0].info.last_command.as_deref(),
        Some("wc -l < src/lib.rs")
    );
}

#[test]
fn interactive_checked_once_per_session() {
    let _g = serial();
    let lab = lab();
    let calls: Arc<Mutex<HashMap<u32, usize>>> = Arc::default();
    let seen = calls.clone();
    let e = Engine::new(
        EngineConfig::new(
            PathBuf::from("/nonexistent-data"),
            "busypets".into(),
            AppConfig::default(),
        ),
        all_connectors(),
    )
    .with_merge_check(|_, _| Ok(vec![]))
    .with_proc_info(move |pid| {
        *seen.lock().unwrap().entry(pid).or_default() += 1;
        Some(ProcInfo {
            ppid: 1,
            tty: None,
            args: "/opt/homebrew/bin/copilot".into(),
        })
    });

    for (session, ppid) in [("s-one", 201u32), ("s-two", 202)] {
        let set = |r: &mut Value| {
            r["input"]["sessionId"] = json!(session);
            r["ppid"] = json!(ppid);
        };
        e.handle(req("copilot", "userPromptSubmitted.json", &lab.a, set), T0);
        e.handle(req("copilot", "sessionStart.json", &lab.a, set), T0 + 1);
        e.handle(req("copilot", "preToolUse.json", &lab.a, set), T0 + 2);
        e.handle(req("copilot", "postToolUse.json", &lab.a, set), T0 + 3);
        e.handle(req("copilot", "agentStop.json", &lab.a, set), T0 + 4);
        e.handle(
            req("copilot", "userPromptSubmitted.json", &lab.a, set),
            T0 + 5,
        );
    }
    // claude: 에이전트 pid는 CLAUDE_PID, 명령줄 조회만 한 번.
    claude_start(&e, &lab.a, CLAUDE_A, "cli", T0);
    e.handle(
        claude("UserPromptSubmit.json", &lab.a, CLAUDE_A, "cli", |_| {}),
        T0 + 1,
    );
    e.handle(claude("Stop.json", &lab.a, CLAUDE_A, "cli", |_| {}), T0 + 2);

    let calls = calls.lock().unwrap().clone();
    let expected = HashMap::from([(201, 1), (202, 1), (pid_of(CLAUDE_A) as u32, 1)]);
    assert_eq!(calls, expected);
    assert_eq!(e.snapshot().sessions.len(), 3);
}

#[test]
fn shell_wrapped_hook_resolves_agent_pid() {
    let _g = serial();
    let lab = lab();
    let agent_alive = Arc::new(AtomicBool::new(true));
    let alive = agent_alive.clone();
    let e = Engine::new(
        EngineConfig::new(PathBuf::from("/nonexistent-data"), "busypets".into(), AppConfig::default()),
        all_connectors(),
    )
    .with_merge_check(|_, _| Ok(vec![]))
    .with_proc_info(move |pid| match pid {
        // 100은 hook을 띄운 셸이다. 요청이 끝나면 사라진다.
        100 => Some(ProcInfo {
            ppid: 50,
            tty: None,
            args: "/bin/bash -c \"/x/busypets\" hook --agent copilot --event sessionStart 2>/dev/null || true # busypets-hook".into(),
        }),
        50 if alive.load(Ordering::SeqCst) => Some(ProcInfo {
            ppid: 1,
            tty: None,
            args: "/opt/homebrew/bin/copilot -p hi".into(),
        }),
        _ => None,
    });
    e.handle(
        req("copilot", "sessionStart.json", &lab.a, |r| {
            r["ppid"] = json!(100)
        }),
        T0,
    );
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1);
    assert!(!snap.sessions[0].info.visible, "copilot -p is headless");

    // 오래 조용한 세션은 에이전트 pid(50)가 살아 있는지로 정리한다. 셸 pid(100)는 이미 없다.
    let later = T0 + 1_800_000;
    e.tick(later);
    assert_eq!(e.snapshot().sessions.len(), 1, "agent pid 50 is alive");
    agent_alive.store(false, Ordering::SeqCst);
    e.tick(later + 1_000);
    assert_eq!(e.snapshot().sessions.len(), 0, "agent pid 50 is gone");
}

#[test]
fn claude_clear_across_shell_wrappers() {
    let _g = serial();
    let lab = lab();
    let e = Engine::new(
        EngineConfig::new(
            PathBuf::from("/nonexistent-data"),
            "busypets".into(),
            AppConfig::default(),
        ),
        all_connectors(),
    )
    .with_merge_check(|_, _| Ok(vec![]))
    .with_proc_info(|pid| {
        (100..=102).contains(&pid).then(|| ProcInfo {
            ppid: 7,
            tty: None,
            args: "/bin/sh -c busypets hook --agent claude".into(),
        })
    });
    let old = "d40ca3bd-8e98-4a98-a45d-aba258e0ba05";
    let new = "1cd1339b-b455-4b18-9333-e10aa167d7fb";
    let with = |ppid: u64| {
        move |r: &mut Value| {
            r["ppid"] = json!(ppid);
            r["env"]["CLAUDE_PID"] = json!("7");
        }
    };
    e.handle(
        req("claude", "SessionStart.json", &lab.a, |r| {
            r["input"]["session_id"] = json!(old);
            r["env"]["CLAUDE_CODE_ENTRYPOINT"] = json!("cli");
            with(100)(r);
        }),
        T0,
    );
    let color = e.snapshot().sessions[0].info.color;
    e.handle(
        req("claude", "SessionEnd.clear.json", &lab.a, with(101)),
        T0 + 1_000,
    );
    e.handle(
        req("claude", "SessionStart.clear.json", &lab.a, with(102)),
        T0 + 1_050,
    );
    e.handle(
        req("claude", "UserPromptSubmit.json", &lab.a, |r| {
            r["input"]["session_id"] = json!(new);
            r["env"]["CLAUDE_CODE_ENTRYPOINT"] = json!("cli");
            with(103)(r);
        }),
        T0 + 1_100,
    );
    e.tick(T0 + 10_000);
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1, "{:?}", snap.sessions);
    assert_eq!(snap.sessions[0].info.key.id, old);
    assert_eq!(snap.sessions[0].info.color, color);
    assert_eq!(snap.sessions[0].info.state, PetState::Thinking);
}

#[test]
fn unknown_agent_ignored() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    let mut r = claude("SessionStart.json", &lab.a, CLAUDE_A, "cli", |_| {});
    r.agent = "foo".into();
    assert_eq!(e.handle(r, T0).stdout, "");
    assert!(e.snapshot().sessions.is_empty());
}

#[test]
fn size_settings_fall_back_to_medium() {
    let _g = serial();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    // 없으면 보통.
    let cfg = load_config(&path);
    assert_eq!(
        (cfg.pet_size, cfg.text_size),
        (SizeStep::Medium, SizeStep::Medium)
    );
    for (text, pet, txt) in [
        (
            "pet_size = \"small\"\ntext_size = \"large\"\n",
            SizeStep::Small,
            SizeStep::Large,
        ),
        ("pet_size = \"large\"\n", SizeStep::Large, SizeStep::Medium),
        // 모르는 값, 다른 형식은 보통이다. 다른 키는 그대로 읽는다(설정 파일 오류가 아니다).
        (
            "pet_size = \"huge\"\ntext_size = 3\nname_tags = false\n",
            SizeStep::Medium,
            SizeStep::Medium,
        ),
        (
            "pet_size = [1]\ntext_size = \"LARGE\"\n",
            SizeStep::Medium,
            SizeStep::Medium,
        ),
    ] {
        std::fs::write(&path, text).unwrap();
        let cfg = try_load_config(&path).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!((cfg.pet_size, cfg.text_size), (pet, txt), "{text}");
    }
    let cfg = load_config(&path);
    assert!(cfg.name_tags);
    std::fs::write(&path, "pet_size = \"huge\"\nname_tags = false\n").unwrap();
    assert!(!load_config(&path).name_tags);
    // 배율은 1·2·3이고 이름은 small·medium·large다.
    assert_eq!(SizeStep::ALL.map(SizeStep::scale), [1, 2, 3]);
    assert_eq!(
        SizeStep::ALL.map(SizeStep::as_str),
        ["small", "medium", "large"]
    );
    assert_eq!(SizeStep::default(), SizeStep::Medium);
}

#[test]
fn config_round_trip() {
    let _g = serial();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    assert_eq!(load_config(&path), AppConfig::default(), "missing file");

    std::fs::write(
        &path,
        "# user note\nfuture_key = \"keep me\"\npet = \"my-pet\"\n",
    )
    .unwrap();
    assert_eq!(load_config(&path).pet, "my-pet", "unknown keys are ignored");
    let cfg = AppConfig {
        name_tags: false,
        tag_branch: false,
        conflict_warnings: false,
        sounds: true,
        dnd_until_ms: Some(1_797_311_498_499),
        pet: "slime".into(),
        build_patterns: Some(vec!["just build".into()]),
        ignore: Some(vec!["*.snap".into(), "web/**/gen/*".into()]),
        update_check: false,
        onboarded: true,
        pet_size: SizeStep::Large,
        text_size: SizeStep::Small,
    };
    save_config(&path, &cfg).unwrap();
    assert_eq!(load_config(&path), cfg);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("pet_size = \"large\""), "{text}");
    assert!(text.contains("tag_branch = false"), "{text}");
    assert!(text.contains("text_size = \"small\""), "{text}");
    assert!(text.contains("future_key = \"keep me\""), "{text}");
    assert!(text.contains("# user note"), "{text}");

    let back = AppConfig::default();
    save_config(&path, &back).unwrap();
    assert_eq!(load_config(&path), back);
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("future_key")
    );

    std::fs::write(&path, "name_tags = [not toml").unwrap();
    assert_eq!(load_config(&path), AppConfig::default(), "broken TOML");
    std::fs::write(&path, "name_tags = \"yes\"").unwrap();
    assert_eq!(load_config(&path), AppConfig::default(), "wrong type");

    // try_load_config는 같은 파일을 오류로 알려 준다(load_config는 위처럼 기본값).
    assert!(matches!(
        try_load_config(&path),
        Err(ConfigError::Invalid(_))
    ));
    std::fs::write(&path, "name_tags = [not toml").unwrap();
    assert!(matches!(
        try_load_config(&path),
        Err(ConfigError::Invalid(_))
    ));
    std::fs::write(&path, b"pet = \"\xff\"\n").unwrap();
    assert!(matches!(try_load_config(&path), Err(ConfigError::NotUtf8)));
    std::fs::write(&path, "").unwrap();
    assert_eq!(
        try_load_config(&path).unwrap(),
        AppConfig::default(),
        "empty"
    );
    std::fs::write(&path, "name_tags = true\n").unwrap();
    assert_eq!(
        try_load_config(&path).unwrap(),
        AppConfig::default(),
        "same as default"
    );
    std::fs::remove_file(&path).unwrap();
    assert_eq!(
        try_load_config(&path).unwrap(),
        AppConfig::default(),
        "missing"
    );
}

/// 레포 정보와 프로세스 조회가 모두 200ms씩 걸리는 엔진을 `start_with`로 띄운다.
fn slow_lookup_engine(data_dir: &Path) -> pet_engine::EngineHandle {
    let e = Engine::new(
        EngineConfig::new(
            data_dir.to_path_buf(),
            "busypets".into(),
            AppConfig::default(),
        ),
        all_connectors(),
    )
    .with_merge_check(|_, _| Ok(vec![]))
    .with_proc_info(|_| {
        std::thread::sleep(Duration::from_millis(200));
        None
    })
    .with_repo_info(|cwd| {
        std::thread::sleep(Duration::from_millis(200));
        pet_git::repo_info(cwd)
    });
    pet_engine::start_with(e).unwrap()
}

#[test]
fn first_reply_is_immediate_with_slow_lookups() {
    let _g = serial();
    let lab = lab();
    let data = tempfile::tempdir().unwrap();
    let h = slow_lookup_engine(data.path());
    let e = h.engine();

    let started = Instant::now();
    let reply = e.handle(
        claude("SessionStart.json", &lab.a, CLAUDE_A, "cli", |_| {}),
        T0,
    );
    let took = started.elapsed();
    assert_eq!(reply.stdout, "");
    assert!(
        took < Duration::from_millis(20),
        "first SessionStart reply took {took:?}"
    );

    e.flush();
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1);
    assert_eq!(snap.sessions[0].repo.as_deref(), Some("api"));
    h.shutdown();
}

#[test]
fn session_events_apply_in_order() {
    let _g = serial();
    let lab = lab();
    let data = tempfile::tempdir().unwrap();
    let h = slow_lookup_engine(data.path());
    let e = h.engine();

    // 앞의 두 이벤트는 작업 큐에서 200ms 이상 걸린다. 수정 직전(PreToolUse)은 곧바로 답하지만
    // 상태 반영은 큐 뒤에 줄 선다. 순서가 뒤집히면 PromptSubmit이 열린 Edit를 닫아 Thinking이 된다.
    let started = Instant::now();
    claude_start(&e, &lab.a, CLAUDE_A, "cli", T0);
    e.handle(
        claude("UserPromptSubmit.json", &lab.a, CLAUDE_A, "cli", |_| {}),
        T0 + 1,
    );
    let pre = e.handle(
        claude_edit("PreToolUse.json", &lab.a, CLAUDE_A, "cli", ADD_BODY, ADD_A),
        T0 + 2,
    );
    let took = started.elapsed();
    assert_eq!(pre.stdout, "");
    assert!(
        took < Duration::from_millis(60),
        "three replies took {took:?}"
    );

    e.flush();
    let snap = e.snapshot();
    assert_eq!(snap.sessions.len(), 1);
    assert_eq!(snap.sessions[0].info.state, PetState::Typing);
    assert_eq!(snap.sessions[0].info.last_event_ms, T0 + 2);
    h.shutdown();
}

#[test]
fn same_function_warns_in_large_file() {
    let _g = serial();
    // 1,500줄이 넘는 파일의 끝에 `add`와 `mul`이 있다.
    let mut src = String::new();
    for i in 0..1_500 {
        src.push_str(&format!("pub fn f{i}() -> u32 {{ {i} }}\n"));
    }
    src.push_str(SRC);
    assert!(src.lines().count() > 1_500);
    let lab = lab_with(&src);
    let e = engine(AppConfig::default());
    a_edited_add_b_prompted(&e, &lab);

    let out = codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
    let text = context(&out);
    assert!(
        text.starts_with("⚠ busypets: Another agent is editing the same function."),
        "{text}"
    );
    assert!(text.contains("`add()` in src/lib.rs"), "{text}");
}

#[test]
fn detached_heads_compare_commits() {
    let _g = serial();
    let calls = Arc::new(AtomicUsize::new(0));
    let run = |advance_b: bool| -> usize {
        let lab = lab();
        // b를 브랜치 없이(detached) main과 같은 커밋에 둔다.
        git(&lab.b, &["checkout", "-q", "--detach", "main"]);
        if advance_b {
            std::fs::write(lab.b.join("note.txt"), "b\n").unwrap();
            git(&lab.b, &["add", "note.txt"]);
            git(&lab.b, &["commit", "-q", "-m", "b"]);
        }
        let counter = calls.clone();
        let before = calls.load(Ordering::SeqCst);
        let e = Engine::new(
            EngineConfig::new(
                PathBuf::from("/nonexistent-data"),
                "busypets".into(),
                AppConfig::default(),
            ),
            all_connectors(),
        )
        .with_proc_info(|_| None)
        .with_merge_check(move |_, _| {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(vec![])
        });
        a_edited_add_b_prompted(&e, &lab);
        codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
        codex_post(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 40);
        e.recompute(T0 + 50);
        assert_eq!(levels(&e.snapshot()), vec![2]);
        calls.load(Ordering::SeqCst) - before
    };
    assert_eq!(run(false), 0, "same HEAD commit: no merge check");
    assert_eq!(run(true), 1, "different HEAD commits: merge check");
}

/// 머지 확인이 늘 `src/lib.rs` 충돌을 내는 엔진에서 A와 B가 같은 함수 `add`를 고친 상태(3단계).
fn both_edited_add_level_3(lab: &Lab) -> Engine {
    let e = Engine::new(
        EngineConfig::new(
            PathBuf::from("/nonexistent-data"),
            "busypets".into(),
            AppConfig::default(),
        ),
        all_connectors(),
    )
    .with_proc_info(|_| None)
    .with_merge_check(|_, _| Ok(vec!["src/lib.rs".to_string()]));
    a_edited_add_b_prompted(&e, lab);
    codex_pre(&e, lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
    codex_post(&e, lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 40);
    assert_eq!(levels(&e.snapshot()), vec![2]);
    e.recompute(T0 + 50);
    assert_eq!(levels(&e.snapshot()), vec![3]);
    e
}

#[test]
fn reverted_edit_clears_conflict() {
    let _g = serial();
    let lab = lab();
    let e = both_edited_add_level_3(&lab);

    // 에이전트 밖에서 B의 수정을 되돌린다. 재계산 전에는 그대로다(수정 직전 경로는 git을 부르지 않는다).
    git(&lab.b, &["checkout", "--", "src/lib.rs"]);
    e.tick(T0 + 60);
    assert_eq!(levels(&e.snapshot()), vec![3]);

    // 파일을 읽지 못하면(판단 못 함) 되돌렸다고 보지 않는다.
    let file = lab.b.join("src/lib.rs");
    let mode = |m: u32| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(m)).unwrap();
    };
    mode(0o000);
    e.recompute(T0 + 5_050);
    mode(0o644);
    assert_eq!(levels(&e.snapshot()), vec![3], "unknown is not reverted");

    e.recompute(T0 + 10_050);
    let snap = e.snapshot();
    assert!(snap.conflicts.is_empty(), "{:?}", snap.conflicts);
    assert_eq!(snap.sessions.len(), 2);
    for s in &snap.sessions {
        assert!(
            !matches!(s.info.state, PetState::Conflict { .. }),
            "{:?}",
            s.info.state
        );
    }

    // A의 Touch는 남았다. B가 다시 고치면 2단계로 돌아오고, 확정됐던 3단계는 남지 않았다.
    codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 10_060);
    codex_post(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 10_070);
    assert_eq!(levels(&e.snapshot()), vec![2]);
}

#[test]
fn modified_file_keeps_touch() {
    let _g = serial();
    let lab = lab();
    let e = both_edited_add_level_3(&lab);

    // B가 `mul`도 고친 뒤 `mul`만 손으로 되돌린다. 파일은 아직 HEAD와 다르다.
    codex_pre(&e, &lab, &lab.b, CODEX_B, MUL_BODY, MUL_B, T0 + 60);
    codex_post(&e, &lab, &lab.b, CODEX_B, MUL_BODY, MUL_B, T0 + 70);
    replace_in_file(&lab.b.join("src/lib.rs"), MUL_B, MUL_BODY);
    e.recompute(T0 + 10_070);
    assert_eq!(levels(&e.snapshot()), vec![3]);

    // B가 수정을 커밋하면 파일은 HEAD와 같지만 HEAD가 바뀌었으므로 되돌린 것이 아니다.
    git(&lab.b, &["commit", "-q", "-am", "b"]);
    e.recompute(T0 + 20_070);
    assert_eq!(levels(&e.snapshot()), vec![3]);
}

#[test]
fn merge_available_reflects_git() {
    let _g = serial();
    let e = Engine::new(
        EngineConfig::new(
            PathBuf::from("/nonexistent-data"),
            "busypets".into(),
            AppConfig::default(),
        ),
        all_connectors(),
    );
    assert_eq!(e.merge_available(), pet_git::merge_supported());
    // 머지 확인을 바꿔 끼우면(테스트) 쓸 수 있다고 본다.
    assert!(engine(AppConfig::default()).merge_available());
}

#[test]
fn save_config_keeps_broken_file() {
    let _g = serial();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    for (i, text) in [
        "# my notes\npet = \"my-pet\"\nname_tags = [not toml\n",
        "pet = \"other-pet\"\nname_tags = \"yes\"\n",
    ]
    .into_iter()
    .enumerate()
    {
        std::fs::write(&path, text).unwrap();
        assert_eq!(load_config(&path), AppConfig::default());
        let cfg = AppConfig {
            onboarded: true,
            ..AppConfig::default()
        };
        save_config(&path, &cfg).unwrap();
        assert_eq!(load_config(&path), cfg);
        // 깨진 원본은 그대로 남는다. 이미 백업이 있으면 덮어쓰지 않고 다음 이름을 쓴다.
        let backup = match i {
            0 => dir.path().join("config.toml.broken"),
            _ => dir.path().join("config.toml.broken.1"),
        };
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), text);
    }
}

#[test]
fn shutdown_stops_server() {
    let _g = serial();
    let lab = lab();
    let data = tempfile::tempdir().unwrap();
    let h = pet_engine::start_with(engine_cfg(EngineConfig::new(
        data.path().to_path_buf(),
        "busypets".into(),
        AppConfig::default(),
    )))
    .unwrap();
    let socket = h.socket_path().to_path_buf();
    let req = claude("SessionStart.json", &lab.a, CLAUDE_A, "cli", |_| {});
    let reply = pet_ipc::send(&socket, &req, Duration::from_secs(2));
    assert_eq!(reply.map(|r| r.stdout), Some(String::new()));
    let e = h.engine();
    e.flush();
    assert_eq!(e.snapshot().sessions.len(), 1);

    let started = Instant::now();
    h.shutdown();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(!socket.exists(), "socket removed");
    assert!(pet_ipc::send(&socket, &req, Duration::from_millis(200)).is_none());
}

const GREET_SRC: &str = "pub fn greet(name: &str) -> String {
    format!(\"hi {name}\")
}

pub fn bye() -> &'static str {
    \"bye\"
}
";
const GREET_FN: &str = "pub fn greet(name: &str) -> String {
    format!(\"hi {name}\")
}";
const GREET_BODY: &str = "    format!(\"hi {name}\")\n";
const GREET_A: &str = "    format!(\"hello {name}\")\n";
const AGY_B: &str = "cccccccc-0000-0000-0000-000000000003";
const AGY_RESULT: &str = "Made 1 replacement in src/lib.rs starting at line 1 (+1/-1 lines).";

/// antigravity 요청. 대화 id(`conversationId`, `rootConversationId`)를 `conv`로 바꾼다.
fn agy(name: &str, cwd: &Path, conv: &str, f: impl FnOnce(&mut Value)) -> HookRequest {
    req("antigravity", name, cwd, |r| {
        r["input"]["conversationId"] = json!(conv);
        r["input"]["rootConversationId"] = json!(conv);
        f(r)
    })
}

/// antigravity `edit_file` 요청(`Target`→`Replacement`, 대상은 `cwd/src/lib.rs`).
fn agy_edit(name: &str, cwd: &Path, conv: &str, target: &str, replacement: &str) -> HookRequest {
    let file = cwd.join("src/lib.rs");
    agy(name, cwd, conv, |r| {
        r["input"]["toolCall"]["args"] = json!({
            "Path": file.to_str().unwrap(),
            "Target": target,
            "Replacement": replacement,
        });
        if r["input"]["hookEventName"] == "PostToolUse" {
            r["input"]["result"] = json!(AGY_RESULT);
        }
    })
}

/// antigravity 세션이 `src/lib.rs`의 `target`을 `replacement`로 고친다(Pre, 파일 쓰기, Post).
/// (Pre stdout, Post stdout)을 돌려준다.
fn agy_edits(
    e: &Engine,
    cwd: &Path,
    conv: &str,
    target: &str,
    replacement: &str,
    at: u64,
) -> (String, String) {
    let pre = e.handle(
        agy_edit("PreToolUse.json", cwd, conv, target, replacement),
        at,
    );
    replace_in_file(&cwd.join("src/lib.rs"), target, replacement);
    let post = e.handle(
        agy_edit("PostToolUse.json", cwd, conv, target, replacement),
        at + 1,
    );
    (pre.stdout, post.stdout)
}

fn overwrite_result(stdout: &str) -> String {
    let v: Value = serde_json::from_str(stdout).unwrap_or_else(|e| panic!("{stdout:?}: {e}"));
    v["overwriteResult"].as_str().unwrap().to_owned()
}

/// claude A가 worktree a에서 `greet`를 고치고, antigravity B가 worktree b에서 세션을 연 상태.
fn a_edited_greet_b_started(e: &Engine, lab: &Lab) {
    claude_start(e, &lab.a, CLAUDE_A, "cli", T0);
    let a_pre = claude_edits(e, &lab.a, CLAUDE_A, "cli", GREET_BODY, GREET_A, T0 + 10);
    assert_eq!(a_pre, "", "A edits first and gets no warning");
    let start = e.handle(agy("SessionStart.json", &lab.b, AGY_B, |_| {}), T0 + 20);
    assert_eq!(start.stdout, "");
}

#[test]
fn antigravity_gets_warning_after_edit() {
    let _g = serial();
    let lab = lab_with(GREET_SRC);
    let e = engine(AppConfig::default());
    a_edited_greet_b_started(&e, &lab);

    let replacement = "pub fn greet(name: &str) -> String {\n    format!(\"hey {name}\")\n}";
    let (pre, post) = agy_edits(&e, &lab.b, AGY_B, GREET_FN, replacement, T0 + 30);
    // 수정 직전 응답은 에이전트에게 보이지 않으므로 비운다.
    assert_eq!(pre, "");
    let text = overwrite_result(&post);
    let (result, warning) = text.split_once("\n\n").unwrap();
    assert_eq!(result, AGY_RESULT, "original result kept first");
    assert!(
        warning.starts_with("⚠ busypets: Another agent is editing the same function."),
        "{warning}"
    );
    assert!(warning.contains("claude · "), "{warning}");
    assert!(warning.contains("`greet()` in src/lib.rs"), "{warning}");

    // 경고는 수정한 세션(B)에게만: A의 다음 수정 직전 응답은 비어 있다.
    let a_again = claude_edits(&e, &lab.a, CLAUDE_A, "cli", "\"bye\"", "\"bye!\"", T0 + 40);
    assert_eq!(a_again, "");

    // 이벤트는 그대로 반영된다: B의 Touch로 2단계 충돌.
    e.recompute(T0 + 50);
    let snap = e.snapshot();
    assert_eq!(levels(&snap), vec![2]);
    let c = &snap.conflicts[0];
    assert_eq!(c.function.as_deref(), Some("greet"));
    assert_eq!(c.warned_at_ms, Some(T0 + 31));
}

#[test]
fn post_edit_warning_respects_dedupe() {
    let _g = serial();
    let lab = lab_with(GREET_SRC);
    let e = engine(AppConfig::default());
    a_edited_greet_b_started(&e, &lab);

    let v1 = "pub fn greet(name: &str) -> String {\n    format!(\"hey {name}\")\n}";
    let v2 = "pub fn greet(name: &str) -> String {\n    format!(\"yo {name}\")\n}";
    let v3 = "pub fn greet(name: &str) -> String {\n    format!(\"sup {name}\")\n}";
    let (_, first) = agy_edits(&e, &lab.b, AGY_B, GREET_FN, v1, T0 + 30);
    assert!(overwrite_result(&first).contains("`greet()`"), "{first}");

    // 10분 안의 같은 쌍·파일·함수는 다시 경고하지 않는다.
    let (pre, second) = agy_edits(&e, &lab.b, AGY_B, v1, v2, T0 + 60_000);
    assert_eq!((pre.as_str(), second.as_str()), ("", ""));
    // 함수를 못 찾아 경고가 빠진 것이 아니라 같은 충돌의 중복 억제인지 본다.
    e.recompute(T0 + 60_050);
    let snap = e.snapshot();
    let c = &snap.conflicts[0];
    assert_eq!(c.function.as_deref(), Some("greet"));
    assert_eq!(c.warned_at_ms, Some(T0 + 31));

    // 10분이 지나면 다시 경고한다.
    let (_, third) = agy_edits(&e, &lab.b, AGY_B, v2, v3, T0 + 31 + 600_000);
    assert!(overwrite_result(&third).contains("`greet()`"), "{third}");
}

#[test]
fn merged_branches_clear_conflict() {
    let _g = serial();
    // 서로 떨어진 줄을 고쳐 git이 스스로 머지할 수 있게 한다(같은 함수라 2단계).
    let lab = lab_with(LONG);
    let e = engine(AppConfig::default());
    claude_start(&e, &lab.a, CLAUDE_A, "cli", T0);
    claude_edits(&e, &lab.a, CLAUDE_A, "cli", LONG_TOP, LONG_TOP_A, T0 + 10);
    codex_prompt(&e, &lab, &lab.b, CODEX_B, T0 + 20);
    codex_pre(&e, &lab, &lab.b, CODEX_B, LONG_END, LONG_END_B, T0 + 30);
    codex_post(&e, &lab, &lab.b, CODEX_B, LONG_END, LONG_END_B, T0 + 40);
    git(&lab.a, &["commit", "-q", "-am", "a"]);
    git(&lab.b, &["commit", "-q", "-am", "b"]);
    e.recompute(T0 + 50);
    assert_eq!(levels(&e.snapshot()), vec![2], "committed but not merged");

    // B가 A의 브랜치를 머지했다. A의 작업은 B에 들어 있고, A에는 아직 B의 작업이 없다.
    git(&lab.b, &["merge", "-q", "--no-edit", "main"]);
    e.recompute(T0 + 60);
    let snap = e.snapshot();
    assert!(snap.conflicts.is_empty(), "{:?}", snap.conflicts);
    assert_eq!(snap.sessions.len(), 2);

    // B가 그 위에서 더 고쳐도 A의 끝난 작업과는 겹치지 않는다.
    let at = T0 + 700_000;
    let out = codex_pre(&e, &lab, &lab.b, CODEX_B, LONG_END_B, LONG_END, at);
    assert_eq!(out, "", "merged work is not warned about");
    codex_post(&e, &lab, &lab.b, CODEX_B, LONG_END_B, LONG_END, at + 1);
    e.recompute(at + 2);
    assert!(e.snapshot().conflicts.is_empty());

    // A가 다시 고치면 B의 작업(A에 없다)과 다시 겹친다.
    let out = claude_edits(
        &e,
        &lab.a,
        CLAUDE_A,
        "cli",
        LONG_TOP_A,
        LONG_TOP,
        at + 700_000,
    );
    assert!(context(&out).contains("`long()`"), "{out}");
    e.recompute(at + 700_010);
    assert_eq!(levels(&e.snapshot()), vec![2]);
}

const LONG_TOP: &str = "    let a = 1;\n";
const LONG_TOP_A: &str = "    let a = 10;\n";
const LONG_END: &str = "    let f = 6;\n";
const LONG_END_B: &str = "    let f = 60;\n";
const LONG: &str = "pub fn long() {
    let a = 1;
    let b = 2;
    let c = 3;
    let d = 4;
    let e = 5;
    let f = 6;
}
";

#[test]
fn squash_merged_work_clears_conflict() {
    let _g = serial();
    let lab = lab();
    let e = both_edited_add_level_3(&lab);
    // B는 자기 수정을 버리고 A와 같은 내용을 다른 커밋으로 받았다(스쿼시 머지, 체리픽).
    git(&lab.a, &["commit", "-q", "-am", "a"]);
    std::fs::copy(lab.a.join("src/lib.rs"), lab.b.join("src/lib.rs")).unwrap();
    git(&lab.b, &["commit", "-q", "-am", "squash"]);
    e.recompute(T0 + 60);
    let snap = e.snapshot();
    assert!(snap.conflicts.is_empty(), "{:?}", snap.conflicts);
}

#[test]
fn commit_in_shared_folder_clears_conflict() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    claude_start(&e, &lab.a, CLAUDE_A, "cli", T0);
    claude_edits(&e, &lab.a, CLAUDE_A, "cli", ADD_BODY, ADD_A, T0 + 10);
    codex_prompt(&e, &lab, &lab.a, CODEX_B, T0 + 20);
    codex_pre(&e, &lab, &lab.a, CODEX_B, MUL_BODY, MUL_B, T0 + 30);
    codex_post(&e, &lab, &lab.a, CODEX_B, MUL_BODY, MUL_B, T0 + 40);
    e.recompute(T0 + 50);
    assert_eq!(levels(&e.snapshot()), vec![2], "both edits uncommitted");

    git(&lab.a, &["commit", "-q", "-am", "both"]);
    e.recompute(T0 + 60);
    assert!(e.snapshot().conflicts.is_empty());
}

#[test]
fn uncommitted_work_after_merge_keeps_conflict() {
    let _g = serial();
    let lab = lab();
    let e = both_edited_add_level_3(&lab);
    // 두 HEAD는 같지만 두 수정 모두 커밋하지 않았다.
    git(&lab.b, &["commit", "-q", "--allow-empty", "-m", "empty"]);
    git(&lab.a, &["merge", "-q", "--ff-only", "feat-b"]);
    e.recompute(T0 + 60);
    assert_eq!(levels(&e.snapshot()), vec![3]);
}

#[test]
fn warned_time_is_forgotten_when_session_ends() {
    let _g = serial();
    let lab = lab();
    let e = engine(AppConfig::default());
    a_edited_add_b_prompted(&e, &lab);
    codex_pre(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 30);
    codex_post(&e, &lab, &lab.b, CODEX_B, ADD_BODY, ADD_B, T0 + 40);
    assert_eq!(e.snapshot().conflicts[0].warned_at_ms, Some(T0 + 30));

    e.handle(
        claude("SessionEnd.json", &lab.a, CLAUDE_A, "cli", |_| {}),
        T0 + 50,
    );
    claude_start(&e, &lab.a, CLAUDE_A, "cli", T0 + 60);
    // 수정이 끝난 이벤트만 보내 새 경고 없이 충돌을 만든다.
    e.handle(
        claude_edit("PostToolUse.json", &lab.a, CLAUDE_A, "cli", ADD_BODY, ADD_A),
        T0 + 70,
    );
    let snap = e.snapshot();
    assert_eq!(levels(&snap), vec![2]);
    assert_eq!(snap.conflicts[0].warned_at_ms, None);
}

#[test]
fn shutdown_does_not_wait_for_a_stuck_git() {
    let _g = serial();
    let lab = lab();
    let data = tempfile::tempdir().unwrap();
    let (entered_tx, entered) = std::sync::mpsc::channel();
    let e = Engine::new(
        EngineConfig::new(
            data.path().to_path_buf(),
            "busypets".into(),
            AppConfig::default(),
        ),
        all_connectors(),
    )
    .with_proc_info(|_| None)
    .with_repo_info(move |_| {
        let _ = entered_tx.send(());
        std::thread::sleep(Duration::from_secs(20));
        None
    });
    let handle = pet_engine::start_with(e).unwrap();
    let socket = handle.socket_path().to_path_buf();
    claude_start(&handle.engine(), &lab.a, CLAUDE_A, "cli", T0);
    entered.recv_timeout(Duration::from_secs(5)).unwrap();
    let started = Instant::now();
    handle.shutdown();
    let took = started.elapsed();
    assert!(took < Duration::from_secs(5), "shutdown took {took:?}");
    assert!(!socket.exists());
}
