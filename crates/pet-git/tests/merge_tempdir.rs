//! 머지 확인의 임시 object 폴더가 성공·실패 뒤 모두 지워지는지 본다.
//! `TMPDIR`을 바꾸므로 이 파일에는 테스트를 하나만 둔다(다른 테스트 스레드와 겹치지 않게).

use std::path::Path;
use std::process::Command;

use pet_git::merge_conflict_files;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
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
}

#[test]
fn merge_temp_objects_removed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let scratch = root.join("scratch");
    std::fs::create_dir(&scratch).unwrap();
    // SAFETY: 이 테스트 바이너리의 유일한 테스트라 다른 스레드가 환경을 읽지 않는다.
    unsafe { std::env::set_var("TMPDIR", &scratch) };
    assert_eq!(std::env::temp_dir(), scratch);

    let repo = root.join("repo");
    std::fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("f.txt"), "1\n2\n3\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let (a, b) = (root.join("a"), root.join("b"));
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "a", a.to_str().unwrap()],
    );
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "b", b.to_str().unwrap()],
    );
    std::fs::write(a.join("f.txt"), "1\nA\n3\n").unwrap();
    std::fs::write(b.join("f.txt"), "1\nB\n3\n").unwrap();

    // 성공
    assert_eq!(
        merge_conflict_files(&a, &b).unwrap(),
        vec!["f.txt".to_string()]
    );
    // 실패(HEAD가 없는 저장소: 임시 폴더를 만든 뒤 스냅샷에서 실패한다)
    let empty = root.join("empty");
    std::fs::create_dir(&empty).unwrap();
    git(&empty, &["init", "-q", "-b", "main"]);
    assert!(merge_conflict_files(&a, &empty).is_err());

    let left: Vec<_> = std::fs::read_dir(&scratch)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert!(left.is_empty(), "{left:?}");
}
