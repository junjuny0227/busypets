//! 에이전트에게 돌려줄 충돌 경고. 캐시만 보고 정한다.

use pet_agents::{Capability, Connector};
use pet_core::conflict::{IgnoreRules, Touch};
use pet_core::event::{CommonEvent, EventKind, SessionKey, ToolInfo, ToolKind};
use pet_core::warning::warning_text;
use pet_git::{RepoInfo, locate_lines, relative_path};
use pet_ipc::{HookReply, HookRequest};

use super::{Engine, lock};
use crate::opened::is_app_data_dir;
use crate::touches::repo_info_from_files;

/// 경고를 판단하는 때: 수정 직전(`Capability::Full`) 또는 수정이 끝난 뒤(`Capability::PostEditWarning`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditPoint {
    Before,
    After,
}

fn ordered(x: &SessionKey, y: &SessionKey) -> (SessionKey, SessionKey) {
    if x < y {
        (x.clone(), y.clone())
    } else {
        (y.clone(), x.clone())
    }
}

impl Engine {
    /// 수정 직전 요청: 캐시된 Touch와 캐시된 tree-sitter 결과만으로 바로 답한다.
    /// git, tree-sitter, `ps`를 부르지 않는다. 헤드리스 판별도 다음 요청으로 미룬다.
    /// Tracker 반영은 하지 않고, 반영할 이벤트(pid·대화형 여부를 채운 것)를 돌려준다.
    pub(super) fn pre_edit(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        mut ev: CommonEvent,
        now_ms: u64,
    ) -> (HookReply, CommonEvent) {
        let found = {
            let st = lock(&self.state);
            ev.ppid = st.agent_pid.get(&ev.key).copied().or(req.ppid);
            ev.interactive = st
                .known_interactive(&ev.key)
                .flatten()
                .or_else(|| is_app_data_dir(&ev.cwd).then_some(false));
            match &ev.kind {
                EventKind::ToolStart(tool)
                    if conn.capability() == Capability::Full && tool.kind == ToolKind::Edit =>
                {
                    st.warn_context(&ev).map(|c| (c, tool.clone()))
                }
                _ => None,
            }
        };
        let reply = match found {
            Some(((editor, repo, ignore), tool)) => self.warn_reply(
                conn,
                req,
                &ev,
                editor,
                tool,
                repo,
                ignore,
                EditPoint::Before,
                now_ms,
            ),
            None => HookReply::empty(),
        };
        (reply, ev)
    }

    /// 수정이 끝난 요청(`Capability::PostEditWarning`): 방금 끝난 성공한 수정으로 수정 직전 경로와 같은
    /// 규칙(수정한 세션에게만, 2단계 이상 또는 같은 worktree, 10분 중복 억제)으로 경고를 정한다.
    /// 캐시된 Touch와 tree-sitter 캐시만 보고 git, tree-sitter, `ps`를 부르지 않는다. Tracker 반영은 하지 않는다.
    pub(super) fn post_edit(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        ev: &CommonEvent,
        now_ms: u64,
    ) -> HookReply {
        let EventKind::ToolEnd {
            tool: Some(tool),
            ok: true,
        } = &ev.kind
        else {
            return HookReply::empty();
        };
        if tool.kind != ToolKind::Edit {
            return HookReply::empty();
        }
        let Some((editor, repo, ignore)) = lock(&self.state).warn_context(ev) else {
            return HookReply::empty();
        };
        self.warn_reply(
            conn,
            req,
            ev,
            editor,
            tool.clone(),
            repo,
            ignore,
            EditPoint::After,
            now_ms,
        )
    }

    /// 경고 판단(캐시만): 수정 대상의 Touch를 만들고 다른 세션의 캐시된 Touch와 비교한다.
    #[allow(clippy::too_many_arguments)]
    fn warn_reply(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        ev: &CommonEvent,
        editor: SessionKey,
        tool: ToolInfo,
        repo: Option<RepoInfo>,
        ignore: IgnoreRules,
        point: EditPoint,
        now_ms: u64,
    ) -> HookReply {
        // 레포 정보가 아직 없으면 git 없이 파일만 읽어 구한다.
        let repo = repo.or_else(|| repo_info_from_files(&ev.cwd));

        let mut targets = Vec::new();
        for file in &tool.files {
            let r = match &repo {
                Some(r) if relative_path(&r.root, file).is_some() => r.clone(),
                _ => match file.parent().and_then(repo_info_from_files) {
                    Some(r) => r,
                    None => continue,
                },
            };
            let Some(rel) = relative_path(&r.root, file) else {
                continue;
            };
            if ignore.is_ignored(&rel) {
                continue;
            }
            let path = r.root.join(&rel);
            let content = std::fs::read_to_string(&path).ok();
            let edit = tool.edit.as_ref().filter(|e| !e.whole_file);
            // 수정 직전에는 지금 파일에서 바꿀 글(old), 수정 뒤에는 바뀐 글(new)의 줄.
            let lines = match (&content, edit) {
                (Some(c), Some(e)) => match point {
                    EditPoint::Before => e.old_text.as_deref(),
                    EditPoint::After => e.new_text.as_deref(),
                }
                .and_then(|t| locate_lines(c, t)),
                _ => None,
            };
            // 캐시가 없거나 파일이 캐시와 다르면 함수 None(1단계)으로 본다.
            let function = {
                let cache = lock(&self.functions);
                let now = match (&content, lines) {
                    (Some(c), Some(l)) => cache.function_at(&path, c, l),
                    _ => None,
                };
                // 수정 뒤에는 캐시가 보통 수정 전 내용이다: 그 내용에서 바꾼 글(old)의 함수를 쓴다.
                now.or_else(|| match (point, edit.and_then(|e| e.old_text.as_deref())) {
                    (EditPoint::After, Some(old)) => cache.function_of_text(&path, old),
                    _ => None,
                })
            };
            targets.push(Touch {
                key: editor.clone(),
                repo_id: r.repo_id,
                worktree: r.root,
                branch: r.branch,
                file: rel,
                lines,
                function,
                at_ms: now_ms,
                merged_into: Vec::new(),
            });
        }

        let mut st = lock(&self.state);
        let infos = st.tracker.sessions();
        let tags = st.tags(&infos);
        let others: Vec<Touch> = st
            .touches
            .all()
            .iter()
            .filter(|t| t.key != editor)
            .cloned()
            .collect();
        for target in targets {
            let Some(mut w) = st.policy.decide(&editor, &target, &others, &tags, now_ms) else {
                continue;
            };
            let (a, b) = ordered(&editor, &w.other);
            // `decide`는 1–2단계만 낸다. merge-tree로 확정된 쌍·파일이면 3단계 문구로 올린다.
            if st.confirmed.contains(&(a, b, w.file.clone())) {
                w.level = 3;
            }
            let text = warning_text(&w, &self.app_name);
            return HookReply {
                stdout: conn.warning_stdout(&text, req),
            };
        }
        HookReply::empty()
    }
}
