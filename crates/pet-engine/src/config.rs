//! 앱 설정(`config.toml`). 엔진은 `conflict_warnings`, `build_patterns`, `ignore`만 쓰고,
//! 나머지는 화면(계획 4)이 쓴다. 모르는 키는 읽을 때 무시하고, 저장할 때 지우지 않는다.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use toml_edit::{Array, DocumentMut, Item, value};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub name_tags: bool,
    pub conflict_warnings: bool,
    /// 방해 금지 끝 시각(UNIX epoch 밀리초).
    pub dnd_until_ms: Option<u64>,
    pub pet: String,
    /// None이면 기본 빌드 패턴(스펙 6.3).
    pub build_patterns: Option<Vec<String>>,
    /// None이면 기본 무시 목록. 값이 있으면 기본 목록 대신 쓴다.
    pub ignore: Option<Vec<String>>,
    pub update_check: bool,
    pub onboarded: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            name_tags: true,
            conflict_warnings: true,
            dnd_until_ms: None,
            pet: "slime".to_string(),
            build_patterns: None,
            ignore: None,
            update_check: true,
            onboarded: false,
        }
    }
}

/// `config.toml`을 읽지 못한 까닭.
#[derive(Debug)]
pub enum ConfigError {
    /// 파일을 읽지 못했다(권한 등. 파일이 없는 것은 오류가 아니다).
    Io(io::Error),
    NotUtf8,
    /// TOML 문법이나 값 형식이 틀렸다.
    Invalid(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "{e}"),
            ConfigError::NotUtf8 => f.write_str("not UTF-8"),
            ConfigError::Invalid(e) => write!(f, "invalid config: {e}"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// 파일이 없으면 기본값, 읽지 못하는 파일(틀린 TOML, 틀린 값 형식, UTF-8 아님, 권한 등)이면 오류.
pub fn try_load_config(path: &Path) -> Result<AppConfig, ConfigError> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(AppConfig::default()),
        Err(e) => return Err(ConfigError::Io(e)),
    };
    let text = std::str::from_utf8(&bytes).map_err(|_| ConfigError::NotUtf8)?;
    toml::from_str(text).map_err(|e| ConfigError::Invalid(e.message().to_string()))
}

/// 파일이 없거나 TOML이 틀리면 기본값.
pub fn load_config(path: &Path) -> AppConfig {
    try_load_config(path).unwrap_or_default()
}

/// 기존 파일의 모르는 키와 주석을 남기고 우리 키만 고쳐 쓴다.
///
/// 기존 파일을 `load_config`가 읽지 못하면(틀린 TOML, 틀린 값 형식, UTF-8 아님) 덮어쓰기 전에
/// 원본을 `config.toml.broken`(이미 있으면 `.broken.1`, `.broken.2` …)으로 복사해 둔다.
/// 백업을 만들지 못하거나 기존 파일을 읽지 못하면(권한 등) 쓰지 않고 오류를 돌려준다.
pub fn save_config(path: &Path, cfg: &AppConfig) -> io::Result<()> {
    let existing = match std::fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let text = existing
        .as_deref()
        .and_then(|b| std::str::from_utf8(b).ok());
    let readable = text.is_some_and(|t| toml::from_str::<AppConfig>(t).is_ok());
    if let Some(bytes) = &existing
        && !readable
    {
        backup_broken(path, bytes)?;
    }
    // 형식만 틀린 TOML이면 주석과 모르는 키는 살린다. 문법이 틀리면 새 문서로 쓴다.
    let mut doc = text
        .and_then(|t| t.parse::<DocumentMut>().ok())
        .unwrap_or_default();
    doc["name_tags"] = value(cfg.name_tags);
    doc["conflict_warnings"] = value(cfg.conflict_warnings);
    match cfg.dnd_until_ms {
        // TOML 정수는 i64다. 넘치는 값은 가장 큰 값으로 둔다.
        Some(ms) => doc["dnd_until_ms"] = value(i64::try_from(ms).unwrap_or(i64::MAX)),
        None => {
            doc.remove("dnd_until_ms");
        }
    }
    doc["pet"] = value(cfg.pet.as_str());
    set_list(&mut doc, "build_patterns", cfg.build_patterns.as_deref());
    set_list(&mut doc, "ignore", cfg.ignore.as_deref());
    doc["update_check"] = value(cfg.update_check);
    doc["onboarded"] = value(cfg.onboarded);

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // 쓰다 끊겨도 기존 파일이 깨지지 않게 임시 파일에 쓰고 바꾼다.
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, doc.to_string())?;
    std::fs::rename(&tmp, path)
}

/// 깨진 설정 원본을 아직 없는 이름으로 남긴다(기존 백업은 덮어쓰지 않는다).
fn backup_broken(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let base = format!("{}.broken", path.display());
    for n in 0..1_000u32 {
        let name = if n == 0 {
            base.clone()
        } else {
            format!("{base}.{n}")
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&name)
        {
            Ok(mut f) => {
                use std::io::Write;
                return f.write_all(bytes).and_then(|_| f.sync_all());
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "too many config.toml.broken backups",
    ))
}

fn set_list(doc: &mut DocumentMut, key: &str, list: Option<&[String]>) {
    match list {
        Some(items) => {
            let mut arr = Array::new();
            for s in items {
                arr.push(s.as_str());
            }
            doc[key] = Item::Value(arr.into());
        }
        None => {
            doc.remove(key);
        }
    }
}
