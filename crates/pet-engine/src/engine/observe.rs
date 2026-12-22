//! 이벤트 반영(이벤트 큐에서): 세션 열림, 레포 정보, 수정 범위 기록.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use pet_agents::Connector;
use pet_core::conflict::{IgnoreRules, Touch};
use pet_core::event::{CommonEvent, EventKind, SessionKey, ToolInfo, ToolKind};
use pet_git::{
    RepoInfo, function_spans, head_commit, innermost_function, locate_lines, relative_path,
};
use pet_ipc::HookRequest;

use super::state::{Track, touch_id};
use super::{Engine, lock};
use crate::opened::{OPEN_SOURCE, Opened, is_app_data_dir};
use crate::touches::FileFunctions;

/// cwd별 레포 정보를 다시 조회하는 간격(`pet_git::RepoCache`와 같다).
const REPO_CACHE_MS: u64 = 5_000;

impl Engine {
    /// 감시가 찾은 세션을 Tracker에 넣는다(이벤트 큐에서). 같은 키의 펫이 이미 있으면 두지 않고, 그 펫의
    /// 생존 확인이 아직 없으면(hook이 먼저 와 Codex 데몬 pid만 안다) 감시가 찾은 pid로 본다. 같은 에이전트
    /// 프로세스(pid와 시작 시각)를 보는 펫이 이미 있으면 새 키를 그 펫에 이어 붙인다(Codex `/new`·`/resume`).
    pub(super) fn apply_open(&self, o: Opened, now_ms: u64) {
        let ev = CommonEvent {
            key: o.key.clone(),
            at_ms: now_ms,
            cwd: o.cwd.clone(),
            ppid: Some(o.pid),
            interactive: Some(true),
            from_subagent: false,
            creates_session: true,
            kind: EventKind::SessionStart {
                source: Some(OPEN_SOURCE.to_string()),
            },
        };
        {
            let mut st = lock(&self.state);
            let canonical = st.canonical(&o.key);
            if st.is_live(&canonical) {
                if self.alive.is_some() && !st.track.contains_key(&canonical) {
                    st.agent_pid.insert(o.key.clone(), o.pid);
                    st.track.insert(
                        canonical,
                        Track {
                            pid: o.pid,
                            start: Some(o.start_us),
                            misses: 0,
                        },
                    );
                }
                return;
            }
            let same_process = st
                .track
                .iter()
                .filter(|(k, t)| {
                    k.agent == o.key.agent && t.pid == o.pid && t.start == Some(o.start_us)
                })
                .map(|(k, _)| k.clone())
                .find(|k| st.is_live(k));
            if let Some(target) = same_process
                && st.tracker.rekey(&o.key, &target)
            {
                st.aliases.insert(o.key.clone(), target);
                st.agent_pid.insert(o.key.clone(), o.pid);
                st.interactive.insert(o.key.clone(), Some(true));
                return;
            }
            // hook이 같은 키로 오면 이 pid(Codex는 데몬이 아니라 TUI)를 쓴다.
            st.agent_pid.insert(o.key.clone(), o.pid);
            st.interactive.insert(o.key.clone(), Some(true));
        }
        let repo = self.repo_lookup(&o.cwd, now_ms);
        let canonical = {
            let mut st = lock(&self.state);
            let canonical = st.apply(&ev);
            if let Some(k) = &canonical {
                st.session_repo.insert(k.clone(), repo.clone());
                if self.alive.is_some() && k == &o.key {
                    st.track.insert(
                        k.clone(),
                        Track {
                            pid: o.pid,
                            start: Some(o.start_us),
                            misses: 0,
                        },
                    );
                }
            }
            if let Some(r) = &repo {
                st.cwd_repo.insert(o.cwd.clone(), r.clone());
            }
            st.prune();
            st.refresh_conflicts();
            canonical
        };
        if let Some(k) = canonical {
            self.note_window(&k, None, Some(o.pid));
        }
    }

    /// 어느 세션도 Touch로 가리키지 않는 파일의 tree-sitter 결과(파일 내용 포함)를 버린다.
    pub(super) fn prune_functions(&self) {
        let keep = lock(&self.state).touched_paths();
        lock(&self.functions).retain(|p| keep.contains(p));
    }

    /// cwd의 레포 정보. 5초 캐시이고, git은 캐시 잠금 밖에서 실행한다(같은 cwd를 겹쳐 조회할 수는 있다).
    pub(super) fn repo_lookup(&self, cwd: &Path, now_ms: u64) -> Option<RepoInfo> {
        if let Some((at, info)) = lock(&self.repos).get(cwd)
            && now_ms.saturating_sub(*at) < REPO_CACHE_MS
        {
            return info.clone();
        }
        let info = (self.repo_info)(cwd);
        let mut repos = lock(&self.repos);
        // 오래된 항목은 버린다(오래 도는 앱에서 cwd가 쌓이지 않게).
        repos.retain(|_, (at, _)| now_ms.saturating_sub(*at) < REPO_CACHE_MS);
        repos.insert(cwd.to_path_buf(), (now_ms, info.clone()));
        info
    }

    /// 이미 답한 수정 직전 요청을 Tracker에 반영한다(이벤트 큐에서, 앞선 이벤트 뒤에).
    pub(super) fn apply_pre_edit(&self, ev: &CommonEvent) {
        let mut st = lock(&self.state);
        let routed = st.apply(ev);
        if let (Some(k), EventKind::ToolStart(t)) = (routed, &ev.kind)
            && t.kind == ToolKind::Edit
        {
            st.pending_edit.insert(k, t.clone());
        }
    }

    /// 수정 직전이 아닌 요청(이벤트 큐에서): 헤드리스 판별, 레포 정보, Tracker, 수정이 끝났으면 Touch.
    /// `ev.ppid`는 큐에 넣기 전에 정했다.
    pub(super) fn observe(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        mut ev: CommonEvent,
        pid: Option<u32>,
        now_ms: u64,
    ) {
        // 앱 데이터 폴더에서 온 세션은 다른 앱이 뒤에서 띄운 실행이다(헤드리스로 숨긴다).
        let background = is_app_data_dir(&ev.cwd);
        // 감시가 찾아 기다리게 둔 세션이면 hook이 왔으니 기다리지 않고 띄운다.
        let held = match (&self.opener, background) {
            (Some(w), false) => lock(w).take_held(&ev.key, pid),
            _ => None,
        };
        if let Some(o) = held {
            self.apply_open(o, now_ms);
        }
        let known = lock(&self.state).known_interactive(&ev.key);
        ev.interactive = match known {
            Some(v) => v,
            None => {
                let args = pid.and_then(|p| self.proc(p)).map(|i| i.args);
                let v = if background {
                    Some(false)
                } else {
                    conn.interactive(req, args.as_deref())
                };
                lock(&self.state).interactive.insert(ev.key.clone(), v);
                v
            }
        };

        // git은 어떤 잠금도 잡지 않은 채.
        let repo = self.repo_lookup(&ev.cwd, now_ms);

        let (canonical, headless, edit, ignore, own_warm, worktrees) = {
            let mut st = lock(&self.state);
            let canonical = st.apply(&ev);
            // 큐에서 기다리는 동안 앞 이벤트의 `prune`이 아직 없는 세션의 pid를 지웠을 수 있다.
            if let (Some(_), Some(p)) = (&canonical, pid) {
                st.agent_pid.entry(ev.key.clone()).or_insert(p);
            }
            if let Some(k) = &canonical {
                st.session_repo.insert(k.clone(), repo.clone());
            }
            if let Some(r) = &repo {
                st.cwd_repo.insert(ev.cwd.clone(), r.clone());
            }
            let headless = st.is_headless(&ev.key, canonical.as_ref());
            let mut edit = None;
            if let Some(k) = &canonical {
                match &ev.kind {
                    EventKind::ToolStart(t) if t.kind == ToolKind::Edit => {
                        st.pending_edit.insert(k.clone(), t.clone());
                    }
                    EventKind::ToolEnd { tool, ok } => {
                        let done = match tool {
                            Some(t) if t.kind == ToolKind::Edit => {
                                st.pending_edit.remove(k);
                                Some(t.clone())
                            }
                            Some(_) => None,
                            None => st.pending_edit.remove(k),
                        };
                        if *ok {
                            edit = done;
                        }
                    }
                    _ => {}
                }
            }
            // 이 세션 worktree에서 미리 계산해 둘 파일: 같은 레포에서 누군가 수정한 파일.
            let own_warm: Vec<PathBuf> = match (&repo, headless) {
                (Some(r), false) => st
                    .touches
                    .files_in_repo(&r.repo_id)
                    .into_iter()
                    .map(|f| r.root.join(f))
                    .collect(),
                _ => Vec::new(),
            };
            st.prune();
            st.refresh_conflicts();
            (
                canonical,
                headless,
                edit,
                st.ignore.clone(),
                own_warm,
                st.worktrees_by_repo(),
            )
        };
        if let Some(k) = &canonical {
            self.note_window(k, Some(req), pid);
        }

        let mut warm = own_warm;
        let mut new_touches = Vec::new();
        if let (Some(tool), Some(key), false) = (edit, canonical, headless) {
            for file in &tool.files {
                let Some(t) = self.make_touch(&key, &tool, file, repo.as_ref(), &ignore, now_ms)
                else {
                    continue;
                };
                // 같은 레포의 다른 세션 worktree에서도 같은 파일을 미리 계산한다.
                for root in worktrees.get(&t.repo_id).into_iter().flatten() {
                    warm.push(root.join(&t.file));
                }
                warm.push(t.worktree.join(&t.file));
                new_touches.push(t);
            }
        }
        self.warm(warm);

        if !new_touches.is_empty() {
            // 수정한 worktree의 HEAD(잠금 밖에서 git). 나중에 되돌림과 커밋을 가른다.
            let mut heads: HashMap<PathBuf, Option<String>> = HashMap::new();
            for t in &new_touches {
                heads
                    .entry(t.worktree.clone())
                    .or_insert_with(|| head_commit(&t.worktree));
            }
            {
                let mut st = lock(&self.state);
                let live: HashSet<SessionKey> =
                    st.tracker.sessions().into_iter().map(|s| s.key).collect();
                for t in new_touches {
                    if live.contains(&t.key) {
                        st.edited_repos.insert(t.repo_id.clone());
                        let head = heads.get(&t.worktree).cloned().flatten();
                        st.edit_heads.insert(touch_id(&t), head);
                        st.touches.record(t);
                    }
                }
                st.refresh_conflicts();
            }
            self.schedule_recompute(now_ms);
        }
        self.prune_functions();
    }

    /// 수정이 끝난 파일 하나의 Touch. 무시 규칙이나 `.gitignore`에 걸리면 None.
    fn make_touch(
        &self,
        key: &SessionKey,
        tool: &ToolInfo,
        file: &Path,
        session_repo: Option<&RepoInfo>,
        ignore: &IgnoreRules,
        now_ms: u64,
    ) -> Option<Touch> {
        let repo = match session_repo {
            Some(r) if relative_path(&r.root, file).is_some() => r.clone(),
            _ => self.repo_lookup(file.parent()?, now_ms)?,
        };
        let rel = relative_path(&repo.root, file)?;
        if ignore.is_ignored(&rel) || pet_git::is_ignored(&repo.root, &rel) {
            return None;
        }
        let path = repo.root.join(&rel);
        let content = std::fs::read_to_string(&path).ok();
        let lines = match (&content, tool.edit.as_ref()) {
            (Some(c), Some(e)) if !e.whole_file => {
                e.new_text.as_deref().and_then(|n| locate_lines(c, n))
            }
            _ => None,
        };
        let function = match (&content, lines) {
            (Some(c), Some(l)) => function_spans(&path, c)
                .and_then(|spans| innermost_function(&spans, l).map(str::to_string)),
            _ => None,
        };
        Some(Touch {
            key: key.clone(),
            repo_id: repo.repo_id,
            worktree: repo.root,
            branch: repo.branch,
            file: rel,
            lines,
            function,
            at_ms: now_ms,
            merged_into: Vec::new(),
        })
    }

    /// 파일들의 함수 범위를 미리 계산한다(tree-sitter는 잠금 밖에서).
    fn warm(&self, paths: Vec<PathBuf>) {
        let paths: BTreeSet<PathBuf> = paths.into_iter().collect();
        for p in paths {
            if !lock(&self.functions).is_stale(&p) {
                continue;
            }
            if let Some(f) = FileFunctions::compute(&p) {
                lock(&self.functions).insert(p, f);
            }
        }
    }
}
