//! 세션 추적과 펫 상태 머신(스펙 6.3, 계획 1 질문 1 "결정").
//!
//! 기본 활동 상태(Idle/Thinking/Typing/Building)와 겹치는 표시(서브에이전트 수, 승인 대기,
//! 일시 상태, 충돌 단계)를 따로 저장하고, 읽을 때 우선순위로 고른다.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::classify::BuildPatterns;
use crate::event::{AgentId, CommonEvent, EventKind, SessionKey, ToolKind};

/// 색 팔레트 크기(0 초록 … 7 빨강).
const PALETTE: u8 = 8;

/// 끝난 세션의 색을 기억하는 개수.
///
/// "같은 키는 앱이 도는 동안 같은 색"은 다시 돌아올 만한 최근 세션에만 지킨다. 며칠씩 도는
/// 앱에서 끝난 키의 색을 모두 기억하면 맵이 끝없이 커지므로, 끝난 순서로 최근 이만큼만
/// 남기고 그보다 오래 전에 끝난 키는 잊는다. 잊은 키가 다시 오면 새 펫처럼 가장 작은 빈
/// 번호를 받는다. 살아 있는 세션의 색은 개수와 상관없이 늘 기억한다.
pub const ENDED_COLOR_MEMORY: usize = 64;

/// 화면에 보이는 펫 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PetState {
    Idle,
    Thinking,
    Typing,
    Building,
    Juggling,
    Conducting { n: u8 },
    Waiting,
    Done,
    Error,
    Conflict { level: u8 },
}

/// 에이전트별 조용한 시간 규칙. 마지막 이벤트 뒤 이만큼 조용하면 Idle로 내리고
/// 열린 도구, 승인 대기, 서브에이전트 수를 지운다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietRule {
    pub idle_ms: u64,
    pub open_tool_ms: u64,
    pub waiting_ms: u64,
}

#[derive(Clone, Debug)]
pub struct TrackerConfig {
    pub build: BuildPatterns,
    /// 에러가 보이는 시간.
    pub transient_ms: u64,
    /// 완료(Stop)는 확인할 때까지 남는다(스펙 6.3 "완료 확인"). 이만큼 확인이 없으면 저절로 내린다.
    pub done_ack_timeout_ms: u64,
    pub quiet: BTreeMap<AgentId, QuietRule>,
    /// 이만큼 조용하고 에이전트 프로세스가 없으면 세션을 지운다.
    pub stale_ms: u64,
    /// 대화형 여부를 모르는 세션을 보이기 전 기다리는 시간(스펙 8-6).
    pub headless_grace_ms: u64,
    /// `/clear`의 SessionEnd 뒤 새 키를 이어 붙일 수 있는 시간.
    pub clear_rekey_ms: u64,
    /// Stop이 모든 비동기 작업이 끝났다는 뜻인 에이전트. 이 에이전트의 Stop은 id 있는 서브에이전트
    /// 수를 지운다(Stop 없이 끝난 서브에이전트). Antigravity 연결부는 `fullyIdle` true인 루트 Stop만
    /// Stop으로 낸다.
    pub stop_clears_subagents: BTreeSet<AgentId>,
    /// 한 프로세스가 대화 하나만 여는 에이전트. 모르는 키의 SessionStart가 이미 펫이 있는 같은 pid에서
    /// 오면 새 펫을 만들지 않고 그 펫으로 이어 붙인다(Antigravity `/clear`: 이벤트 없이 다음 프롬프트에
    /// 새 `conversationId`가 같은 agy pid로 온다. 2026-12-16 실측). 대화형 Codex는 hook pid가 여러 TUI가
    /// 함께 쓰는 데몬이라 넣지 않는다.
    pub rekey_by_pid: BTreeSet<AgentId>,
}

impl Default for TrackerConfig {
    fn default() -> Self {
        let long = QuietRule {
            idle_ms: 120_000,
            open_tool_ms: 1_800_000,
            waiting_ms: 1_800_000,
        };
        let short = QuietRule {
            idle_ms: 60_000,
            open_tool_ms: 600_000,
            waiting_ms: 600_000,
        };
        TrackerConfig {
            build: BuildPatterns::default(),
            transient_ms: 3_000,
            done_ack_timeout_ms: 1_800_000,
            quiet: BTreeMap::from([
                (AgentId::Claude, long),
                (AgentId::Codex, long),
                (AgentId::Copilot, short),
                (AgentId::Antigravity, short),
            ]),
            stale_ms: 1_800_000,
            headless_grace_ms: 10_000,
            clear_rekey_ms: 5_000,
            stop_clears_subagents: BTreeSet::from([AgentId::Antigravity]),
            rekey_by_pid: BTreeSet::from([AgentId::Antigravity]),
        }
    }
}

/// 에이전트가 도는 GUI 앱(터미널·편집기). 앱이 판정해 엔진에 넘긴다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuiApp {
    pub pid: u32,
    pub bundle_id: String,
}

/// 펫 클릭으로 에이전트 창을 찾는 데 쓰는 식별값(계획 4 Task 7a, 스펙 6.6.1).
/// 엔진이 모은 값을 담기만 한다. 대화형 Codex는 이 값이 공유 `codex app-server` 데몬의 것이라
/// 앱이 TUI 기준으로 고쳐 쓴다(힌트일 뿐이다).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowHint {
    /// 터미널 식별 키 중 그 세션에서 처음 키가 하나라도 있던 이벤트의 값.
    pub env: BTreeMap<String, String>,
    pub agent_pid: Option<u32>,
    /// 에이전트 pid의 tty(`ttys003`).
    pub tty: Option<String>,
    /// 에이전트 pid에서 부모를 따라 올라가 처음 만난 GUI 앱.
    pub gui_app: Option<GuiApp>,
}

/// 화면과 엔진에 넘기는 세션 요약.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub key: SessionKey,
    pub cwd: PathBuf,
    pub state: PetState,
    pub color: u8,
    pub subagents: u8,
    pub last_command: Option<String>,
    pub last_tool: Option<String>,
    pub waiting_since_ms: Option<u64>,
    pub visible: bool,
    pub last_event_ms: u64,
    /// 창 식별값. 엔진이 아직 모으지 않았으면 None.
    #[serde(default)]
    pub window: Option<WindowHint>,
    /// 확인 안 된 완료(Stop)의 시각. 더 높은 상태(승인 대기, 에러, 충돌)에 가려 `state`가 Done이 아니어도
    /// 확인 전이면 Some이다. 확인(`Tracker::acknowledge`), 새 프롬프트, 다시 일을 시작한 이벤트, 시간 초과로 None.
    #[serde(default)]
    pub done_since_ms: Option<u64>,
}

/// 기본 활동 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Base {
    Idle,
    Thinking,
    Typing,
    Building,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Session {
    cwd: PathBuf,
    color: u8,
    ppid: Option<u32>,
    interactive: Option<bool>,
    first_event_ms: u64,
    /// 대화형 여부를 모를 때 유예 시간이 지났는가.
    grace_passed: bool,
    last_event_ms: u64,
    base: Base,
    open_tool: bool,
    subagent_ids: BTreeSet<String>,
    anon_subagents: u32,
    /// 이름 없는 SubagentStart를 마지막으로 받은 순번(붙일 세션 고르기).
    anon_start_seq: u64,
    waiting_since_ms: Option<u64>,
    /// 확인 안 된 완료의 시각.
    done_since_ms: Option<u64>,
    error_until_ms: Option<u64>,
    /// 저장하지 않는다(엔진이 다시 계산한다).
    #[serde(skip)]
    conflict: u8,
    last_tool: Option<String>,
    /// 저장하지 않는다(명령줄에 비밀 값이 있을 수 있다).
    #[serde(skip)]
    last_command: Option<String>,
    /// SessionEnd(`clear`)를 받은 시각. 이어 붙일 새 키를 기다리는 중이다.
    cleared_at_ms: Option<u64>,
    window: Option<WindowHint>,
}

impl Session {
    fn subagents(&self) -> u32 {
        self.subagent_ids.len() as u32 + self.anon_subagents
    }

    fn state(&self) -> PetState {
        if self.conflict > 0 {
            return PetState::Conflict {
                level: self.conflict,
            };
        }
        if self.waiting_since_ms.is_some() {
            return PetState::Waiting;
        }
        if self.error_until_ms.is_some() {
            return PetState::Error;
        }
        if self.done_since_ms.is_some() {
            return PetState::Done;
        }
        match self.subagents() {
            0 => {}
            1 => return PetState::Juggling,
            n => {
                return PetState::Conducting {
                    n: n.min(u8::MAX as u32) as u8,
                };
            }
        }
        match self.base {
            Base::Idle => PetState::Idle,
            Base::Thinking => PetState::Thinking,
            Base::Typing => PetState::Typing,
            Base::Building => PetState::Building,
        }
    }

    fn visible(&self) -> bool {
        self.interactive.unwrap_or(self.grace_passed)
    }

    /// 턴 끝(Stop, Interrupt, SessionEnd): 열린 도구를 닫는다.
    fn end_turn(&mut self) {
        self.base = Base::Idle;
        self.open_tool = false;
    }
}

/// 앱을 다시 켤 때 이어 갈 세션 하나(`Tracker::save`, `Tracker::restore`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedSession {
    pub key: SessionKey,
    /// 이 펫으로 이어진 새 키(`/clear`, Codex `/new`).
    pub aliases: Vec<SessionKey>,
    session: Session,
}

impl SavedSession {
    pub fn cwd(&self) -> &Path {
        &self.session.cwd
    }
}

/// 별칭 종류. 붙인 별칭은 대상의 이름 없는 서브에이전트 수가 0이 되면 지운다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AliasKind {
    /// 열린 task가 있는 세션에 붙인 서브에이전트 키(Copilot `call_…`).
    Attach,
    /// `/clear`로 바뀐 새 키.
    Rekey,
}

/// 세션별 펫 상태를 추적한다. 시간은 이벤트의 `at_ms`와 `tick`의 `now_ms`로만 안다.
#[derive(Debug)]
pub struct Tracker {
    config: TrackerConfig,
    sessions: BTreeMap<SessionKey, Session>,
    aliases: HashMap<SessionKey, (SessionKey, AliasKind)>,
    /// 끝난 세션까지 기억하는 색 번호.
    colors: HashMap<SessionKey, u8>,
    /// 끝난 세션 키, 오래된 순. 길이는 `ENDED_COLOR_MEMORY` 이하.
    ended: VecDeque<SessionKey>,
    seq: u64,
}

impl Tracker {
    pub fn new(config: TrackerConfig) -> Self {
        Tracker {
            config,
            sessions: BTreeMap::new(),
            aliases: HashMap::new(),
            colors: HashMap::new(),
            ended: VecDeque::new(),
            seq: 0,
        }
    }

    /// Building 패턴을 바꾼다. 다음 이벤트부터 쓰고, 지금 상태는 그대로 둔다(스펙 6.3).
    pub fn set_build_patterns(&mut self, build: BuildPatterns) {
        self.config.build = build;
    }

    /// 이벤트를 넣고, 넣은 세션의 키(별칭·`/clear` 이어 붙이기를 거친 뒤 화면에 보이는 키)를
    /// 돌려준다. 이 이벤트로 세션이 지워져도 그 키를 돌려준다. 버린 이벤트면 None.
    pub fn apply(&mut self, ev: &CommonEvent) -> Option<SessionKey> {
        self.expire_clears(ev.at_ms);
        let target = self.route(ev)?;
        self.seq += 1;
        let seq = self.seq;
        let transient_ms = self.config.transient_ms;
        let is_build = |c: &str| self.config.build.is_build(c);
        let s = self
            .sessions
            .get_mut(&target)
            .expect("route returns a live session");

        s.last_event_ms = s.last_event_ms.max(ev.at_ms);
        if ev.ppid.is_some() {
            s.ppid = ev.ppid;
        }
        if ev.interactive.is_some() {
            s.interactive = ev.interactive;
        }
        if !ev.from_subagent {
            s.cwd = ev.cwd.clone();
        }
        // 서브에이전트 안의 이벤트는 승인 대기를 끄지 않는다.
        let clears_waiting = !ev.from_subagent;

        let mut remove = false;
        let mut anon_drained = false;
        match &ev.kind {
            EventKind::SessionStart { .. } => {
                // 같은 키의 resume·compact는 기존 펫을 그대로 쓴다.
                s.cleared_at_ms = None;
            }
            EventKind::SessionEnd { reason } => {
                s.end_turn();
                s.waiting_since_ms = None;
                s.subagent_ids.clear();
                s.anon_subagents = 0;
                anon_drained = true;
                if reason.as_deref() == Some("clear") {
                    s.cleared_at_ms = Some(ev.at_ms);
                } else {
                    remove = true;
                }
            }
            EventKind::PromptSubmit => {
                s.base = Base::Thinking;
                s.open_tool = false;
                // 새 턴이므로 지난 턴의 완료·에러 표시를 내린다(완료 확인 ②).
                s.done_since_ms = None;
                s.error_until_ms = None;
                if clears_waiting {
                    s.waiting_since_ms = None;
                }
            }
            EventKind::ToolStart(tool) => {
                // 다시 일을 시작했다: 완료를 끝낸다.
                s.done_since_ms = None;
                s.last_tool = Some(tool.name.clone());
                s.open_tool = true;
                s.base = match tool.kind {
                    ToolKind::Edit => Base::Typing,
                    ToolKind::Exec => {
                        let building = tool.command.as_deref().is_some_and(is_build);
                        if let Some(cmd) = &tool.command {
                            s.last_command = Some(cmd.clone());
                        }
                        if building {
                            Base::Building
                        } else {
                            Base::Thinking
                        }
                    }
                    ToolKind::Read | ToolKind::Other => Base::Thinking,
                };
            }
            EventKind::ToolEnd { ok, .. } => {
                s.base = Base::Thinking;
                s.open_tool = false;
                if !ok {
                    s.error_until_ms = Some(ev.at_ms + transient_ms);
                }
                if clears_waiting {
                    s.waiting_since_ms = None;
                }
            }
            EventKind::PermissionWait => {
                // 이미 대기 중이면 시작 시각을 바꾸지 않는다(Claude Notification 재알림).
                s.waiting_since_ms.get_or_insert(ev.at_ms);
                s.done_since_ms = None;
            }
            EventKind::SubagentStart { id } => {
                s.done_since_ms = None;
                match id {
                    Some(id) => {
                        s.subagent_ids.insert(id.clone());
                    }
                    None => {
                        s.anon_subagents += 1;
                        s.anon_start_seq = seq;
                    }
                }
            }
            EventKind::SubagentStop { id } => match id {
                // 모르는 id(`/compact` 요약기)는 remove가 아무것도 하지 않는다.
                Some(id) => {
                    s.subagent_ids.remove(id);
                }
                None => {
                    s.anon_subagents = s.anon_subagents.saturating_sub(1);
                    anon_drained = s.anon_subagents == 0;
                }
            },
            EventKind::Stop => {
                // 서브에이전트 수는 지우지 않는다(background 서브에이전트). 모든 작업이 끝난 뒤에만
                // Stop을 내는 에이전트는 예외다.
                if self.config.stop_clears_subagents.contains(&ev.key.agent) {
                    s.subagent_ids.clear();
                }
                s.end_turn();
                s.done_since_ms = Some(ev.at_ms);
                if clears_waiting {
                    s.waiting_since_ms = None;
                }
            }
            EventKind::Interrupt => {
                s.end_turn();
                if clears_waiting {
                    s.waiting_since_ms = None;
                }
            }
            EventKind::Compact => {}
        }

        if remove {
            self.remove(&target);
        } else if anon_drained {
            self.drop_aliases(&target, Some(AliasKind::Attach));
        }
        Some(target)
    }

    pub fn tick(&mut self, now_ms: u64, alive: &dyn Fn(u32) -> bool) {
        self.expire_clears(now_ms);
        let mut drained = Vec::new();
        let mut stale = Vec::new();
        for (key, s) in &mut self.sessions {
            if s.done_since_ms
                .is_some_and(|t| now_ms.saturating_sub(t) >= self.config.done_ack_timeout_ms)
            {
                s.done_since_ms = None;
            }
            if s.error_until_ms.is_some_and(|t| now_ms >= t) {
                s.error_until_ms = None;
            }
            if s.interactive.is_none()
                && now_ms.saturating_sub(s.first_event_ms) >= self.config.headless_grace_ms
            {
                s.grace_passed = true;
            }
            let quiet = now_ms.saturating_sub(s.last_event_ms);
            if let Some(rule) = self.config.quiet.get(&key.agent) {
                let limit = if s.waiting_since_ms.is_some() {
                    rule.waiting_ms
                } else if s.open_tool {
                    rule.open_tool_ms
                } else {
                    rule.idle_ms
                };
                if quiet >= limit {
                    s.end_turn();
                    s.waiting_since_ms = None;
                    s.subagent_ids.clear();
                    if s.anon_subagents > 0 {
                        s.anon_subagents = 0;
                        drained.push(key.clone());
                    }
                }
            }
            // 에이전트 pid를 모르면 프로세스가 사라졌는지 알 수 없으므로 남긴다.
            if quiet >= self.config.stale_ms && s.ppid.is_some_and(|p| !alive(p)) {
                stale.push(key.clone());
            }
        }
        for key in drained {
            self.drop_aliases(&key, Some(AliasKind::Attach));
        }
        for key in stale {
            self.remove(&key);
        }
    }

    /// 지금 세션을 모두 저장할 모양으로 준다.
    pub fn save(&self) -> Vec<SavedSession> {
        self.sessions
            .iter()
            .map(|(key, s)| SavedSession {
                key: key.clone(),
                aliases: self
                    .aliases
                    .iter()
                    .filter(|(_, (t, kind))| t == key && *kind == AliasKind::Rekey)
                    .map(|(k, _)| k.clone())
                    .collect(),
                session: s.clone(),
            })
            .collect()
    }

    /// 저장한 세션을 색과 상태 그대로 되살린다. 지난 시간에 따른 규칙은 다음 `tick`이 적용한다.
    pub fn restore(&mut self, saved: SavedSession) {
        let SavedSession {
            key,
            aliases,
            session,
        } = saved;
        self.seq = self.seq.max(session.anon_start_seq);
        self.colors.insert(key.clone(), session.color);
        for alias in aliases {
            self.aliases.insert(alias, (key.clone(), AliasKind::Rekey));
        }
        self.sessions.insert(key, session);
    }

    /// 새 키를 살아 있는 `target` 펫의 별칭으로 둔다(같은 에이전트 프로세스에서 이어지는 새 대화: Codex
    /// `/new`·`/resume`). `target`이 없거나 `new`가 이미 펫이면 붙이지 않고 false.
    pub fn rekey(&mut self, new: &SessionKey, target: &SessionKey) -> bool {
        if new == target || self.sessions.contains_key(new) || !self.sessions.contains_key(target) {
            return false;
        }
        self.aliases
            .insert(new.clone(), (target.clone(), AliasKind::Rekey));
        true
    }

    /// 세션을 곧바로 지운다(에이전트 프로세스가 끝난 것을 엔진이 확인했을 때). 있었으면 true.
    pub fn end_session(&mut self, key: &SessionKey) -> bool {
        let had = self.sessions.contains_key(key);
        self.remove(key);
        had
    }

    /// 충돌 단계를 세션 키(snapshot의 키)로 받는다. 없거나 0이면 충돌 없음.
    pub fn set_conflict_levels(&mut self, levels: &HashMap<SessionKey, u8>) {
        for (key, s) in &mut self.sessions {
            s.conflict = levels.get(key).copied().unwrap_or(0);
        }
    }

    /// 세션 키 순.
    pub fn sessions(&self) -> Vec<SessionInfo> {
        self.sessions
            .iter()
            .map(|(key, s)| SessionInfo {
                key: key.clone(),
                cwd: s.cwd.clone(),
                state: s.state(),
                color: s.color,
                subagents: s.subagents().min(u8::MAX as u32) as u8,
                last_command: s.last_command.clone(),
                last_tool: s.last_tool.clone(),
                waiting_since_ms: s.waiting_since_ms,
                visible: s.visible(),
                last_event_ms: s.last_event_ms,
                window: s.window.clone(),
                done_since_ms: s.done_since_ms,
            })
            .collect()
    }

    /// 완료 확인(펫 클릭, 앞 앱이 된 터미널). 별칭 키도 받는다. 확인 안 된 완료가 있었으면 true.
    pub fn acknowledge(&mut self, key: &SessionKey) -> bool {
        let target = match self.aliases.get(key) {
            Some((t, _)) if !self.sessions.contains_key(key) => t.clone(),
            _ => key.clone(),
        };
        self.sessions
            .get_mut(&target)
            .and_then(|s| s.done_since_ms.take())
            .is_some()
    }

    /// 세션의 창 식별값. 세션이 없거나 아직 두지 않았으면 None.
    pub fn window(&self, key: &SessionKey) -> Option<&WindowHint> {
        self.sessions.get(key)?.window.as_ref()
    }

    /// 세션의 창 식별값을 둔다. 세션이 없으면 아무것도 하지 않는다.
    pub fn set_window(&mut self, key: &SessionKey, hint: WindowHint) {
        if let Some(s) = self.sessions.get_mut(key) {
            s.window = Some(hint);
        }
    }

    /// 이벤트를 넣을 세션 키를 정한다. 필요하면 펫이나 별칭을 만든다. None이면 버린다.
    fn route(&mut self, ev: &CommonEvent) -> Option<SessionKey> {
        if self.sessions.contains_key(&ev.key) {
            return Some(ev.key.clone());
        }
        if let Some((target, _)) = self.aliases.get(&ev.key) {
            return Some(target.clone());
        }
        if let Some(target) = self.clear_target(ev).or_else(|| self.pid_target(ev)) {
            self.aliases
                .insert(ev.key.clone(), (target.clone(), AliasKind::Rekey));
            return Some(target);
        }
        if ev.creates_session {
            // 모르는 키의 SessionEnd로 펫을 만들었다 지우지 않는다.
            if matches!(ev.kind, EventKind::SessionEnd { .. }) {
                return None;
            }
            self.create(ev);
            return Some(ev.key.clone());
        }
        let target = self
            .sessions
            .iter()
            .filter(|(k, s)| k.agent == ev.key.agent && s.cwd == ev.cwd && s.anon_subagents > 0)
            .max_by_key(|(_, s)| s.anon_start_seq)
            .map(|(k, _)| k.clone())?;
        self.aliases
            .insert(ev.key.clone(), (target.clone(), AliasKind::Attach));
        Some(target)
    }

    /// `/clear`: 같은 에이전트·같은 pid에서 SessionEnd(`clear`)를 보낸 세션.
    fn clear_target(&self, ev: &CommonEvent) -> Option<SessionKey> {
        let EventKind::SessionStart { source } = &ev.kind else {
            return None;
        };
        if source.as_deref() != Some("clear") {
            return None;
        }
        let ppid = ev.ppid?;
        self.sessions
            .iter()
            .filter(|(k, s)| {
                k.agent == ev.key.agent
                    && s.ppid == Some(ppid)
                    && s.cleared_at_ms
                        .is_some_and(|t| ev.at_ms.saturating_sub(t) < self.config.clear_rekey_ms)
            })
            .max_by_key(|(_, s)| s.cleared_at_ms)
            .map(|(k, _)| k.clone())
    }

    /// `rekey_by_pid` 에이전트: 같은 에이전트·같은 pid의 펫(가장 최근 이벤트). SessionStart만.
    fn pid_target(&self, ev: &CommonEvent) -> Option<SessionKey> {
        if !matches!(ev.kind, EventKind::SessionStart { .. })
            || !self.config.rekey_by_pid.contains(&ev.key.agent)
        {
            return None;
        }
        let ppid = ev.ppid?;
        self.sessions
            .iter()
            .filter(|(k, s)| k.agent == ev.key.agent && s.ppid == Some(ppid))
            .max_by_key(|(_, s)| s.last_event_ms)
            .map(|(k, _)| k.clone())
    }

    fn create(&mut self, ev: &CommonEvent) {
        let used: BTreeSet<u8> = self.sessions.values().map(|s| s.color).collect();
        let color = match self.colors.get(&ev.key) {
            Some(c) if !used.contains(c) => *c,
            _ => (0..PALETTE)
                .find(|c| !used.contains(c))
                // 8색이 모두 쓰이면 가장 적게 쓰인 번호.
                .unwrap_or_else(|| {
                    (0..PALETTE)
                        .min_by_key(|c| self.sessions.values().filter(|s| s.color == *c).count())
                        .unwrap_or(0)
                }),
        };
        self.colors.insert(ev.key.clone(), color);
        // 다시 살아난 키는 끝난 목록에서 뺀다(살아 있는 동안 잊지 않는다).
        self.ended.retain(|k| k != &ev.key);
        self.sessions.insert(
            ev.key.clone(),
            Session {
                cwd: ev.cwd.clone(),
                color,
                ppid: ev.ppid,
                interactive: ev.interactive,
                first_event_ms: ev.at_ms,
                grace_passed: false,
                last_event_ms: ev.at_ms,
                base: Base::Idle,
                open_tool: false,
                subagent_ids: BTreeSet::new(),
                anon_subagents: 0,
                anon_start_seq: 0,
                waiting_since_ms: None,
                done_since_ms: None,
                error_until_ms: None,
                conflict: 0,
                last_tool: None,
                last_command: None,
                cleared_at_ms: None,
                window: None,
            },
        );
    }

    /// 이어 붙일 새 키가 `clear_rekey_ms` 안에 오지 않은 `/clear` 세션을 지운다.
    fn expire_clears(&mut self, now_ms: u64) {
        let expired: Vec<SessionKey> = self
            .sessions
            .iter()
            .filter(|(_, s)| {
                s.cleared_at_ms
                    .is_some_and(|t| now_ms.saturating_sub(t) >= self.config.clear_rekey_ms)
            })
            .map(|(k, _)| k.clone())
            .collect();
        for key in expired {
            self.remove(&key);
        }
    }

    fn remove(&mut self, key: &SessionKey) {
        if self.sessions.remove(key).is_some() {
            self.ended.retain(|k| k != key);
            self.ended.push_back(key.clone());
            while self.ended.len() > ENDED_COLOR_MEMORY {
                if let Some(old) = self.ended.pop_front() {
                    self.colors.remove(&old);
                }
            }
        }
        self.drop_aliases(key, None);
    }

    /// `target`을 가리키는 별칭을 지운다. `kind`가 Some이면 그 종류만.
    fn drop_aliases(&mut self, target: &SessionKey, kind: Option<AliasKind>) {
        self.aliases
            .retain(|_, (t, k)| !(t == target && kind.is_none_or(|want| want == *k)));
    }
}
