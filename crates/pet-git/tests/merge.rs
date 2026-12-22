use std::path::{Path, PathBuf};
use std::process::Command;

use pet_git::{GitError, merge_conflict_files, merge_supported};
use tempfile::TempDir;

/// 테스트 저장소용 git. 사용자 전역 설정을 읽지 않는다.
fn git(dir: &Path, args: &[&str]) -> String {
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
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn tempdir() -> (TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    (tmp, root)
}

fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

/// `repo`(main)와 worktree `a`(feat-a), `b`(feat-b). `src/lib.rs`는 30줄.
fn setup() -> (TempDir, PathBuf, PathBuf) {
    let (tmp, root) = tempdir();
    let repo = root.join("repo");
    std::fs::create_dir_all(repo.join("src")).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("src/lib.rs"), numbered(30)).unwrap();
    std::fs::write(repo.join("other.txt"), "other\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let (a, b) = (root.join("a"), root.join("b"));
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "feat-a", a.to_str().unwrap()],
    );
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "feat-b", b.to_str().unwrap()],
    );
    (tmp, a, b)
}

fn edit_line(wt: &Path, line: usize, text: &str) {
    let path = wt.join("src/lib.rs");
    let src = std::fs::read_to_string(&path).unwrap();
    let out: String = src
        .lines()
        .enumerate()
        .map(|(i, l)| {
            if i + 1 == line {
                format!("{text}\n")
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    std::fs::write(path, out).unwrap();
}

fn index_path(wt: &Path) -> PathBuf {
    let p = git(
        wt,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    );
    PathBuf::from(p.trim())
}

/// worktree의 실제 index 내용과 `git status --porcelain` 출력.
fn state(wt: &Path) -> (Vec<u8>, String) {
    (
        std::fs::read(index_path(wt)).unwrap(),
        git(wt, &["--no-optional-locks", "status", "--porcelain"]),
    )
}

/// 임시 index가 생길 수 있는 곳(각 worktree의 index 폴더)에 남은 `busypets-index-*` 파일.
fn leftover_temp_indexes(wts: &[&Path]) -> Vec<PathBuf> {
    let mut left = Vec::new();
    for wt in wts {
        let dir = index_path(wt).parent().unwrap().to_path_buf();
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with("busypets-index-")
            {
                left.push(entry.path());
            }
        }
    }
    left
}

#[test]
fn uncommitted_conflict_found() {
    let (_tmp, a, b) = setup();
    edit_line(&a, 10, "line 10 from a");
    edit_line(&b, 10, "line 10 from b");
    std::fs::write(a.join("new_in_a.txt"), "new\n").unwrap();
    let before = (state(&a), state(&b));

    let files = merge_conflict_files(&a, &b).unwrap();
    assert_eq!(files, vec!["src/lib.rs".to_string()]);

    assert_eq!((state(&a), state(&b)), before);
    // 새 파일은 여전히 추적되지 않은 채다
    assert!(before.0.1.contains("?? new_in_a.txt"));
    assert!(leftover_temp_indexes(&[&a, &b]).is_empty());
}

#[test]
fn no_conflict_when_different_lines() {
    let (_tmp, a, b) = setup();
    edit_line(&a, 3, "line 3 from a");
    edit_line(&b, 27, "line 27 from b");
    std::fs::write(a.join("new_in_a.txt"), "a\n").unwrap();
    std::fs::write(b.join("new_in_b.txt"), "b\n").unwrap();
    let before = (state(&a), state(&b));

    assert_eq!(merge_conflict_files(&a, &b).unwrap(), Vec::<String>::new());

    assert_eq!((state(&a), state(&b)), before);
    assert!(leftover_temp_indexes(&[&a, &b]).is_empty());
}

#[test]
fn merge_error_is_not_conflict() {
    let (_tmp, a, b) = setup();
    edit_line(&a, 10, "line 10 from a");
    edit_line(&b, 10, "line 10 from b");

    // git 저장소가 아닌 경로
    let (_plain_tmp, plain) = tempdir();
    assert!(merge_conflict_files(&a, &plain).is_err());
    assert!(merge_conflict_files(&plain, &b).is_err());

    // HEAD가 없는 저장소
    let (_empty_tmp, empty) = tempdir();
    git(&empty, &["init", "-q", "-b", "main"]);
    std::fs::write(empty.join("x.txt"), "x\n").unwrap();
    assert!(merge_conflict_files(&a, &empty).is_err());
    assert!(merge_conflict_files(&empty, &b).is_err());

    // 객체를 공유하지 않는 다른 저장소(merge-base 실패)
    let (_other_tmp, other) = tempdir();
    git(&other, &["init", "-q", "-b", "main"]);
    std::fs::write(other.join("y.txt"), "y\n").unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "other"]);
    assert!(merge_conflict_files(&a, &other).is_err());

    assert!(leftover_temp_indexes(&[&a, &b, &empty, &other]).is_empty());
}

/// `git count-objects -v` 출력(loose·pack 객체 수와 크기).
fn object_counts(wt: &Path) -> String {
    git(wt, &["count-objects", "-v"])
}

#[test]
fn merge_check_leaves_no_objects() {
    let (_tmp, a, b) = setup();
    edit_line(&a, 10, "line 10 from a");
    edit_line(&b, 10, "line 10 from b");
    std::fs::write(a.join("new_in_a.txt"), "new\n").unwrap();
    std::fs::write(b.join("new_in_b.txt"), "b\n").unwrap();
    let before = (object_counts(&a), object_counts(&b));

    // 같은 상태로 두 번, 충돌 없는 상태로 한 번
    for _ in 0..2 {
        assert_eq!(
            merge_conflict_files(&a, &b).unwrap(),
            vec!["src/lib.rs".to_string()]
        );
    }
    edit_line(&b, 10, "line 10");
    edit_line(&b, 20, "line 20 from b");
    assert_eq!(merge_conflict_files(&a, &b).unwrap(), Vec::<String>::new());

    assert_eq!((object_counts(&a), object_counts(&b)), before);
    assert!(leftover_temp_indexes(&[&a, &b]).is_empty());
}

#[test]
fn merge_supported_matches_result() {
    let (_tmp, a, b) = setup();
    match merge_conflict_files(&a, &b) {
        Ok(files) => {
            assert!(merge_supported());
            assert!(files.is_empty());
        }
        Err(GitError::Unsupported(msg)) => {
            assert!(!merge_supported());
            assert!(msg.contains("2.40"), "{msg}");
        }
        Err(e) => panic!("unexpected error: {e}"),
    }
}

#[test]
fn concurrent_checks_use_distinct_index_files() {
    let (_tmp, a, b) = setup();
    edit_line(&a, 10, "line 10 from a");
    edit_line(&b, 10, "line 10 from b");
    std::fs::write(a.join("new_in_a.txt"), "new\n").unwrap();
    let before = (state(&a), state(&b));

    let results: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..4)
            .map(|_| s.spawn(|| merge_conflict_files(&a, &b)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for r in results {
        assert_eq!(r.unwrap(), vec!["src/lib.rs".to_string()]);
    }

    assert_eq!((state(&a), state(&b)), before);
    assert!(leftover_temp_indexes(&[&a, &b]).is_empty());
}

/// index를 쓴 바로 그 초에 같은 크기로 고친 파일도, 초가 바뀐 뒤 확인하면 찾는다. 임시 index 복사본의 수정
/// 시각이 새로 찍히면(Linux) git이 그 파일을 안 바뀐 것으로 본다(2026-12-22 CI 실패).
#[test]
fn same_size_edit_in_the_index_second_is_found() {
    let (_tmp, a, b) = setup();
    let into_second = || {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        std::time::Duration::from_nanos(now.subsec_nanos().into())
    };
    let next_second = || {
        let rest = std::time::Duration::from_millis(1_020).saturating_sub(into_second());
        std::thread::sleep(rest);
    };
    next_second();
    for (wt, text) in [(&a, "AAAAA\n"), (&b, "BBBBB\n")] {
        std::fs::write(wt.join("other.txt"), "other\n").unwrap();
        git(wt, &["add", "other.txt"]);
        std::fs::write(wt.join("other.txt"), text).unwrap();
    }
    next_second();
    assert_eq!(merge_conflict_files(&a, &b).unwrap(), ["other.txt"]);
}
