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

/// 파일이 없거나 TOML이 틀리면 기본값.
pub fn load_config(path: &Path) -> AppConfig {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

/// 기존 파일의 모르는 키와 주석을 남기고 우리 키만 고쳐 쓴다. 기존 파일이 틀린 TOML이면 새로 쓴다.
pub fn save_config(path: &Path, cfg: &AppConfig) -> io::Result<()> {
    let mut doc = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.parse::<DocumentMut>().ok())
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
