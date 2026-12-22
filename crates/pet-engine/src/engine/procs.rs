//! 에이전트 프로세스: pid 정하기, 생존 확인, 창 식별값.

use std::process::{Command, Stdio};

use pet_agents::Connector;
use pet_core::event::{AgentId, SessionKey};
use pet_core::session::GuiApp;
use pet_ipc::{HookRequest, TERMINAL_ENV};

use super::state::Track;
use super::{Engine, lock};

/// 프로세스 하나의 부모 pid, 제어 터미널, 명령줄(`ps -o ppid=,tty=,args=`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcInfo {
    pub ppid: u32,
    /// `ttys003`. 터미널이 없으면(`??`) None.
    pub tty: Option<String>,
    pub args: String,
}

/// hook 명령을 띄우는 셸. hook의 부모가 이것이면 한 단계 위가 에이전트다.
const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "fish"];

/// GUI 앱을 찾아 부모를 따라 올라가는 최대 단계.
const MAX_ANCESTORS: usize = 32;

/// 에이전트 프로세스를 이만큼 이어서 못 찾으면(또는 다른 프로세스면) 세션을 끝낸다(tick 1초마다 한 번).
const DEAD_CHECKS: u8 = 2;

/// 기본 프로세스 조회: `ps -o ppid=,tty=,args= -p <pid>`(macOS와 Linux에서 같다). 없으면 None.
pub fn default_proc_info(pid: u32) -> Option<ProcInfo> {
    let out = Command::new("ps")
        .args(["-o", "ppid=,tty=,args=", "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_ps_line(text.lines().find(|l| !l.trim().is_empty())?)
}

/// `ps -o ppid=,tty=,args=`의 한 줄. 터미널 없음(macOS `??`, Linux `?`)은 None.
fn parse_ps_line(line: &str) -> Option<ProcInfo> {
    let line = line.trim();
    let (ppid, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim_start();
    let (tty, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    Some(ProcInfo {
        ppid: ppid.parse().ok()?,
        tty: (!tty.is_empty() && !tty.chars().all(|c| c == '?')).then(|| tty.to_string()),
        args: args.trim().to_string(),
    })
}

/// 명령줄의 첫 낱말이 셸인가(`/bin/bash -c …`, 로그인 셸 `-zsh`).
fn is_shell(args: &str) -> bool {
    let first = args.split_whitespace().next().unwrap_or("");
    let base = first.rsplit('/').next().unwrap_or(first);
    SHELLS.contains(&base.trim_start_matches('-'))
}

impl Engine {
    /// 세션마다 에이전트 프로세스가 살아 있는지 본다(`with_alive`). 조회는 잠금 밖에서 한다.
    /// 확인하는 pid: 감시가 찾은 pid, 또는 hook으로 정한 pid 중 프로세스 조회로 본 셸이 아닌 것.
    /// 대화형 Codex hook의 pid(공유 `app-server` 데몬)는 TUI보다 오래 살고 스스로 바뀌기도 해서 보지 않는다.
    pub(super) fn check_alive(&self) {
        let Some(alive) = &self.alive else {
            return;
        };
        let targets: Vec<(SessionKey, Track)> = {
            let mut st = lock(&self.state);
            let live: Vec<SessionKey> = st.tracker.sessions().into_iter().map(|s| s.key).collect();
            for key in live {
                if st.track.contains_key(&key) {
                    continue;
                }
                // 세션 자신의 키를 먼저 본다(별칭은 다른 프로세스의 서브에이전트일 수 있다).
                let pid = st.agent_pid.get(&key).copied().or_else(|| {
                    st.agent_pid
                        .iter()
                        .find(|(k, _)| st.canonical(k) == key)
                        .map(|(_, p)| *p)
                });
                let Some(pid) = pid else {
                    continue;
                };
                let checkable = match st.procs.get(&pid) {
                    Some(Some(info)) => {
                        !is_shell(&info.args)
                            && !(key.agent == AgentId::Codex && info.args.contains("app-server"))
                    }
                    _ => false,
                };
                if checkable {
                    st.track.insert(
                        key,
                        Track {
                            pid,
                            start: None,
                            misses: 0,
                        },
                    );
                }
            }
            st.track.iter().map(|(k, t)| (k.clone(), *t)).collect()
        };
        if targets.is_empty() {
            return;
        }
        let seen: Vec<(SessionKey, Option<u64>)> = targets
            .iter()
            .map(|(k, t)| (k.clone(), alive(t.pid)))
            .collect();
        let mut st = lock(&self.state);
        for (key, start) in seen {
            let Some(t) = st.track.get_mut(&key) else {
                continue;
            };
            match (t.start, start) {
                (_, None) => t.misses += 1,
                (None, Some(s)) => {
                    t.start = Some(s);
                    t.misses = 0;
                }
                (Some(a), Some(b)) if a == b => t.misses = 0,
                (Some(_), Some(_)) => t.misses += 1,
            }
            if t.misses >= DEAD_CHECKS {
                st.track.remove(&key);
                st.tracker.end_session(&key);
            }
        }
    }

    /// pid의 프로세스 정보(pid별 캐시). 조회는 잠금 밖에서 한다.
    pub(super) fn proc(&self, pid: u32) -> Option<ProcInfo> {
        if let Some(info) = lock(&self.state).procs.get(&pid) {
            return info.clone();
        }
        let info = (self.proc_info)(pid);
        lock(&self.state).procs.insert(pid, info.clone());
        info
    }

    /// 세션 키의 에이전트 pid. 처음 한 번 정해 캐시한다(hook의 부모는 셸이다).
    pub(super) fn agent_pid(
        &self,
        conn: &dyn Connector,
        req: &HookRequest,
        key: &SessionKey,
    ) -> Option<u32> {
        if let Some(p) = lock(&self.state).agent_pid.get(key) {
            return Some(*p);
        }
        let claude_pid = (conn.id() == AgentId::Claude)
            .then(|| {
                req.env
                    .get("CLAUDE_PID")
                    .and_then(|v| v.parse::<u32>().ok())
            })
            .flatten();
        let pid = claude_pid.or_else(|| {
            let p = req.ppid?;
            match self.proc(p) {
                // 셸이면 한 단계만 올라간다.
                Some(info) if is_shell(&info.args) => Some(info.ppid),
                _ => Some(p),
            }
        })?;
        Some(
            *lock(&self.state)
                .agent_pid
                .entry(key.clone())
                .or_insert(pid),
        )
    }

    /// 세션의 창 식별값을 채운다(이벤트 큐에서, hook 응답 뒤). 터미널 식별 키는 처음 키가 하나라도 있던
    /// 이벤트의 값을 두고 바꾸지 않는다. tty와 GUI 앱은 에이전트 pid를 처음 알았을 때 한 번 정한다.
    /// `ps`와 GUI 앱 판정은 잠금 밖에서 한다. 대화형 Codex의 값은 공유 데몬의 것이라 앱이 고쳐 쓴다.
    /// 감시가 찾은 세션(`req` None)은 터미널 식별 키를 모르므로 비워 두고 첫 hook이 채운다.
    pub(super) fn note_window(
        &self,
        key: &SessionKey,
        req: Option<&HookRequest>,
        pid: Option<u32>,
    ) {
        let current = lock(&self.state).tracker.window(key).cloned();
        let mut hint = current.clone().unwrap_or_default();
        if hint.env.is_empty()
            && let Some(req) = req
        {
            hint.env = req
                .env
                .iter()
                .filter(|(k, _)| TERMINAL_ENV.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
        }
        if hint.agent_pid.is_none()
            && let Some(p) = pid
        {
            hint.agent_pid = Some(p);
            hint.tty = self.proc(p).and_then(|i| i.tty);
            hint.gui_app = self.gui_ancestor(p);
        }
        if current.as_ref() != Some(&hint) {
            lock(&self.state).tracker.set_window(key, hint);
        }
    }

    /// 에이전트 pid에서 부모를 따라 올라가며(최대 `MAX_ANCESTORS`단계, pid 1에서 멈춤) 처음 만난 GUI 앱.
    fn gui_ancestor(&self, agent: u32) -> Option<GuiApp> {
        let gui = self.gui_app.as_ref()?;
        let mut pid = agent;
        for _ in 0..MAX_ANCESTORS {
            if pid <= 1 {
                return None;
            }
            if let Some(app) = gui(pid) {
                return Some(app);
            }
            // 에이전트 pid는 캐시를 쓰고, 조상은 캐시에 남기지 않는다.
            let info = if pid == agent {
                self.proc(pid)
            } else {
                (self.proc_info)(pid)
            };
            pid = info?.ppid;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ps_line_reads_tty() {
        let p = parse_ps_line("  1795 ttys000  -/bin/zsh -l").unwrap();
        assert_eq!(p.ppid, 1795);
        assert_eq!(p.tty.as_deref(), Some("ttys000"));
        assert_eq!(p.args, "-/bin/zsh -l");
        let none = parse_ps_line("    0 ??       /sbin/launchd").unwrap();
        assert_eq!(none.tty, None);
        assert_eq!(none.args, "/sbin/launchd");
        assert_eq!(parse_ps_line("12 ? init").unwrap().tty, None);
    }
}
