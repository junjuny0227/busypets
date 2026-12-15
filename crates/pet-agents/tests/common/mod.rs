//! fixture 도우미. 샘플 파일은 계획 1 hooklog 기록 한 줄 전체다(결과 문서 "꼭 반영할 것" 10).
//! hook stdin은 `.input`, 이벤트 인자는 `argv`의 `--event`, 환경 변수는 `env`, 부모 pid는 `ppid`에 있다.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pet_ipc::{FORWARDED_ENV, HookRequest};
use serde_json::Value;

/// `tests/fixtures/<agent>/<name>` 경로.
pub fn fixture_path(agent: &str, name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(agent)
        .join(name)
}

/// 샘플 파일 전체(hooklog 기록)를 읽는다.
pub fn read_record(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn arg_value(argv: &Value, flag: &str) -> Option<String> {
    let args = argv.as_array()?;
    let i = args.iter().position(|a| a.as_str() == Some(flag))?;
    args.get(i + 1)?.as_str().map(str::to_owned)
}

/// 샘플 기록을 앱이 받는 `HookRequest`로 바꾼다.
pub fn fixture_request(path: &Path) -> HookRequest {
    request_from_record(&read_record(path))
}

/// 이미 읽은(필요하면 고친) 기록으로 `HookRequest`를 만든다.
pub fn request_from_record(rec: &Value) -> HookRequest {
    let agent = rec
        .get("agent")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| arg_value(&rec["argv"], "--agent"))
        .unwrap_or_default();
    let env: BTreeMap<String, String> = rec
        .get("env")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter(|(k, _)| FORWARDED_ENV.contains(&k.as_str()))
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
                .collect()
        })
        .unwrap_or_default();
    HookRequest {
        agent,
        event: arg_value(&rec["argv"], "--event"),
        ppid: rec
            .get("ppid")
            .and_then(Value::as_u64)
            .and_then(|p| u32::try_from(p).ok()),
        env,
        payload: rec.get("input").cloned().unwrap_or(Value::Null),
    }
}

/// 샘플의 `parent_cmd`(에이전트 명령줄). `interactive` 테스트의 `parent_args`로 쓴다.
/// 샘플은 셸 없이 잰 값이라 에이전트의 것이다(실제 hook에서는 셸, Task 13 "에이전트 pid").
pub fn parent_cmd(path: &Path) -> Option<String> {
    read_record(path)
        .get("parent_cmd")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// 폴더 안의 모든 `.json` fixture(이름순).
pub fn all_fixtures(agent: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(agent);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
}

/// 파일 이름의 첫 마디(`PreToolUse.subagent.json` → `PreToolUse`).
pub fn event_of(path: &Path) -> String {
    let name = path.file_name().unwrap().to_str().unwrap();
    name.split('.').next().unwrap().to_owned()
}
