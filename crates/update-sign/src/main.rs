//! busypets 자동 업데이트의 릴리스 쪽 도구(계획 5 Task 4a). 앱에는 들어가지 않는다.
//!
//! ```text
//! busypets-update-sign keygen <secret key out> <public key out>
//! busypets-update-sign sign <archive> <version> <public key>
//! busypets-update-sign manifest <archive> <version> <repo> <pub date> <out latest.json>
//! ```
//!
//! - `keygen`: minisign Ed25519 키 쌍을 만든다. 비밀 키는 암호 없이 모드 600으로 쓰고, 있는 파일은 덮어쓰지
//!   않는다. 비밀 키를 화면에 내지 않는다.
//! - `sign`: 비밀 키는 환경 변수에서만 읽는다(명령줄에 두지 않는다. `ps`에 보인다). `BUSYPETS_UPDATE_KEY`(키 파일
//!   내용, GitHub Actions secret) 또는 `BUSYPETS_UPDATE_KEY_FILE`(키 파일 경로, 로컬). 암호를 건 키면
//!   `BUSYPETS_UPDATE_KEY_PASSWORD`. 둘 다 없으면 실패한다(서명 없는 업데이트를 내지 않는다). `<archive>.sig`를 쓰고,
//!   앱과 같은 `minisign-verify`로 `<public key>`(앱에 들어가는 공개 키)에 대해 다시 검증한다.
//!   trusted comment는 `busypets <version>`이다. 앱이 이 값을 확인한다(`update::expected_comment`).
//! - `manifest`: `latest.json`을 쓴다. 실행 파일이 유니버설이라 `darwin-aarch64`과 `darwin-x86_64`가 같은 파일을
//!   가리킨다.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use minisign::{KeyAlgorithm, KeyPair, SecretKey, SecretKeyBox};

const APP_NAME: &str = "busypets";
pub const KEY_ENV: &str = "BUSYPETS_UPDATE_KEY";
pub const KEY_FILE_ENV: &str = "BUSYPETS_UPDATE_KEY_FILE";
pub const KEY_PASSWORD_ENV: &str = "BUSYPETS_UPDATE_KEY_PASSWORD";

const USAGE: &str = "\
usage:
  busypets-update-sign keygen <secret key out> <public key out>
  busypets-update-sign sign <archive> <version> <public key>
  busypets-update-sign manifest <archive> <version> <repo> <pub date> <out latest.json>
secret key for `sign`: $BUSYPETS_UPDATE_KEY (key text) or $BUSYPETS_UPDATE_KEY_FILE (path),
optional $BUSYPETS_UPDATE_KEY_PASSWORD";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["keygen", secret, public] => keygen(Path::new(secret), Path::new(public)),
        ["sign", archive, version, public] => {
            let key = secret_key_from_env();
            key.and_then(|sk| sign(Path::new(archive), version, Path::new(public), &sk))
                .map(|sig| eprintln!("signed: {}", sig.display()))
        }
        ["manifest", archive, version, repo, date, out] => {
            manifest(Path::new(archive), version, repo, date)
                .and_then(|json| fs::write(out, json).map_err(|e| format!("write {out}: {e}")))
        }
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("busypets-update-sign: {e}");
            ExitCode::FAILURE
        }
    }
}

/// 앱이 확인하는 trusted comment. 앱의 `update::expected_comment`와 같아야 한다.
pub fn trusted_comment(version: &str) -> String {
    format!("{APP_NAME} {version}")
}

/// 업데이트 파일 이름. 앱은 이름을 보지 않고 `latest.json`의 URL을 따른다.
pub fn archive_name(version: &str) -> String {
    format!("{APP_NAME}-{version}-macos-universal.app.tar.gz")
}

fn keygen(secret: &Path, public: &Path) -> Result<(), String> {
    for p in [secret, public] {
        if p.exists() {
            return Err(format!("{} exists; not overwriting", p.display()));
        }
    }
    let KeyPair { pk, sk } = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519)
        .map_err(|e| format!("keygen: {e}"))?;
    let sk_box = sk
        .to_box(Some("busypets update secret key"))
        .map_err(|e| format!("secret key box: {e}"))?;
    let pk_box = pk.to_box().map_err(|e| format!("public key box: {e}"))?;
    write_private(secret, sk_box.into_string().as_bytes())?;
    fs::write(public, pk_box.into_string()).map_err(|e| format!("{}: {e}", public.display()))?;
    eprintln!(
        "secret key: {} (mode 600)\npublic key: {}",
        secret.display(),
        public.display()
    );
    Ok(())
}

#[cfg(unix)]
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    f.write_all(bytes)
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(not(unix))]
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// 환경 변수의 비밀 키. 없으면 실패한다.
fn secret_key_from_env() -> Result<SecretKey, String> {
    let text = match (
        std::env::var(KEY_ENV).ok().filter(|v| !v.trim().is_empty()),
        std::env::var_os(KEY_FILE_ENV).filter(|v| !v.is_empty()),
    ) {
        (Some(text), _) => text,
        (None, Some(path)) => {
            let path = PathBuf::from(path);
            fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?
        }
        (None, None) => {
            return Err(format!(
                "no signing key: set {KEY_ENV} or {KEY_FILE_ENV}; refusing to publish an unsigned update"
            ));
        }
    };
    let password = std::env::var(KEY_PASSWORD_ENV)
        .ok()
        .filter(|p| !p.is_empty());
    secret_key_from_text(&text, password)
}

pub fn secret_key_from_text(text: &str, password: Option<String>) -> Result<SecretKey, String> {
    let sk_box =
        SecretKeyBox::from_string(text.trim_end()).map_err(|e| format!("secret key: {e}"))?;
    match password {
        Some(pw) => SecretKey::from_box(sk_box, Some(pw)),
        None => SecretKey::from_unencrypted_box(sk_box),
    }
    .map_err(|e| format!("secret key: {e}"))
}

/// `<archive>.sig`를 쓰고 `public`(앱에 들어가는 공개 키 파일)으로 다시 검증한다.
pub fn sign(
    archive: &Path,
    version: &str,
    public: &Path,
    sk: &SecretKey,
) -> Result<PathBuf, String> {
    let data = fs::read(archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    let comment = trusted_comment(version);
    let sig = minisign::sign(
        None,
        sk,
        data.as_slice(),
        Some(&comment),
        Some("busypets update signature"),
    )
    .map_err(|e| format!("sign: {e}"))?
    .into_string();
    let pk_text = fs::read_to_string(public).map_err(|e| format!("{}: {e}", public.display()))?;
    verify(&pk_text, &data, &sig, version).map_err(|e| {
        format!(
            "signature does not verify with {} ({e}); is the secret key the pair of the app's public key?",
            public.display()
        )
    })?;
    let mut out = archive.as_os_str().to_owned();
    out.push(".sig");
    let out = PathBuf::from(out);
    fs::write(&out, sig).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(out)
}

/// 앱과 같은 검증: 공개 키, prehashed Ed25519 서명, trusted comment.
pub fn verify(pk_text: &str, data: &[u8], sig_text: &str, version: &str) -> Result<(), String> {
    let pk = minisign_verify::PublicKey::decode(pk_text.trim()).map_err(|e| e.to_string())?;
    let sig = minisign_verify::Signature::decode(sig_text.trim()).map_err(|e| e.to_string())?;
    pk.verify(data, &sig, false).map_err(|e| e.to_string())?;
    if sig.trusted_comment() != trusted_comment(version) {
        return Err(format!("trusted comment {:?}", sig.trusted_comment()));
    }
    Ok(())
}

/// `latest.json` 본문. `archive`의 `.sig`가 있어야 한다.
pub fn manifest(
    archive: &Path,
    version: &str,
    repo: &str,
    pub_date: &str,
) -> Result<String, String> {
    let mut sig_path = archive.as_os_str().to_owned();
    sig_path.push(".sig");
    let sig_path = PathBuf::from(sig_path);
    let signature =
        fs::read_to_string(&sig_path).map_err(|e| format!("{}: {e}", sig_path.display()))?;
    let name = archive
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("archive name")?;
    let url = format!("https://github.com/{repo}/releases/download/v{version}/{name}");
    let entry = serde_json::json!({ "url": url, "signature": signature });
    let json = serde_json::json!({
        "version": version,
        "notes": format!("https://github.com/{repo}/releases/tag/v{version}"),
        "pub_date": pub_date,
        "platforms": {
            "darwin-aarch64": entry,
            "darwin-x86_64": entry,
        },
    });
    serde_json::to_string_pretty(&json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(dir: &Path) -> (PathBuf, PathBuf) {
        let (s, p) = (dir.join("k.key"), dir.join("k.pub"));
        keygen(&s, &p).unwrap();
        (s, p)
    }

    #[test]
    fn keygen_writes_private_key_600_and_refuses_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let (s, p) = keys(dir.path());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&s).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        assert!(
            fs::read_to_string(&p)
                .unwrap()
                .starts_with("untrusted comment: minisign public key")
        );
        assert!(keygen(&s, &dir.path().join("other.pub")).is_err());
    }

    #[test]
    fn sign_verify_and_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let (s, p) = keys(dir.path());
        let sk = secret_key_from_text(&fs::read_to_string(&s).unwrap(), None).unwrap();
        let archive = dir.path().join(archive_name("1.2.3"));
        fs::write(&archive, b"payload").unwrap();
        let sig = sign(&archive, "1.2.3", &p, &sk).unwrap();
        let sig_text = fs::read_to_string(&sig).unwrap();
        let pk = fs::read_to_string(&p).unwrap();
        verify(&pk, b"payload", &sig_text, "1.2.3").unwrap();
        assert!(verify(&pk, b"payloaX", &sig_text, "1.2.3").is_err());
        assert!(verify(&pk, b"payload", &sig_text, "1.2.4").is_err());

        let json: serde_json::Value = serde_json::from_str(
            &manifest(&archive, "1.2.3", "o/r", "2026-12-17T00:00:00Z").unwrap(),
        )
        .unwrap();
        assert_eq!(json["version"], "1.2.3");
        for key in ["darwin-aarch64", "darwin-x86_64"] {
            assert_eq!(
                json["platforms"][key]["url"],
                "https://github.com/o/r/releases/download/v1.2.3/busypets-1.2.3-macos-universal.app.tar.gz"
            );
            assert_eq!(json["platforms"][key]["signature"], sig_text.as_str());
        }
    }

    #[test]
    fn sign_refuses_a_key_that_is_not_the_apps_pair() {
        let dir = tempfile::tempdir().unwrap();
        let (s, _) = keys(dir.path());
        let other = tempfile::tempdir().unwrap();
        let (_, p2) = keys(other.path());
        let sk = secret_key_from_text(&fs::read_to_string(&s).unwrap(), None).unwrap();
        let archive = dir.path().join("a.tar.gz");
        fs::write(&archive, b"x").unwrap();
        assert!(sign(&archive, "1.0.0", &p2, &sk).is_err());
        assert!(!dir.path().join("a.tar.gz.sig").exists());
    }
}
