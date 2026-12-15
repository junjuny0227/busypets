//! 셸 명령이 빌드나 테스트인지 가린다(스펙 6.3 Building).

use std::sync::LazyLock;

use regex::Regex;

/// 스펙 6.3의 기본 빌드·테스트 패턴.
pub const DEFAULT_BUILD_PATTERNS: [&str; 9] = [
    r"cargo (build|test|check|clippy)",
    r"(npm|pnpm|yarn|bun) (run )?(build|test)",
    r"make",
    r"go (build|test)",
    r"pytest",
    r"gradle",
    r"mvn",
    r"xcodebuild",
    r"swift (build|test)",
];

/// 명령을 나누는 구분자: `&&`, `||`, `;`, `|`, 줄바꿈.
static SEPARATORS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&&|\|\||;|\||\n").expect("valid separator regex"));

/// 부분 명령 앞의 `VAR=값` 하나(뒤 공백 포함).
static ENV_ASSIGN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=\S*\s+").expect("valid env regex"));

/// 빌드 명령 정규식 목록. 각 패턴은 부분 명령의 시작에서 단어 단위로만 맞는다.
#[derive(Clone, Debug)]
pub struct BuildPatterns {
    patterns: Vec<Regex>,
}

impl BuildPatterns {
    pub fn from_strings(patterns: &[String]) -> Result<Self, regex::Error> {
        Self::compile(patterns.iter().map(String::as_str))
    }

    fn compile<'a>(patterns: impl IntoIterator<Item = &'a str>) -> Result<Self, regex::Error> {
        // 시작에 고정하고 뒤가 공백이나 끝이어야 맞는다(`makefile`, `cargo buildx`는 아님).
        let patterns = patterns
            .into_iter()
            .map(|p| Regex::new(&format!(r"^(?:{p})(?:\s|$)")))
            .collect::<Result<_, _>>()?;
        Ok(Self { patterns })
    }

    pub fn is_build(&self, command: &str) -> bool {
        SEPARATORS.split(command).any(|segment| {
            let mut s = segment.trim_start();
            while let Some(m) = ENV_ASSIGN.find(s) {
                s = &s[m.end()..];
            }
            let s = s.trim_end();
            !s.is_empty() && self.patterns.iter().any(|p| p.is_match(s))
        })
    }
}

impl Default for BuildPatterns {
    fn default() -> Self {
        Self::compile(DEFAULT_BUILD_PATTERNS).expect("default build patterns are valid")
    }
}
