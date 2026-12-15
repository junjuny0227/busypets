//! 이름표와 화면용 요약(스펙 5.2, 8-9). 화면은 `Snapshot`만 받아 그린다.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::event::SessionKey;
use crate::session::SessionInfo;
use crate::warning::ConflictView;

/// 이름표 구분자(U+203A, 양옆 공백).
pub const TAG_SEPARATOR: &str = " \u{203A} ";

/// 세션이 일하는 폴더의 레포 정보.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoLabel {
    /// git common dir. git이 아니면 None.
    pub repo_id: Option<String>,
    pub repo_name: String,
    /// None이면 detached HEAD.
    pub branch: Option<String>,
    pub folder_name: String,
}

/// 세션마다 이름표를 정한다.
/// - git이 아닌 폴더: 폴더 이름
/// - 레포에 세션이 하나: 레포 이름
/// - 레포에 세션이 둘 이상: `레포 › 브랜치`(detached면 `(detached)`)
/// - 그중 같은 브랜치가 둘 이상: 끝에 ` (에이전트 id)`
pub fn name_tags(items: &[(SessionKey, RepoLabel)]) -> HashMap<SessionKey, String> {
    let mut per_repo: BTreeMap<&str, usize> = BTreeMap::new();
    let mut per_branch: BTreeMap<(&str, Option<&str>), usize> = BTreeMap::new();
    for (_, label) in items {
        if let Some(repo) = label.repo_id.as_deref() {
            *per_repo.entry(repo).or_default() += 1;
            *per_branch
                .entry((repo, label.branch.as_deref()))
                .or_default() += 1;
        }
    }
    items
        .iter()
        .map(|(key, label)| {
            let tag = match label.repo_id.as_deref() {
                None => label.folder_name.clone(),
                Some(repo) if per_repo[repo] <= 1 => label.repo_name.clone(),
                Some(repo) => {
                    let branch = label.branch.as_deref().unwrap_or("(detached)");
                    let mut tag = format!("{}{TAG_SEPARATOR}{branch}", label.repo_name);
                    if per_branch[&(repo, label.branch.as_deref())] > 1 {
                        tag.push_str(&format!(" ({})", key.agent.as_str()));
                    }
                    tag
                }
            };
            (key.clone(), tag)
        })
        .collect()
}

/// 화면에 그릴 세션 하나.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionView {
    pub info: SessionInfo,
    pub tag: String,
    pub repo: Option<String>,
    pub branch: Option<String>,
}

/// 엔진이 화면에 넘기는 전체 상태.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub sessions: Vec<SessionView>,
    pub conflicts: Vec<ConflictView>,
}
