//! 새 버전 확인 (계획 4 Task 10). 네트워크는 쓰지 않는다(127.0.0.1의 가짜 HTTP 서버만).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

use busypets::ui::menu_model::UpdateInfo;
use busypets::update::{
    CHECK_INTERVAL_MS, FIRST_CHECK_DELAY_MS, UpdateTimer, check_url, download_page,
    is_release_page, latest_release_url, parse_latest_release,
};

fn release(tag: &str, draft: bool, prerelease: bool) -> String {
    format!(
        r#"{{"tag_name":"{tag}","name":"busypets {tag}","draft":{draft},"prerelease":{prerelease},
            "html_url":"https://github.com/junjuny0227/busypets/releases/tag/{tag}","assets":[]}}"#
    )
}

#[test]
fn newer_release_detected() {
    let got = parse_latest_release(&release("v0.2.0", false, false), "0.1.0");
    assert_eq!(
        got,
        Some(UpdateInfo {
            version: "0.2.0".into(),
            url: "https://github.com/junjuny0227/busypets/releases/tag/v0.2.0".into(),
        })
    );
    // `v` 없는 태그도 읽는다.
    assert!(parse_latest_release(&release("0.1.1", false, false), "0.1.0").is_some());
}

#[test]
fn only_this_repos_release_page_is_opened() {
    const REPO: &str = "junjuny0227/busypets";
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

#[test]
fn same_or_older_is_none() {
    assert_eq!(
        parse_latest_release(&release("v0.1.0", false, false), "0.1.0"),
        None
    );
    assert_eq!(
        parse_latest_release(&release("v0.0.9", false, false), "0.1.0"),
        None
    );
    // 같은 버전의 정식판은 현재 시험판보다 새것이다(semver 순서).
    assert!(parse_latest_release(&release("v0.2.0", false, false), "0.2.0-rc.1").is_some());
}

#[test]
fn draft_or_prerelease_ignored() {
    assert_eq!(
        parse_latest_release(&release("v0.2.0", true, false), "0.1.0"),
        None
    );
    assert_eq!(
        parse_latest_release(&release("v0.2.0", false, true), "0.1.0"),
        None
    );
}

#[test]
fn garbage_json_is_none() {
    for body in [
        "",
        "not json",
        "[]",
        r#"{"message":"Not Found"}"#,
        r#"{"tag_name":"latest","html_url":"https://x","draft":false,"prerelease":false}"#,
        r#"{"tag_name":"v0.2.0","draft":false,"prerelease":false}"#,
    ] {
        assert_eq!(parse_latest_release(body, "0.1.0"), None, "{body}");
    }
    // 현재 버전이 틀려도 None이다.
    assert_eq!(
        parse_latest_release(&release("v0.2.0", false, false), "dev"),
        None
    );
}

#[test]
fn release_url_uses_repo() {
    assert_eq!(
        latest_release_url("junjuny0227/busypets"),
        "https://api.github.com/repos/junjuny0227/busypets/releases/latest"
    );
}

/// 요청 하나에 정해진 응답을 주는 가짜 HTTP 서버. 받은 요청 줄과 헤더를 돌려준다.
fn fake_server(status: &str, body: String) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/repos/o/r/releases/latest",
        listener.local_addr().unwrap()
    );
    let status = status.to_string();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut head = Vec::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.trim_end().to_string();
            if line.is_empty() {
                break;
            }
            head.push(line);
        }
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        head
    });
    (url, handle)
}

#[test]
fn check_url_reads_fake_server() {
    let (url, server) = fake_server("200 OK", release("v9.0.0", false, false));
    let got = check_url(&url, "0.1.0").unwrap();
    assert_eq!(got.version, "9.0.0");
    let head = server.join().unwrap();
    assert!(head[0].starts_with("GET /repos/o/r/releases/latest "));
    // GitHub API는 User-Agent가 없으면 거절한다.
    assert!(
        head.iter()
            .any(|h| h.to_ascii_lowercase().starts_with("user-agent: busypets"))
    );
}

#[test]
fn check_url_http_error_is_none() {
    let (url, server) = fake_server("404 Not Found", r#"{"message":"Not Found"}"#.into());
    assert_eq!(check_url(&url, "0.1.0"), None);
    server.join().unwrap();
}

#[test]
fn check_url_unreachable_is_none() {
    // 듣는 쪽이 없는 포트.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    assert_eq!(
        check_url(&format!("http://127.0.0.1:{port}/x"), "0.1.0"),
        None
    );
}

#[test]
fn update_check_once_a_day() {
    const START: u64 = 1_765_000_000_000;
    assert_eq!(FIRST_CHECK_DELAY_MS, 60_000);
    assert_eq!(CHECK_INTERVAL_MS, 86_400_000);
    let mut t = UpdateTimer::new(START);
    // 시작 1분 뒤 한 번.
    assert!(!t.due(START + 59_999, true));
    assert!(t.due(START + 60_000, true));
    t.mark_checked(START + 60_000);
    assert!(!t.due(START + 60_001, true));
    assert_eq!(t.next_ms(), START + 60_000 + CHECK_INTERVAL_MS);
    // 그 뒤 24시간마다.
    assert!(!t.due(START + 60_000 + CHECK_INTERVAL_MS - 1, true));
    assert!(t.due(START + 60_000 + CHECK_INTERVAL_MS, true));
}

#[test]
fn update_check_can_be_disabled() {
    const START: u64 = 1_765_000_000_000;
    let t = UpdateTimer::new(START);
    assert!(!t.due(START + 10 * CHECK_INTERVAL_MS, false));
}
