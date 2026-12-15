//! 에이전트 설정 JSON의 `hooks`에 우리 항목을 넣고 빼는 공통 코드.
//!
//! 모양은 Claude·Codex가 같다(Antigravity는 hook 이름 키 아래 다른 모양이라 따로 쓴다):
//! `{"hooks": {"<이벤트>": [{"matcher": "*", "hooks": [{"type": "command", "command": "…"}]}]}}`.
//! 우리 항목은 handler(안쪽 `hooks` 배열의 원소)의 문자열 값에 `HOOK_MARKER`가 든 것이다.
//! 사용자의 다른 hook과 키는 건드리지 않는다.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::HOOK_MARKER;
use crate::connector::AgentError;

/// 백업 파일 접미사(`<파일>.busypets.bak`).
pub const BACKUP_SUFFIX: &str = ".busypets.bak";

/// 이벤트 하나에 넣을 우리 그룹.
#[derive(Clone, Debug, PartialEq)]
pub struct HookGroup {
    pub event: String,
    /// None이면 `matcher` 키를 넣지 않는다.
    pub matcher: Option<String>,
    /// 안쪽 `hooks` 배열에 넣을 handler(예: `{"type":"command","command":"…"}`).
    pub handler: Value,
}

impl HookGroup {
    /// `{"matcher": …, "hooks": [handler]}`.
    pub fn to_value(&self) -> Value {
        let mut g = Map::new();
        if let Some(m) = &self.matcher {
            g.insert("matcher".into(), Value::String(m.clone()));
        }
        g.insert("hooks".into(), Value::Array(vec![self.handler.clone()]));
        Value::Object(g)
    }
}

/// handler의 문자열 값(`command`, `bash` 등) 중 하나에 표식이 들었는가.
pub fn is_ours(handler: &Value) -> bool {
    handler
        .as_object()
        .is_some_and(|m| m.values().any(|v| v.as_str().is_some_and(is_marked)))
}

/// 명령 문자열이 우리 것인가.
pub fn is_marked(command: &str) -> bool {
    command.contains(HOOK_MARKER)
}

fn hooks_obj(root: &Value) -> Option<&Map<String, Value>> {
    root.get("hooks")?.as_object()
}

/// 그룹 안 handler 배열.
fn group_handlers(group: &Value) -> Option<&Vec<Value>> {
    group.get("hooks")?.as_array()
}

/// 어디든 우리 handler가 하나라도 있는가(경로 무관).
pub fn has_ours(root: &Value) -> bool {
    hooks_obj(root).is_some_and(|hooks| {
        hooks.values().filter_map(Value::as_array).any(|groups| {
            groups
                .iter()
                .filter_map(group_handlers)
                .any(|hs| hs.iter().any(is_ours))
        })
    })
}

/// `groups`가 모두 들어 있는가(같은 matcher의 그룹에 같은 handler).
pub fn contains_all(root: &Value, groups: &[HookGroup]) -> bool {
    let Some(hooks) = hooks_obj(root) else {
        return groups.is_empty();
    };
    groups.iter().all(|want| {
        let matcher = want.matcher.as_ref().map(|m| Value::String(m.clone()));
        hooks
            .get(&want.event)
            .and_then(Value::as_array)
            .is_some_and(|have| {
                have.iter().any(|g| {
                    g.get("matcher") == matcher.as_ref()
                        && group_handlers(g).is_some_and(|hs| hs.contains(&want.handler))
                })
            })
    })
}

/// 우리 handler를 모두 지운다. 그 때문에 빈 그룹, 빈 이벤트 배열, 빈 `hooks`가 되면 그것도 지운다.
/// 이벤트마다 처음 지운 그룹의 자리를 돌려준다(같은 자리에 다시 넣어 순서를 지키려고).
fn remove_ours_at(root: &mut Value) -> Result<HashMap<String, usize>, String> {
    let mut removed_at = HashMap::new();
    let Some(root_obj) = root.as_object_mut() else {
        return Err("top level is not a JSON object".into());
    };
    let Some(hooks_v) = root_obj.get_mut("hooks") else {
        return Ok(removed_at);
    };
    let Some(hooks) = hooks_v.as_object_mut() else {
        return Err("`hooks` is not an object".into());
    };
    let mut emptied = Vec::new();
    for (event, groups_v) in hooks.iter_mut() {
        let Some(groups) = groups_v.as_array_mut() else {
            continue;
        };
        let mut first: Option<usize> = None;
        let mut i = 0;
        while i < groups.len() {
            let Some(hs) = groups[i].get_mut("hooks").and_then(Value::as_array_mut) else {
                i += 1;
                continue;
            };
            let before = hs.len();
            hs.retain(|h| !is_ours(h));
            if hs.len() == before {
                i += 1;
                continue;
            }
            first.get_or_insert(i);
            if hs.is_empty() {
                groups.remove(i);
            } else {
                i += 1;
            }
        }
        if let Some(pos) = first {
            removed_at.insert(event.clone(), pos);
            if groups.is_empty() {
                emptied.push(event.clone());
            }
        }
    }
    for event in emptied {
        hooks.remove(&event);
    }
    if hooks.is_empty() && !removed_at.is_empty() {
        root_obj.remove("hooks");
    }
    Ok(removed_at)
}

/// 우리 handler를 모두 지운다(실행 파일 경로와 상관없이).
pub fn remove_ours(root: &mut Value) -> Result<(), String> {
    remove_ours_at(root).map(|_| ())
}

/// 우리 항목을 지우고 `groups`를 넣는다. 우리 항목이 있던 이벤트는 그 자리에, 없던 이벤트는 끝에 넣는다.
/// 이미 같은 항목이 같은 자리에 있었다면 결과는 입력과 같다.
pub fn merge_hooks(root: &mut Value, groups: &[HookGroup]) -> Result<(), String> {
    // 우리 이벤트 값이 배열이 아니면 덮어쓰지 않고 멈춘다.
    if let Some(hooks) = root.get("hooks") {
        let Some(hooks) = hooks.as_object() else {
            return Err("`hooks` is not an object".into());
        };
        for g in groups {
            if hooks.get(&g.event).is_some_and(|v| !v.is_array()) {
                return Err(format!("`hooks.{}` is not an array", g.event));
            }
        }
    }
    let removed_at = remove_ours_at(root)?;
    let root_obj = root
        .as_object_mut()
        .ok_or("top level is not a JSON object")?;
    if groups.is_empty() {
        return Ok(());
    }
    let hooks = root_obj
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("`hooks` is not an object")?;
    let mut inserted: HashMap<&str, usize> = HashMap::new();
    for g in groups {
        let arr = hooks
            .entry(g.event.clone())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| format!("`hooks.{}` is not an array", g.event))?;
        let done = inserted.get(g.event.as_str()).copied().unwrap_or(0);
        let pos = match removed_at.get(&g.event) {
            Some(&p) => (p + done).min(arr.len()),
            None => arr.len(),
        };
        arr.insert(pos, g.to_value());
        inserted.insert(g.event.as_str(), done + 1);
    }
    Ok(())
}

/// 설정 파일을 읽는다. 없으면 None. 비어 있으면 `{}`로 본다.
pub fn read_config(path: &Path) -> Result<Option<(Vec<u8>, Value)>, AgentError> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(AgentError::io(path, e)),
    };
    let text = std::str::from_utf8(&bytes).map_err(|e| AgentError::invalid(path, e.to_string()))?;
    let value = if text.trim().is_empty() {
        Value::Object(Map::new())
    } else {
        serde_json::from_str(text).map_err(|e| AgentError::invalid(path, e.to_string()))?
    };
    Ok(Some((bytes, value)))
}

/// `<파일>.busypets.bak` 경로.
pub fn backup_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(BACKUP_SUFFIX);
    PathBuf::from(s)
}

/// `after`가 `before`와 다를 때만 쓴다. 쓰기 전에 원본(있으면)을 `<파일>.busypets.bak`으로 백업한다
/// (백업이 이미 있으면 그대로 둔다).
/// 썼으면 true.
pub fn write_if_changed(
    path: &Path,
    original: Option<&[u8]>,
    before: &Value,
    after: &Value,
) -> Result<bool, AgentError> {
    if after == before {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AgentError::io(parent, e))?;
    }
    if let Some(bytes) = original {
        // 백업은 처음 한 번만 만든다. 이미 있으면 그것이 busypets가 처음 고치기 전의 사용자 원본이므로
        // 덮어쓰지 않는다(다시 설치하면 원본에 이미 우리 항목이 들어 있어 사용자 원본을 잃는다).
        let bak = backup_path(path);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&bak)
        {
            // 쓰다 실패하면 반쪽 백업이 다음 설치를 막지 않게 지운다.
            Ok(mut f) => f.write_all(bytes).map_err(|e| {
                let _ = fs::remove_file(&bak);
                AgentError::io(&bak, e)
            })?,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(AgentError::io(&bak, e)),
        }
    }
    let mut text = serde_json::to_string_pretty(after)
        .map_err(|e| AgentError::invalid(path, e.to_string()))?;
    text.push('\n');
    // symlink(dotfiles 관리)는 링크를 지키고 대상 파일을 바꾼다.
    let target = if original.is_some() {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    let mut tmp = target.as_os_str().to_os_string();
    tmp.push(".busypets.tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, text).map_err(|e| AgentError::io(&tmp, e))?;
    if let Ok(meta) = fs::metadata(&target) {
        let _ = fs::set_permissions(&tmp, meta.permissions());
    }
    fs::rename(&tmp, &target).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        AgentError::io(&target, e)
    })?;
    Ok(true)
}

/// 파일에 `groups`를 병합한다(없으면 만든다). 이미 같으면 파일을 바꾸지 않는다.
pub fn install_groups(path: &Path, groups: &[HookGroup]) -> Result<(), AgentError> {
    let (original, before) = match read_config(path)? {
        Some((b, v)) => (Some(b), v),
        None => (None, Value::Object(Map::new())),
    };
    let mut after = before.clone();
    merge_hooks(&mut after, groups).map_err(|r| AgentError::invalid(path, r))?;
    write_if_changed(path, original.as_deref(), &before, &after)?;
    Ok(())
}

/// 파일에서 우리 항목만 지운다. 파일이 없거나 지울 것이 없으면 아무것도 하지 않는다.
pub fn uninstall_groups(path: &Path) -> Result<(), AgentError> {
    let Some((original, before)) = read_config(path)? else {
        return Ok(());
    };
    let mut after = before.clone();
    remove_ours(&mut after).map_err(|r| AgentError::invalid(path, r))?;
    write_if_changed(path, Some(&original), &before, &after)?;
    Ok(())
}

/// 파일에 우리 항목이 하나라도 있는가. 못 읽으면 false.
pub fn file_has_ours(path: &Path) -> bool {
    matches!(read_config(path), Ok(Some((_, v))) if has_ours(&v))
}

/// 파일에 `groups`가 모두 있는가. 못 읽으면 false.
pub fn file_contains_all(path: &Path, groups: &[HookGroup]) -> bool {
    matches!(read_config(path), Ok(Some((_, v))) if contains_all(&v, groups))
}
