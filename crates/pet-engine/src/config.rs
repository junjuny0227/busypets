//! 앱 설정(`config.toml`). 엔진은 `conflict_warnings`, `build_patterns`, `ignore`만 쓰고,
//! 나머지는 화면(계획 4)이 쓴다. 모르는 키는 읽을 때 무시하고, 저장할 때 지우지 않는다.
//! `pet_size`·`text_size`의 모르는 값은 오류로 보지 않고 보통(`medium`)으로 읽는다.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use toml_edit::{Array, DocumentMut, Item, value};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub name_tags: bool,
    /// 이름표 끝에 git 브랜치를 붙인다(`<이름> · <브랜치>`, 2026-12-17 사용자 결정). `name_tags`가 꺼져 있으면
    /// 효과가 없다.
    pub tag_branch: bool,
    pub conflict_warnings: bool,
    /// 승인 대기와 완료를 소리로 알린다(2026-12-22 사용자 결정, 기본 꺼짐).
    pub sounds: bool,
    /// 방해 금지 끝 시각(UNIX epoch 밀리초).
    pub dnd_until_ms: Option<u64>,
    pub pet: String,
    /// None이면 기본 빌드 패턴(스펙 6.3).
    pub build_patterns: Option<Vec<String>>,
    /// None이면 기본 무시 목록. 값이 있으면 기본 목록 대신 쓴다.
    pub ignore: Option<Vec<String>>,
    pub update_check: bool,
    pub onboarded: bool,
    /// 펫 크기(작게·보통·크게 = 픽셀 배율 1·2·3).
    pub pet_size: SizeStep,
    /// 이름표 글자 크기(작게·보통·크게 = 글꼴 배율 1·2·3).
    pub text_size: SizeStep,
}

/// 메뉴의 크기 단계. 픽셀 그림이 흐려지지 않게 정수 배율만 쓴다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SizeStep {
    Small,
    #[default]
    Medium,
    Large,
}

impl SizeStep {
    pub const ALL: [SizeStep; 3] = [SizeStep::Small, SizeStep::Medium, SizeStep::Large];

    /// `config.toml`과 메뉴 id에 쓰는 이름.
    pub fn as_str(self) -> &'static str {
        match self {
            SizeStep::Small => "small",
            SizeStep::Medium => "medium",
            SizeStep::Large => "large",
        }
    }

    /// [`SizeStep::as_str`]의 반대. 모르는 이름은 None.
    pub fn parse(s: &str) -> Option<SizeStep> {
        SizeStep::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// 픽셀 배율(1·2·3).
    pub fn scale(self) -> u32 {
        match self {
            SizeStep::Small => 1,
            SizeStep::Medium => 2,
            SizeStep::Large => 3,
        }
    }
}

impl Serialize for SizeStep {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for SizeStep {
    /// 모르는 이름이나 문자열이 아닌 값은 보통이다(설정 파일 오류로 보지 않는다).
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Name(String),
            Other(serde::de::IgnoredAny),
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Name(s) => SizeStep::parse(&s).unwrap_or_default(),
            Raw::Other(_) => SizeStep::default(),
        })
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            name_tags: true,
            tag_branch: true,
            conflict_warnings: true,
            sounds: false,
            dnd_until_ms: None,
            pet: "slime".to_string(),
            build_patterns: None,
            ignore: None,
            update_check: true,
            onboarded: false,
            pet_size: SizeStep::Medium,
            text_size: SizeStep::Medium,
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
    doc["tag_branch"] = value(cfg.tag_branch);
    doc["conflict_warnings"] = value(cfg.conflict_warnings);
    doc["sounds"] = value(cfg.sounds);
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
    doc["pet_size"] = value(cfg.pet_size.as_str());
    doc["text_size"] = value(cfg.text_size.as_str());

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
