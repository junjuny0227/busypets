//! 새 버전 확인과 자동 업데이트 (계획 4 Task 10, 계획 5 Task 4a). 네트워크는 쓰지 않는다(127.0.0.1의 가짜 HTTP
//! 서버만). 앱 바꾸기는 임시 폴더의 가짜 `.app`으로만 한다(`/Applications`를 건드리지 않는다).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use busypets::brand::BUNDLE_ID;
use busypets::ui::menu_model::UpdateInfo;
use busypets::update::install::{
    self, Finish, MARKER, Outcome, Refuse, System, check_bundle, clean_updates_dir,
    confirm_started, regex_escape, rollback, swap, target_bundle,
};
use busypets::update::{
    ALLOWED_HOSTS, CHECK_INTERVAL_MS, CheckContext, FIRST_CHECK_DELAY_MS, PUBLIC_KEY,
    RETRY_PREPARE_MS, UpdateTimer, allowed_archive_url, allowed_url, check_and_prepare,
    download_page, expected_comment, fetch_text, is_newer, is_release_page, manifest_url,
    parse_manifest, platform_key_for, spawn_checker, verify_file, verify_signature,
};
use minisign::{KeyAlgorithm, KeyPair};
use semver::Version;

const REPO: &str = "junjuny0227/busypets";

// ---------- latest.json ----------

fn manifest_json(version: &str, url: &str, sig: &str) -> String {
    serde_json::json!({
        "version": version,
        "notes": "n",
        "pub_date": "2026-12-17T00:00:00Z",
        "platforms": {
            "darwin-aarch64": { "url": url, "signature": sig },
            "darwin-x86_64": { "url": url, "signature": sig },
        }
    })
    .to_string()
}

#[test]
fn manifest_url_is_the_latest_release_download() {
    assert_eq!(
        manifest_url(REPO),
        "https://github.com/junjuny0227/busypets/releases/latest/download/latest.json"
    );
}

#[test]
fn parses_latest_json_for_the_platform() {
    let url = "https://github.com/junjuny0227/busypets/releases/download/v0.2.0/a.tar.gz";
    let m = parse_manifest(&manifest_json("0.2.0", url, "SIG"), "darwin-aarch64").unwrap();
    assert_eq!(m.version, Version::new(0, 2, 0));
    assert_eq!(m.url, url);
    assert_eq!(m.signature, "SIG");
    // `v`가 붙은 버전도 읽는다.
    assert!(parse_manifest(&manifest_json("v0.2.0", url, "S"), "darwin-x86_64").is_ok());
}

#[test]
fn bad_latest_json_is_an_error() {
    for (body, platform) in [
        ("", "darwin-aarch64"),
        ("not json", "darwin-aarch64"),
        ("[]", "darwin-aarch64"),
        (r#"{"version":"latest","platforms":{}}"#, "darwin-aarch64"),
        (r#"{"version":"0.2.0"}"#, "darwin-aarch64"),
        (
            r#"{"version":"0.2.0","platforms":{"darwin-aarch64":{"url":"u"}}}"#,
            "darwin-aarch64",
        ),
        (
            r#"{"version":"0.2.0","platforms":{"darwin-aarch64":{"url":"u","signature":"s"}}}"#,
            "windows-x86_64",
        ),
    ] {
        assert!(parse_manifest(body, platform).is_err(), "{body}");
    }
}

#[test]
fn platform_keys() {
    assert_eq!(platform_key_for("macos", "aarch64"), Some("darwin-aarch64"));
    assert_eq!(platform_key_for("macos", "x86_64"), Some("darwin-x86_64"));
    assert_eq!(platform_key_for("linux", "x86_64"), None);
    assert_eq!(platform_key_for("macos", "powerpc"), None);
}

#[test]
fn newer_is_semver() {
    let v = |s| Version::parse(s).unwrap();
    assert!(is_newer(&v("0.2.0"), "0.1.0"));
    assert!(!is_newer(&v("0.1.0"), "0.1.0"));
    assert!(!is_newer(&v("0.0.9"), "0.1.0"));
    // 같은 버전의 정식판은 시험판보다 새것이다.
    assert!(is_newer(&v("0.2.0"), "0.2.0-rc.1"));
    assert!(!is_newer(&v("0.2.0"), "dev"));
}

// ---------- 주소 ----------

#[test]
fn only_github_hosts_over_https() {
    assert_eq!(
        ALLOWED_HOSTS,
        [
            "github.com",
            "objects.githubusercontent.com",
            "release-assets.githubusercontent.com"
        ]
    );
    for ok in [
        "https://github.com/junjuny0227/busypets/releases/latest/download/latest.json",
        "https://objects.githubusercontent.com/github-production-release-asset/x?sig=1",
        "https://release-assets.githubusercontent.com/x/y",
    ] {
        assert!(allowed_url(ok, false), "{ok}");
    }
    for bad in [
        "http://github.com/x",
        "https://github.com.evil.test/x",
        "https://evil.test/github.com/x",
        "https://user@github.com/x",
        "https://github.com:8443/x",
        "https://api.github.com/x",
        "http://127.0.0.1:8080/latest.json",
        "file:///tmp/latest.json",
        "",
    ] {
        assert!(!allowed_url(bad, false), "{bad}");
    }
    // 디버그 빌드의 확인용 서버만 http 127.0.0.1을 받는다.
    assert!(allowed_url("http://127.0.0.1:8080/latest.json", true));
    assert!(allowed_url("http://127.0.0.1/latest.json", true));
    assert!(!allowed_url("http://127.0.0.1.evil.test/x", true));
    assert!(!allowed_url("http://localhost:8080/x", true));
    assert!(!allowed_url("http://127.0.0.1:80x/x", true));
}

#[test]
fn archive_url_must_be_this_repos_release_download() {
    let ok = "https://github.com/junjuny0227/busypets/releases/download/v0.2.0/busypets-0.2.0-macos-universal.app.tar.gz";
    assert!(allowed_archive_url(ok, REPO, false));
    for bad in [
        "https://github.com/someone/busypets/releases/download/v0.2.0/a.tar.gz",
        "https://github.com/junjuny0227/busypets-evil/releases/download/v0.2.0/a.tar.gz",
        "https://github.com/junjuny0227/busypets/releases/download/../../x/a.tar.gz",
        "https://objects.githubusercontent.com/a.tar.gz",
        "http://127.0.0.1:1/a.tar.gz",
    ] {
        assert!(!allowed_archive_url(bad, REPO, false), "{bad}");
    }
    assert!(allowed_archive_url(
        "http://127.0.0.1:1/a.tar.gz",
        REPO,
        true
    ));
}

#[test]
fn only_this_repos_release_page_is_opened() {
    let ok = "https://github.com/junjuny0227/busypets/releases/tag/v0.2.0";
    assert!(is_release_page(ok, REPO));
    assert_eq!(download_page(ok, REPO), ok);
    let latest = "https://github.com/junjuny0227/busypets/releases/latest";
    for bad in [
        "http://github.com/junjuny0227/busypets/releases/tag/v0.2.0",
        "https://github.com/someone/busypets/releases/tag/v0.2.0",
        "https://github.com/junjuny0227/busypets-evil/releases/tag/v0.2.0",
        "https://github.com.evil.test/junjuny0227/busypets/releases/tag/v0.2.0",
        "https://github.com/junjuny0227/busypets/releases/../../other",
        "https://github.com/junjuny0227/busypets/releases/tag/v 1",
        "file:///Applications/Calculator.app",
        "-a Calculator",
        "x-apple.systempreferences:com.apple.preference",
        "",
    ] {
        assert!(!is_release_page(bad, REPO), "{bad}");
        assert_eq!(download_page(bad, REPO), latest, "{bad}");
    }
}

// ---------- 서명 ----------

/// 시험용 키 쌍(테스트마다 새로 만든다. 릴리스 키와 무관하다): (공개 키 파일 내용, 비밀 키).
fn test_keys() -> (String, minisign::SecretKey) {
    let KeyPair { pk, sk } = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    (pk.to_box().unwrap().into_string(), sk)
}

fn sign(sk: &minisign::SecretKey, data: &[u8], comment: &str) -> String {
    minisign::sign(None, sk, data, Some(comment), None)
        .unwrap()
        .into_string()
}

#[test]
fn shipped_public_key_parses_and_rejects_foreign_signatures() {
    assert!(PUBLIC_KEY.starts_with("untrusted comment: minisign public key"));
    let (_, sk) = test_keys();
    let sig = sign(&sk, b"data", &expected_comment("1.0.0"));
    let err = verify_signature(PUBLIC_KEY, b"data", &sig, "1.0.0").unwrap_err();
    // 키는 읽혔고(키 오류가 아님) 시험용 키의 서명은 통과하지 않는다.
    assert!(!err.starts_with("public key:"), "{err}");
}

#[test]
fn signature_good_bad_tampered() {
    let (pk, sk) = test_keys();
    let data = b"busypets update archive".to_vec();
    let sig = sign(&sk, &data, &expected_comment("0.2.0"));
    assert_eq!(expected_comment("0.2.0"), "busypets 0.2.0");
    verify_signature(&pk, &data, &sig, "0.2.0").unwrap();

    // 데이터가 바뀌면.
    let mut tampered = data.clone();
    tampered[0] ^= 1;
    assert!(verify_signature(&pk, &tampered, &sig, "0.2.0").is_err());
    // 다른 키로 서명했으면.
    let (_, other) = test_keys();
    let foreign = sign(&other, &data, &expected_comment("0.2.0"));
    assert!(verify_signature(&pk, &data, &foreign, "0.2.0").is_err());
    // 다른 버전으로 서명한 파일을 새 버전이라고 내밀면(trusted comment는 서명된다).
    let old = sign(&sk, &data, &expected_comment("0.1.0"));
    assert!(verify_signature(&pk, &data, &old, "0.2.0").is_err());
    // trusted comment를 고치면 서명이 깨진다.
    let forged = sig.replace("busypets 0.2.0", "busypets 0.3.0");
    assert!(verify_signature(&pk, &data, &forged, "0.3.0").is_err());
    // 서명 글이 아니면.
    assert!(verify_signature(&pk, &data, "garbage", "0.2.0").is_err());
    assert!(verify_signature(&pk, &data, "", "0.2.0").is_err());
}

#[test]
fn file_signature_streams() {
    let dir = tempfile::tempdir().unwrap();
    let (pk, sk) = test_keys();
    let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let path = dir.path().join("a.tar.gz");
    std::fs::write(&path, &data).unwrap();
    let sig = sign(&sk, &data, &expected_comment("0.2.0"));
    verify_file(&pk, &path, &sig, "0.2.0").unwrap();
    let mut bad = data.clone();
    *bad.last_mut().unwrap() ^= 1;
    std::fs::write(&path, &bad).unwrap();
    assert!(verify_file(&pk, &path, &sig, "0.2.0").is_err());
}

// ---------- 가짜 HTTP 서버 ----------

struct Route {
    status: &'static str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

/// 경로마다 정해진 응답을 주는 가짜 서버. 받은 요청 경로를 모은다.
fn serve(routes: HashMap<String, Route>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen2 = seen.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim_end().is_empty() {
                    break;
                }
            }
            let path = first.split(' ').nth(1).unwrap_or("").to_string();
            seen2.lock().unwrap().push(path.clone());
            let (status, headers, body) = match routes.get(&path) {
                Some(r) => (r.status, r.headers.clone(), r.body.clone()),
                None => ("404 Not Found", vec![], b"no".to_vec()),
            };
            let mut head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n",
                body.len()
            );
            for (k, v) in headers {
                head.push_str(&format!("{k}: {v}\r\n"));
            }
            head.push_str("\r\n");
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    (base, seen)
}

fn ok(body: impl Into<Vec<u8>>) -> Route {
    Route {
        status: "200 OK",
        headers: vec![],
        body: body.into(),
    }
}

fn redirect(to: &str) -> Route {
    Route {
        status: "302 Found",
        headers: vec![("Location".into(), to.into())],
        body: vec![],
    }
}

#[test]
fn fetch_follows_allowed_redirects_only() {
    let mut routes = HashMap::new();
    routes.insert("/latest.json".to_string(), redirect("/v1/latest.json"));
    routes.insert("/v1/latest.json".to_string(), ok("{\"a\":1}"));
    routes.insert(
        "/evil.json".to_string(),
        redirect("https://evil.test/latest.json"),
    );
    routes.insert("/big.json".to_string(), ok(vec![b' '; 100 * 1024]));
    let (base, seen) = serve(routes);

    assert_eq!(
        fetch_text(&format!("{base}/latest.json"), true).unwrap(),
        "{\"a\":1}"
    );
    let err = fetch_text(&format!("{base}/evil.json"), true).unwrap_err();
    assert!(err.contains("refusing https://evil.test"), "{err}");
    // 크기 상한(64 KB)을 넘으면 실패.
    assert!(fetch_text(&format!("{base}/big.json"), true).is_err());
    // 릴리스 빌드 설정(allow_local false)은 127.0.0.1에 요청하지 않는다.
    let before = seen.lock().unwrap().len();
    assert!(fetch_text(&format!("{base}/latest.json"), false).is_err());
    assert_eq!(seen.lock().unwrap().len(), before);
    // HTTP 오류.
    assert!(fetch_text(&format!("{base}/missing"), true).is_err());
}

// ---------- 가짜 .app ----------

fn plist(id: &str, version: &str, exe: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
<key>CFBundleVersion</key><string>{version}</string>
<key>CFBundleExecutable</key><string>{exe}</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>"#
    )
}

/// `<dir>/busypets.app`(실행 파일은 `/usr/bin/true` 복사본, ad-hoc 서명).
fn fake_app(dir: &Path, id: &str, version: &str) -> PathBuf {
    let app = dir.join("busypets.app");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::write(
        app.join("Contents/Info.plist"),
        plist(id, version, "busypets"),
    )
    .unwrap();
    let exe = app.join("Contents/MacOS/busypets");
    std::fs::copy("/usr/bin/true", &exe).unwrap();
    let st = Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-"])
        .arg(&app)
        .output()
        .unwrap();
    assert!(
        st.status.success(),
        "{}",
        String::from_utf8_lossy(&st.stderr)
    );
    app
}

fn version_of(app: &Path) -> String {
    install::plist_value(app, "CFBundleShortVersionString").unwrap()
}

#[test]
fn bundle_checks() {
    let dir = tempfile::tempdir().unwrap();
    let good = fake_app(&dir.path().join("good"), BUNDLE_ID, "0.2.0");
    check_bundle(&good, "0.2.0").unwrap();
    install::check_code_signature(&good).unwrap();
    // 버전이 latest.json과 다르면.
    assert!(check_bundle(&good, "0.3.0").is_err());
    // 다른 번들 ID.
    let other = fake_app(&dir.path().join("other"), "com.example.evil", "0.2.0");
    assert!(check_bundle(&other, "0.2.0").is_err());
    // 풀린 폴더에 다른 것이 더 있으면.
    let extra = fake_app(&dir.path().join("extra"), BUNDLE_ID, "0.2.0");
    std::fs::write(dir.path().join("extra/README"), "x").unwrap();
    assert!(check_bundle(&extra, "0.2.0").is_err());
    // 실행 파일이 없으면.
    let noexe = fake_app(&dir.path().join("noexe"), BUNDLE_ID, "0.2.0");
    std::fs::remove_file(noexe.join("Contents/MacOS/busypets")).unwrap();
    assert!(check_bundle(&noexe, "0.2.0").is_err());
    // 서명한 뒤 고친 번들은 codesign이 거절한다.
    let edited = fake_app(&dir.path().join("edited"), BUNDLE_ID, "0.2.0");
    std::fs::write(
        edited.join("Contents/Info.plist"),
        plist(BUNDLE_ID, "0.2.0", "busypets") + "\n",
    )
    .unwrap();
    assert!(install::check_code_signature(&edited).is_err());
}

#[test]
fn target_bundle_refuses_unsafe_places() {
    let dir = tempfile::tempdir().unwrap();
    let app = fake_app(dir.path(), BUNDLE_ID, "0.1.0");
    let exe = app.join("Contents/MacOS/busypets");
    assert_eq!(target_bundle(&exe), Ok(app.clone()));
    assert_eq!(
        target_bundle(Path::new(
            "/private/var/folders/x/AppTranslocation/ABC/d/busypets.app/Contents/MacOS/busypets"
        )),
        Err(Refuse::Translocated)
    );
    assert_eq!(
        target_bundle(Path::new("/Users/dev/busypets/target/debug/busypets")),
        Err(Refuse::NotBundle)
    );
    // 쓸 수 없는 폴더(읽기 전용 dmg 볼륨과 같다).
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    let got = target_bundle(&exe);
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(got, Err(Refuse::NotWritable(dir.path().to_path_buf())));
}

#[test]
fn swap_and_rollback_on_fake_app() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    let target = fake_app(&apps, BUNDLE_ID, "0.1.0");
    let staged = fake_app(&dir.path().join("staged"), BUNDLE_ID, "0.2.0");
    let incoming = install::stage_next_to(&staged, &target).unwrap();
    assert_eq!(incoming, apps.join(".busypets.app.incoming"));
    let backup = swap(&incoming, &target).unwrap();
    assert_eq!(backup, apps.join(".busypets.app.backup"));
    assert_eq!(version_of(&target), "0.2.0");
    assert_eq!(version_of(&backup), "0.1.0");
    assert!(!incoming.exists());
    rollback(&target, &backup).unwrap();
    assert_eq!(version_of(&target), "0.1.0");
    assert!(!backup.exists());
    assert!(!apps.join(".busypets.app.failed").exists());

    // 새 번들이 없어 둘째 rename이 실패하면 예전 앱이 제자리에 남는다.
    let err = swap(&apps.join(".busypets.app.missing"), &target).unwrap_err();
    assert!(err.contains("move new app"), "{err}");
    assert_eq!(version_of(&target), "0.1.0");
}

#[test]
fn marker_is_confirmed_only_by_its_version() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(MARKER), r#"{"version":"0.2.0"}"#).unwrap();
    assert!(!confirm_started(dir.path(), "0.1.0"));
    assert!(dir.path().join(MARKER).exists());
    assert!(confirm_started(dir.path(), "0.2.0"));
    assert!(!dir.path().join(MARKER).exists());
    assert!(!confirm_started(dir.path(), "0.2.0"));
}

#[test]
fn clean_keeps_current_version_marker_and_log() {
    let dir = tempfile::tempdir().unwrap();
    for d in ["0.1.5", "0.2.0"] {
        std::fs::create_dir_all(dir.path().join(d)).unwrap();
    }
    for f in [MARKER, install::LOG, "stray.tar.gz"] {
        std::fs::write(dir.path().join(f), "x").unwrap();
    }
    clean_updates_dir(dir.path(), "0.2.0");
    let mut left: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["0.2.0", "install.log", "installing.json"]);
}

#[test]
fn pkill_pattern_is_escaped() {
    assert_eq!(
        regex_escape("/A b/busypets.app/Contents/MacOS/busypets"),
        "/A b/busypets\\.app/Contents/MacOS/busypets"
    );
    assert_eq!(regex_escape("a(1)+[x]"), "a\\(1\\)\\+\\[x\\]");
}

/// 가짜 바깥 동작: `launch`가 확인 표시를 지우면 "새 앱이 떴다".
struct FakeSystem {
    updates: PathBuf,
    new_app_starts: bool,
    launched: Mutex<Vec<String>>,
    stopped: Mutex<usize>,
}

impl FakeSystem {
    fn new(updates: &Path, new_app_starts: bool) -> Self {
        FakeSystem {
            updates: updates.to_path_buf(),
            new_app_starts,
            launched: Mutex::new(Vec::new()),
            stopped: Mutex::new(0),
        }
    }
}

impl System for FakeSystem {
    fn alive(&self, _pid: u32) -> bool {
        false
    }
    fn launch(&self, app: &Path) -> Result<(), String> {
        let v = version_of(app);
        if self.new_app_starts && v != "0.1.0" {
            assert!(confirm_started(&self.updates, &v));
        }
        self.launched.lock().unwrap().push(v);
        Ok(())
    }
    fn stop(&self, _app: &Path) {
        *self.stopped.lock().unwrap() += 1;
    }
    fn check_signature(&self, app: &Path) -> Result<(), String> {
        install::check_code_signature(app)
    }
}

struct Lab {
    _dir: tempfile::TempDir,
    target: PathBuf,
    staged: PathBuf,
    updates: PathBuf,
}

/// 임시 폴더의 `Applications/busypets.app`(0.1.0)과 `data/updates/0.2.0/unpacked/busypets.app`(0.2.0).
fn lab() -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let target = fake_app(&dir.path().join("Applications"), BUNDLE_ID, "0.1.0");
    let updates = dir.path().join("data/updates");
    let staged = fake_app(&updates.join("0.2.0/unpacked"), BUNDLE_ID, "0.2.0");
    Lab {
        _dir: dir,
        target,
        staged,
        updates,
    }
}

fn finish(lab: &Lab, sys: &FakeSystem) -> Result<Outcome, String> {
    let f = Finish {
        pid: 1,
        staged: &lab.staged,
        target: &lab.target,
        updates_dir: &lab.updates,
        wait_exit: Duration::from_secs(1),
        wait_confirm: Duration::from_millis(300),
        poll: Duration::from_millis(20),
    };
    install::finish_with(&f, sys)
}

#[test]
fn finish_replaces_and_cleans_up() {
    let lab = lab();
    let sys = FakeSystem::new(&lab.updates, true);
    assert_eq!(finish(&lab, &sys), Ok(Outcome::Updated("0.2.0".into())));
    assert_eq!(version_of(&lab.target), "0.2.0");
    let apps = lab.target.parent().unwrap();
    assert!(!apps.join(".busypets.app.backup").exists());
    assert!(!apps.join(".busypets.app.incoming").exists());
    assert!(!lab.updates.join(MARKER).exists());
    assert!(!lab.updates.join("0.2.0").exists());
    assert_eq!(*sys.launched.lock().unwrap(), ["0.2.0"]);
    // 스스로 만든 파일처럼 격리 표시가 없다.
    let x = Command::new("/usr/bin/xattr")
        .arg("-p")
        .arg("com.apple.quarantine")
        .arg(&lab.target)
        .output()
        .unwrap();
    assert!(!x.status.success());
}

#[test]
fn finish_rolls_back_when_the_new_app_does_not_start() {
    let lab = lab();
    let sys = FakeSystem::new(&lab.updates, false);
    let got = finish(&lab, &sys);
    assert!(matches!(got, Ok(Outcome::RolledBack(_))), "{got:?}");
    assert_eq!(version_of(&lab.target), "0.1.0");
    assert!(
        !lab.target
            .parent()
            .unwrap()
            .join(".busypets.app.backup")
            .exists()
    );
    assert!(!lab.updates.join(MARKER).exists());
    assert_eq!(*sys.stopped.lock().unwrap(), 1);
    // 새 앱을 한 번, 되돌린 예전 앱을 한 번 열었다.
    assert_eq!(*sys.launched.lock().unwrap(), ["0.2.0", "0.1.0"]);
}

#[test]
fn finish_refuses_a_broken_staged_bundle_and_reopens_the_old_app() {
    let lab = lab();
    // 준비한 뒤 데이터 폴더의 번들이 바뀌었다(서명이 깨진다).
    std::fs::write(lab.staged.join("Contents/MacOS/busypets"), b"#!/bin/sh\n").unwrap();
    let sys = FakeSystem::new(&lab.updates, true);
    assert!(finish(&lab, &sys).is_err());
    assert_eq!(version_of(&lab.target), "0.1.0");
    assert_eq!(*sys.launched.lock().unwrap(), ["0.1.0"]);
}

// ---------- 확인부터 준비까지 ----------

/// tar.gz(`busypets.app` 하나)를 만든다(릴리스 스크립트와 같은 방법).
fn tarball(app_parent: &Path, out: &Path) {
    let st = Command::new("/usr/bin/tar")
        .env("COPYFILE_DISABLE", "1")
        .arg("-czf")
        .arg(out)
        .arg("-C")
        .arg(app_parent)
        .arg("busypets.app")
        .status()
        .unwrap();
    assert!(st.success());
}

#[test]
fn check_and_prepare_downloads_verifies_and_unpacks() {
    let dir = tempfile::tempdir().unwrap();
    let (pk, sk) = test_keys();
    let src = fake_app(&dir.path().join("src"), BUNDLE_ID, "0.2.0");
    let archive = dir.path().join("a.tar.gz");
    tarball(src.parent().unwrap(), &archive);
    let bytes = std::fs::read(&archive).unwrap();
    let good_sig = sign(&sk, &bytes, &expected_comment("0.2.0"));
    let (_, other) = test_keys();
    let bad_sig = sign(&other, &bytes, &expected_comment("0.2.0"));

    let (abase, _) = serve(HashMap::from([("/a.tar.gz".to_string(), ok(bytes))]));
    let url = format!("{abase}/a.tar.gz");
    let (mbase, _) = serve(HashMap::from([
        (
            "/good.json".to_string(),
            ok(manifest_json("0.2.0", &url, &good_sig)),
        ),
        (
            "/bad.json".to_string(),
            ok(manifest_json("0.2.0", &url, &bad_sig)),
        ),
        (
            "/same.json".to_string(),
            ok(manifest_json("0.1.0", &url, &good_sig)),
        ),
    ]));

    let current = fake_app(&dir.path().join("Applications"), BUNDLE_ID, "0.1.0");
    let ctx = |json: &str, data: &str| CheckContext {
        manifest_url: format!("{mbase}/{json}"),
        allow_local: true,
        current_version: "0.1.0".into(),
        exe: current.join("Contents/MacOS/busypets"),
        updates_dir: dir.path().join(data).join("updates"),
        public_key: pk.clone(),
    };

    // 같은 버전: 없음.
    assert_eq!(check_and_prepare(&ctx("same.json", "d0")), Ok(None));
    // 확인 실패는 "새 버전 없음"과 다르다.
    assert!(check_and_prepare(&ctx("missing.json", "d0")).is_err());

    // 좋은 서명: 풀어서 검사한 번들.
    let info = check_and_prepare(&ctx("good.json", "d1")).unwrap().unwrap();
    assert_eq!(info.version, "0.2.0");
    assert_eq!(
        info.url,
        "https://github.com/junjuny0227/busypets/releases/tag/v0.2.0"
    );
    let staged = info.staged.unwrap();
    assert_eq!(
        staged,
        dir.path().join("d1/updates/0.2.0/unpacked/busypets.app")
    );
    assert_eq!(version_of(&staged), "0.2.0");
    assert!(!dir.path().join("d1/updates/0.2.0/update.tar.gz").exists());
    // 같은 버전을 다시 확인하면 받은 것을 그대로 쓴다.
    let again = check_and_prepare(&ctx("good.json", "d1")).unwrap().unwrap();
    assert_eq!(again.staged, Some(staged));

    // 다른 키의 서명: 알림만(풀지 않고 받은 파일도 지운다).
    let info = check_and_prepare(&ctx("bad.json", "d2")).unwrap().unwrap();
    assert_eq!(info.staged, None);
    assert!(!dir.path().join("d2/updates/0.2.0/unpacked").exists());
    assert!(!dir.path().join("d2/updates/0.2.0/update.tar.gz").exists());

    // 개발 빌드(.app 밖)는 받지 않고 알림만.
    let mut dev = ctx("good.json", "d3");
    dev.exe = dir.path().join("target/debug/busypets");
    let info = check_and_prepare(&dev).unwrap().unwrap();
    assert_eq!(info.staged, None);
    assert!(!dir.path().join("d3/updates").exists());
}

// ---------- 시각 ----------

#[test]
fn update_check_every_hour() {
    const START: u64 = 1_765_000_000_000;
    assert_eq!(FIRST_CHECK_DELAY_MS, 60_000);
    assert_eq!(CHECK_INTERVAL_MS, 3_600_000);
    let mut t = UpdateTimer::new(START);
    // 시작 1분 뒤 한 번.
    assert!(!t.due(START + 59_999, true));
    assert!(t.due(START + 60_000, true));
    t.mark_checked(START + 60_000, false);
    assert!(!t.due(START + 60_001, true));
    assert_eq!(t.next_ms(), START + 60_000 + CHECK_INTERVAL_MS);
    // 그 뒤 1시간마다.
    assert!(!t.due(START + 60_000 + CHECK_INTERVAL_MS - 1, true));
    assert!(t.due(START + 60_000 + CHECK_INTERVAL_MS, true));
    // 새 버전을 준비하지 못했으면 수십 MB를 매시간 다시 받지 않게 하루 뒤에 본다.
    assert_eq!(RETRY_PREPARE_MS, 86_400_000);
    t.mark_checked(START, true);
    assert_eq!(t.next_ms(), START + RETRY_PREPARE_MS);
}

/// 메뉴 "업데이트 확인": 자동 확인이 꺼져 있어도 바로 확인하고, 새 버전이 없거나 실패해도 결과를 알린다.
#[test]
fn manual_check_runs_now_and_always_reports() {
    let (ask, asked) = mpsc::channel();
    let (out, reports) = mpsc::channel();
    let n = AtomicUsize::new(0);
    spawn_checker(
        u64::MAX / 2,
        || false,
        asked,
        move || match n.fetch_add(1, Ordering::Relaxed) {
            0 => Ok(None),
            _ => Err("offline".into()),
        },
        move |r| out.send(r).unwrap(),
    )
    .unwrap();
    let wait = Duration::from_secs(5);
    ask.send(()).unwrap();
    let r = reports.recv_timeout(wait).unwrap();
    assert!(r.manual);
    assert_eq!(r.result, Ok(None));
    ask.send(()).unwrap();
    let r = reports.recv_timeout(wait).unwrap();
    assert!(r.manual);
    assert_eq!(r.result, Err("offline".into()));
}

/// 자동 확인은 새 버전이 있을 때만 알린다. 앱이 끝나(보내는 쪽이 사라져) 채널이 닫히면 스레드도 끝난다.
#[test]
fn automatic_check_reports_only_new_versions() {
    let run = |found: Option<UpdateInfo>| {
        let (ask, asked) = mpsc::channel();
        let (out, reports) = mpsc::channel();
        let (did, checked) = mpsc::channel();
        let thread = spawn_checker(
            0,
            || true,
            asked,
            move || {
                did.send(()).unwrap();
                Ok(found.clone())
            },
            move |r| out.send(r).unwrap(),
        )
        .unwrap();
        checked.recv_timeout(Duration::from_secs(5)).unwrap();
        drop(ask);
        thread.join().unwrap();
        reports.try_iter().collect::<Vec<_>>()
    };
    assert_eq!(run(None), []);
    let info = UpdateInfo {
        version: "0.3.0".into(),
        url: "u".into(),
        staged: None,
    };
    let got = run(Some(info.clone()));
    assert_eq!(got.len(), 1);
    assert!(!got[0].manual);
    assert_eq!(got[0].result, Ok(Some(info)));
}

#[test]
fn update_check_can_be_disabled() {
    const START: u64 = 1_765_000_000_000;
    let t = UpdateTimer::new(START);
    assert!(!t.due(START + 10 * CHECK_INTERVAL_MS, false));
}
