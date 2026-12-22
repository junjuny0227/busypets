use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use pet_git::{
    RepoCache, file_matches_head, head_commit, head_contains, is_ignored, locate_lines,
    relative_path, repo_info, run_with_deadline,
};

// 테스트용 git. 사용자 전역 설정과 서명 설정을 쓰지 않고 로컬 identity를 준다.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git 실행");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// 커밋 하나가 있는 임시 레포. macOS 임시 경로(`/var` → `/private/var`)는 canonicalize한다.
fn temp_repo(name: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let root = base.join(name);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/a.rs"), "fn a() {}\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "init"]);
    (tmp, root)
}

#[test]
fn worktrees_share_repo_id() {
    let (_tmp, root) = temp_repo("api-server");
    git(&root, &["worktree", "add", "-q", "../wt-b", "-b", "feat-b"]);
    let wt = root.parent().unwrap().join("wt-b");

    let a = repo_info(&root).expect("main worktree");
    let b = repo_info(&wt.join("src")).expect("linked worktree");

    assert_eq!(a.repo_id, b.repo_id);
    assert_eq!(a.repo_name, "api-server");
    assert_eq!(b.repo_name, "api-server");
    assert_eq!(a.branch.as_deref(), Some("main"));
    assert_eq!(b.branch.as_deref(), Some("feat-b"));
    assert_eq!(a.root, root);
    assert_eq!(b.root, wt);
    assert_eq!(a.common_dir, b.common_dir);
    assert_eq!(
        a.repo_id,
        root.join(".git").canonicalize().unwrap().to_string_lossy()
    );

    // 캐시는 5,000ms 동안 같은 값을 돌려주고, 그 뒤 다시 읽는다(브랜치 변경 반영)
    let mut cache = RepoCache::default();
    assert_eq!(cache.get(&root, 0).unwrap().branch.as_deref(), Some("main"));
    git(&root, &["switch", "-q", "-c", "other"]);
    assert_eq!(
        cache.get(&root, 4_999).unwrap().branch.as_deref(),
        Some("main")
    );
    assert_eq!(
        cache.get(&root, 5_000).unwrap().branch.as_deref(),
        Some("other")
    );
}

#[test]
fn non_git_dir_is_none() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    assert!(repo_info(&dir).is_none());
    assert!(repo_info(&dir.join("missing")).is_none());
    assert!(RepoCache::default().get(&dir, 0).is_none());
}

#[test]
fn paths_normalize_to_repo_relative() {
    let (_tmp, root) = temp_repo("repo");
    let base = root.parent().unwrap().to_path_buf();
    let link = base.join("link");
    std::os::unix::fs::symlink(&root, &link).unwrap();
    std::fs::write(base.join("outside.rs"), "").unwrap();

    let want = Some("src/a.rs".to_string());
    assert_eq!(relative_path(&root, &root.join("src/a.rs")), want);
    assert_eq!(relative_path(&root, &root.join("./src/../src/a.rs")), want);
    assert_eq!(relative_path(&root, &link.join("src/a.rs")), want);
    // root가 symlink 경로로 와도 같다
    assert_eq!(relative_path(&link, &root.join("src/a.rs")), want);
    // 상대 경로는 root 기준이다
    assert_eq!(relative_path(&root, Path::new("src/a.rs")), want);
    // 아직 없는 파일(새로 쓸 파일)도 정규화한다
    assert_eq!(
        relative_path(&link, &link.join("src/./new/../b.rs")),
        Some("src/b.rs".to_string())
    );

    assert_eq!(relative_path(&root, &base.join("outside.rs")), None);
    assert_eq!(relative_path(&root, &root.join("../outside.rs")), None);
}

#[test]
fn ignored_file_detected() {
    let (_tmp, root) = temp_repo("repo");
    std::fs::write(root.join(".gitignore"), "target/\n").unwrap();
    std::fs::create_dir_all(root.join("target")).unwrap();
    std::fs::write(root.join("target/x"), "").unwrap();

    assert!(is_ignored(&root, "target/x"));
    assert!(!is_ignored(&root, "src/a.rs"));
}

#[test]
fn locate_lines_multiline() {
    let content = "one\ntwo\nthree\nfour\nfive\n";
    assert_eq!(locate_lines(content, "two\nthree"), Some((2, 3)));
    assert_eq!(locate_lines(content, "two\nthree\n"), Some((2, 3)));
    assert_eq!(locate_lines(content, "four"), Some((4, 4)));
    assert_eq!(locate_lines(content, "six"), None);
    assert_eq!(locate_lines(content, ""), None);
}

#[test]
fn file_matches_head_after_revert() {
    let (_tmp, root) = temp_repo("repo");
    let a = root.join("src/a.rs");
    assert!(file_matches_head(&root, "src/a.rs").unwrap(), "clean file");

    // 고친 파일은 HEAD와 다르고, 작업 파일을 되돌리면 다시 같다
    std::fs::write(&a, "fn a() { 1 }\n").unwrap();
    assert!(!file_matches_head(&root, "src/a.rs").unwrap(), "modified");
    git(&root, &["checkout", "--", "src/a.rs"]);
    assert!(file_matches_head(&root, "src/a.rs").unwrap(), "reverted");

    // stage만 한 변경도 HEAD와 다르다
    std::fs::write(&a, "fn a() { 2 }\n").unwrap();
    git(&root, &["add", "src/a.rs"]);
    assert!(!file_matches_head(&root, "src/a.rs").unwrap(), "staged");
    git(&root, &["checkout", "HEAD", "--", "src/a.rs"]);
    assert!(file_matches_head(&root, "src/a.rs").unwrap());

    // 추적하는 파일을 지우면 HEAD와 다르다(수정·삭제 충돌이 될 수 있다)
    std::fs::remove_file(&a).unwrap();
    assert!(
        !file_matches_head(&root, "src/a.rs").unwrap(),
        "deleted tracked"
    );
    git(&root, &["checkout", "--", "src/a.rs"]);

    // 새 파일(추적 안 함)은 HEAD와 다르고, 지우면 HEAD와 같은 상태다
    std::fs::write(root.join("src/new.rs"), "fn n() {}\n").unwrap();
    assert!(!file_matches_head(&root, "src/new.rs").unwrap(), "new file");
    std::fs::remove_file(root.join("src/new.rs")).unwrap();
    assert!(
        file_matches_head(&root, "src/new.rs").unwrap(),
        "new file removed"
    );

    // 판단할 수 없으면 Err(호출한 쪽은 되돌렸다고 보지 않는다)
    let tmp = tempfile::tempdir().unwrap();
    assert!(
        file_matches_head(tmp.path(), "src/a.rs").is_err(),
        "not a repo"
    );
    assert!(file_matches_head(&root.join("missing"), "src/a.rs").is_err());
}

#[test]
fn head_contains_merged_or_equal_work() {
    let (_tmp, root) = temp_repo("repo");
    git(&root, &["worktree", "add", "-q", "../wt-b", "-b", "feat-b"]);
    let wt = root.parent().unwrap().join("wt-b");
    let start = head_commit(&root).unwrap();
    std::fs::write(root.join("src/a.rs"), "fn a() { 1 }\n").unwrap();
    git(&root, &["commit", "-q", "-am", "a"]);
    let a = head_commit(&root).unwrap();
    assert_ne!(a, start);

    let contains = |into: &str| head_contains(&root, &a, into, "src/a.rs");
    assert!(!contains(&start).unwrap(), "not merged yet");

    // 다른 커밋이지만 파일 내용이 같다(스쿼시, 체리픽).
    std::fs::write(wt.join("src/a.rs"), "fn a() { 1 }\n").unwrap();
    git(&wt, &["commit", "-q", "-am", "same content"]);
    assert!(contains(&head_commit(&wt).unwrap()).unwrap());

    // 머지한 뒤 그 위에서 더 고쳤다: 조상이므로 들어 있다.
    git(&wt, &["merge", "-q", "--no-edit", "main"]);
    std::fs::write(wt.join("src/a.rs"), "fn a() { 2 }\n").unwrap();
    git(&wt, &["commit", "-q", "-am", "more"]);
    assert!(contains(&head_commit(&wt).unwrap()).unwrap());

    assert!(contains("no-such-commit").is_err(), "unknown is an error");
    assert_eq!(head_commit(root.parent().unwrap()), None, "not a repo");
}

/// 답하지 않는 git은 마감에 끊고, git이 띄운 자식도 함께 끝낸다.
#[test]
fn stuck_git_is_killed_at_the_deadline() {
    let tmp = tempfile::tempdir().unwrap();
    let pid_file = tmp.path().join("pid");
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c").arg(format!(
        "sleep 30 & echo $! > '{}'; wait",
        pid_file.display()
    ));
    let started = Instant::now();
    let err = run_with_deadline(cmd, Duration::from_millis(500)).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::TimedOut);
    assert!(started.elapsed() < Duration::from_secs(5));

    let pid = std::fs::read_to_string(&pid_file).unwrap();
    let alive = || {
        Command::new("/bin/kill")
            .args(["-0", pid.trim()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    let until = Instant::now() + Duration::from_secs(3);
    while alive() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!alive(), "child {} still runs", pid.trim());
}

#[test]
fn large_output_does_not_block() {
    let mut cmd = Command::new("/bin/sh");
    cmd.args([
        "-c",
        "head -c 1000000 /dev/zero; head -c 1000000 /dev/zero >&2; exit 3",
    ]);
    let out = run_with_deadline(cmd, Duration::from_secs(10)).unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!((out.stdout.len(), out.stderr.len()), (1_000_000, 1_000_000));
}
