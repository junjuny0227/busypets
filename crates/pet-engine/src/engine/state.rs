//! 엔진의 `state` 잠금 안에 있는 모든 것: 세션, Touch, 충돌, 경고 기록과 그 정리.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use pet_core::conflict::{Conflict, IgnoreRules, Touch, detect, levels_by_session};
use pet_core::event::{CommonEvent, SessionKey, ToolInfo};
use pet_core::session::{SessionInfo, Tracker};
use pet_core::view::{RepoLabel, SessionView, Snapshot, name_tags};
use pet_core::warning::{ConflictView, WarnPolicy};
use pet_git::RepoInfo;

use super::procs::ProcInfo;
use crate::config::AppConfig;
use crate::touches::TouchStore;

pub(super) type PairFile = (SessionKey, SessionKey, String);

/// Touch 하나의 자리: (세션, worktree, 파일, 함수). `TouchStore`가 이 자리마다 하나만 둔다.
pub(super) type TouchId = (SessionKey, PathBuf, String, Option<String>);

pub(super) fn touch_id(t: &Touch) -> TouchId {
    (
        t.key.clone(),
        t.worktree.clone(),
        t.file.clone(),
        t.function.clone(),
    )
}

/// 생존 확인 중인 에이전트 프로세스(snapshot 키마다).
#[derive(Clone, Copy, Debug)]
pub(super) struct Track {
    pub(super) pid: u32,
    /// 시작 시각. 처음 확인할 때 정한다(감시가 찾은 세션은 처음부터 안다).
    pub(super) start: Option<u64>,
    pub(super) misses: u8,
}

pub(super) fn ignore_rules(app: &AppConfig) -> IgnoreRules {
    match &app.ignore {
        Some(globs) => IgnoreRules {
            globs: globs.clone(),
        },
        None => IgnoreRules::default(),
    }
}

/// `state` 잠금 안의 모든 것.
pub(super) struct State {
    pub(super) app: AppConfig,
    pub(super) ignore: IgnoreRules,
    pub(super) tracker: Tracker,
    pub(super) stale_ms: u64,
    pub(super) touches: TouchStore,
    pub(super) policy: WarnPolicy,
    /// merge-tree가 확인한 (a, b, 파일). 지금 겹친 파일만 남긴다.
    pub(super) confirmed: HashSet<PairFile>,
    pub(super) conflicts: Vec<Conflict>,
    /// 이벤트 키 → 에이전트 pid(처음 한 번 정한다).
    pub(super) agent_pid: HashMap<SessionKey, u32>,
    /// 이벤트 키 → `interactive()` 결과(처음 한 번 부른다. 모르면 None을 기억).
    pub(super) interactive: HashMap<SessionKey, Option<bool>>,
    /// pid → `proc_info` 결과.
    pub(super) procs: HashMap<u32, Option<ProcInfo>>,
    /// Tracker가 다른 세션으로 보낸 이벤트 키(Copilot `call_…`, `/clear` 새 키) → snapshot 키.
    pub(super) aliases: HashMap<SessionKey, SessionKey>,
    /// snapshot 키 → 세션 폴더의 레포 정보.
    pub(super) session_repo: HashMap<SessionKey, Option<RepoInfo>>,
    /// 마지막으로 본 cwd별 레포 정보(수정 직전 경로는 git을 부르지 않으므로 이것을 쓴다).
    pub(super) cwd_repo: HashMap<PathBuf, RepoInfo>,
    /// 끝 이벤트에 도구 정보가 없을 때 쓸 열린 수정 도구.
    pub(super) pending_edit: HashMap<SessionKey, ToolInfo>,
    /// 머지 확인이 느린 레포(`repo_id`). 앱을 다시 켜면 비어 있다.
    pub(super) slow_repos: HashSet<String>,
    /// 마지막 재계산 뒤 수정이 끝난 레포.
    pub(super) edited_repos: HashSet<String>,
    /// Touch 자리 → 그 수정을 기록했을 때 worktree의 HEAD 커밋.
    /// 파일이 HEAD와 같아졌을 때 HEAD가 그대로면 되돌린 것이고, 바뀌었으면 커밋한 것이다.
    pub(super) edit_heads: HashMap<TouchId, Option<String>>,
    /// snapshot 키 → 생존 확인 중인 에이전트 프로세스(`with_alive`가 있을 때만).
    pub(super) track: HashMap<SessionKey, Track>,
}

impl State {
    /// Tracker에 넣고 이벤트가 들어간 세션의 snapshot 키(Tracker가 보낸 키)를 돌려준다.
    /// 버려졌으면 None. 이벤트 키와 다른 키로 갔으면(Copilot `call_…`, `/clear` 새 키) 별칭으로 기억한다.
    pub(super) fn apply(&mut self, ev: &CommonEvent) -> Option<SessionKey> {
        let routed = self.tracker.apply(ev)?;
        if routed != ev.key {
            self.aliases.insert(ev.key.clone(), routed.clone());
        }
        Some(routed)
    }

    /// 이 이벤트의 세션에 경고할 수 있으면 (수정하는 세션, 레포 정보 캐시, 무시 규칙).
    /// 이벤트가 갈 세션(별칭이면 그 세션)이 아직 반영되지 않았으면(앞선 이벤트가 큐에 있음)
    /// 누가 수정하는지 확실하지 않으므로 None. 헤드리스이거나 경고를 껐어도 None. 캐시만 본다.
    pub(super) fn warn_context(
        &self,
        ev: &CommonEvent,
    ) -> Option<(SessionKey, Option<RepoInfo>, IgnoreRules)> {
        let editor = self.canonical(&ev.key);
        if !self.is_live(&editor)
            || self.is_headless(&ev.key, Some(&editor))
            || !self.app.conflict_warnings
        {
            return None;
        }
        let repo = self
            .cwd_repo
            .get(&ev.cwd)
            .cloned()
            .or_else(|| self.session_repo.get(&editor).cloned().flatten());
        Some((editor, repo, self.ignore.clone()))
    }

    pub(super) fn is_live(&self, key: &SessionKey) -> bool {
        self.tracker.sessions().iter().any(|s| &s.key == key)
    }

    /// 지금 Touch가 있는 파일의 모든 세션 worktree 절대 경로(tree-sitter 캐시에 남길 것).
    pub(super) fn touched_paths(&self) -> HashSet<PathBuf> {
        let worktrees = self.worktrees_by_repo();
        let mut keep = HashSet::new();
        for t in self.touches.all() {
            keep.insert(t.worktree.join(&t.file));
            for root in worktrees.get(&t.repo_id).into_iter().flatten() {
                keep.insert(root.join(&t.file));
            }
        }
        keep
    }

    pub(super) fn canonical(&self, key: &SessionKey) -> SessionKey {
        self.aliases
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.clone())
    }

    pub(super) fn known_interactive(&self, key: &SessionKey) -> Option<Option<bool>> {
        self.interactive
            .get(key)
            .or_else(|| self.aliases.get(key).and_then(|c| self.interactive.get(c)))
            .copied()
    }

    pub(super) fn is_headless(&self, key: &SessionKey, canonical: Option<&SessionKey>) -> bool {
        let off = |k: &SessionKey| self.interactive.get(k) == Some(&Some(false));
        off(key) || canonical.is_some_and(off)
    }

    /// 끝난 세션의 Touch와 기록을 지운다.
    pub(super) fn prune(&mut self) {
        let live: HashSet<SessionKey> =
            self.tracker.sessions().into_iter().map(|s| s.key).collect();
        self.touches.retain_sessions(|k| live.contains(k));
        self.aliases.retain(|_, t| live.contains(t));
        let aliases = &self.aliases;
        let known = |k: &SessionKey| live.contains(k) || aliases.contains_key(k);
        self.agent_pid.retain(|k, _| known(k));
        self.interactive.retain(|k, _| known(k));
        self.session_repo.retain(|k, _| live.contains(k));
        self.pending_edit.retain(|k, _| live.contains(k));
        self.track.retain(|k, _| live.contains(k));
        self.policy.retain_sessions(|k| live.contains(k));
        let pids: HashSet<u32> = self.agent_pid.values().copied().collect();
        self.procs.retain(|p, _| pids.contains(p));
        self.prune_edit_heads();
    }

    /// Touch가 없는 자리의 HEAD 기록을 지운다.
    pub(super) fn prune_edit_heads(&mut self) {
        let alive: HashSet<TouchId> = self.touches.all().iter().map(touch_id).collect();
        self.edit_heads.retain(|k, _| alive.contains(k));
    }

    /// 지금 Touch로 충돌을 다시 계산한다(git 없음). 확인된 3단계는 아직 겹친 파일만 남긴다.
    pub(super) fn refresh_conflicts(&mut self) {
        let conflicts = detect(self.touches.all(), &self.ignore, &self.confirmed);
        self.confirmed.retain(|(a, b, f)| {
            conflicts
                .iter()
                .any(|c| &c.a == a && &c.b == b && &c.file == f)
        });
        self.tracker
            .set_conflict_levels(&levels_by_session(&conflicts));
        self.conflicts = conflicts;
    }

    fn label(&self, info: &SessionInfo) -> RepoLabel {
        let repo = self.session_repo.get(&info.key).cloned().flatten();
        let folder_name = info
            .cwd
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| info.cwd.display().to_string());
        match repo {
            Some(r) => RepoLabel {
                repo_id: Some(r.repo_id),
                repo_name: r.repo_name,
                branch: r.branch,
                folder_name,
            },
            None => RepoLabel {
                repo_id: None,
                repo_name: folder_name.clone(),
                branch: None,
                folder_name,
            },
        }
    }

    /// 이름표. 보이는 세션끼리 비교하고, 숨은 세션은 혼자 있는 것처럼 정한다.
    pub(super) fn tags(&self, infos: &[SessionInfo]) -> HashMap<SessionKey, String> {
        let visible: Vec<(SessionKey, RepoLabel)> = infos
            .iter()
            .filter(|i| i.visible)
            .map(|i| (i.key.clone(), self.label(i)))
            .collect();
        let mut tags = name_tags(&visible);
        for i in infos.iter().filter(|i| !i.visible) {
            tags.extend(name_tags(&[(i.key.clone(), self.label(i))]));
        }
        tags
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        let infos = self.tracker.sessions();
        let tags = self.tags(&infos);
        let sessions = infos
            .into_iter()
            .map(|info| {
                let repo = self.session_repo.get(&info.key).cloned().flatten();
                SessionView {
                    tag: tags.get(&info.key).cloned().unwrap_or_default(),
                    repo: repo.as_ref().map(|r| r.repo_name.clone()),
                    branch: repo.and_then(|r| r.branch),
                    info,
                }
            })
            .collect();
        let conflicts = self
            .conflicts
            .iter()
            .map(|c| ConflictView {
                a: c.a.clone(),
                b: c.b.clone(),
                file: c.file.clone(),
                function: c.function.clone(),
                level: c.level,
                warned_at_ms: self.policy.last_warned(&c.a, &c.b, &c.file),
            })
            .collect();
        Snapshot {
            sessions,
            conflicts,
        }
    }

    /// 레포별 세션 worktree 루트.
    pub(super) fn worktrees_by_repo(&self) -> HashMap<String, BTreeSet<PathBuf>> {
        let mut map: HashMap<String, BTreeSet<PathBuf>> = HashMap::new();
        for r in self.session_repo.values().flatten() {
            map.entry(r.repo_id.clone())
                .or_default()
                .insert(r.root.clone());
        }
        map
    }
}
