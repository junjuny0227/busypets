//! 세션 열림 감시: 대화형 Codex·Copilot·Antigravity 세션이 첫 프롬프트 전에 남기는 파일을 보고
//! hook보다 먼저 펫을 띄운다(2026-12-16 사용자 결정. 세 에이전트 모두 대화형 SessionStart hook이 첫
//! 프롬프트 때에야 온다).
//!
//! 무엇을 보는가(2026-12-16 실측, Codex 0.178.0·Copilot 1.0.127·agy 1.5.31):
//! - Codex: 세션을 열면 곧바로 `~/.codex/tui-thread-reference-capabilities/<세션 id>`(빈 파일)가 생긴다.
//!   대화형 TUI 세션만 만들고 `codex exec`는 만들지 않는다(기존 기록 TUI 14개 중 13개에 있고 exec 20개에는
//!   없다). 이름이 hook `session_id`다. 세션 기록(`sessions/…/rollout-*.jsonl`)은 첫 프롬프트나 TUI 종료 때
//!   써지므로 쓰지 않는다. cwd와 pid는 파일에 없어서 TUI 프로세스로 짝을 짓는다(`resolve_codex`):
//!   파일은 생긴 차례로 풀고, 파일 직전 `CODEX_OPEN_WINDOW_US` 안에 시작해 아직 세션을 받지 않은 TUI 중
//!   가장 먼저 시작한 것(함께 뜬 TUI는 시작한 차례로 파일을 만든다), 없으면 앱을 켠 뒤 시작해 세션을 받지
//!   않은 TUI 중 가장 늦게 시작한 것, 없으면 세션을 받은 TUI가 없을 때 앱을 켜기 전 TUI 중 가장 늦게 시작한
//!   것, 그것도 없고 세션을 받은 TUI가 하나뿐이면 그 TUI의 `/new`·`/resume`(같은 pid로 낸다. 엔진이
//!   그 펫에 이어 붙인다). 어느 TUI인지 가릴 수 없으면 내지 않고 첫 hook에 맡긴다.
//! - Copilot: 세션을 열면 곧바로 `~/.copilot/session-state/<세션 id>/`에 `workspace.yaml`(`cwd:` 줄)과
//!   `inuse.<copilot pid>.lock`이 생긴다(끝나면 lock이 지워진다). `-p`도 같은 파일을 만들므로 그 pid의
//!   명령줄로 거른다.
//! - Antigravity: 첫 프롬프트 전에는 대화 id가 없다. 프로세스마다 `~/.gemini/antigravity-cli/crashes/
//!   crash_<agy pid>_<uuid>.log`가 생기고 정상 종료 때 지워진다. 키는 `pid-<pid>`로 두고, 첫 프롬프트의
//!   SessionStart(같은 agy pid)는 `TrackerConfig::rekey_by_pid`로 이 펫에 이어 붙는다.
//!
//! 비용: `POLL_MS`마다 폴더 셋의 mtime만 본다. 바뀐 폴더만 읽고, 앱을 켜기 전에 있던 항목은 무시한다.
//!
//! 다른 앱이 뒤에서 띄운 짧은 실행(2026-12-17 실측: Orca가 `~/Library/Application Support/orca/
//! rate-limit-pty-cwd`에서 pty로 agy를 5–7분마다 띄워 사용량을 읽는다)은 대화형처럼 보여도 펫을 만들지
//! 않는다. 앱 데이터 폴더(`is_app_data_dir`)에서 연 세션은 버리고, 찾은 세션은 `OPEN_GRACE_MS` 동안
//! 프로세스가 살아 있을 때만 낸다. 그 사이 같은 세션의 hook이 오면 엔진이 `take_held`로 곧바로 띄운다.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pet_core::event::{AgentId, SessionKey};

/// 세션 열림 감시를 켜는가. 끄려면 이것 하나만 `false`로 바꾼다(`default_sources`가 빈 목록을 준다).
pub const OPEN_WATCH_ENABLED: bool = true;
/// 폴더를 보는 간격.
pub const POLL_MS: u64 = 2_000;
/// 아직 풀 수 없는 항목(Copilot lock이 아직 없음, 프로세스를 아직 못 찾음)을 다시 보는 시간.
pub const PENDING_MS: u64 = 10_000;
/// 찾은 세션을 내기 전 프로세스가 살아 있는지 기다리는 시간. 그 안에 끝난 실행은 펫을 만들지 않는다.
/// 2026-12-17 실측(Orca agy 탐침 359번): 수명 중앙값 3.3초, 90%가 5.0초 안. 대화형 세션의 펫은 이만큼
/// 늦게 뜨지만 첫 hook이 오면 곧바로 뜬다.
pub const OPEN_GRACE_MS: u64 = 3_000;
/// 감시가 만든 SessionStart의 `source`.
pub const OPEN_SOURCE: &str = "busypets-open";
/// `workspace.yaml`에서 읽는 최대 바이트.
const HEAD_BYTES: usize = 4_096;
/// Codex: 파일 생성 시각보다 이만큼 늦게 시작한 프로세스까지 후보로 본다(시계 오차).
const START_SLACK_US: u64 = 1_000_000;
/// Codex: 파일보다 이만큼 안에 먼저 시작한 TUI를 "방금 띄운 TUI"로 본다(TUI는 시작하고 1초 안팎에 파일을
/// 만든다). 그 밖의 TUI는 신뢰 확인에 오래 머문 TUI나 앱을 켜기 전 TUI다.
const CODEX_OPEN_WINDOW_US: u64 = 10_000_000;
/// TUI가 아닌 `codex` 하위 명령(세션 파일을 만들지 않는다). `resume`·`fork`는 TUI다.
const CODEX_NON_TUI: [&str; 14] = [
    "exec",
    "e",
    "review",
    "login",
    "logout",
    "mcp",
    "mcp-server",
    "app-server",
    "completion",
    "apply",
    "a",
    "sandbox",
    "debug",
    "cloud",
];

/// 감시할 폴더 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenSource {
    pub agent: AgentId,
    pub dir: PathBuf,
}

/// 감시 폴더. 테스트와 e2e 확인은 `BUSYPETS_CODEX_SESSIONS`, `BUSYPETS_COPILOT_SESSIONS`,
/// `BUSYPETS_AGY_SESSIONS`로 폴더를 바꾼다. 그 밖에는 `CODEX_HOME`, `COPILOT_HOME`을 따른다.
pub fn default_sources(home: &Path, var: &dyn Fn(&str) -> Option<String>) -> Vec<OpenSource> {
    if !OPEN_WATCH_ENABLED {
        return Vec::new();
    }
    let var = |k: &str| var(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let codex = var("BUSYPETS_CODEX_SESSIONS").unwrap_or_else(|| {
        var("CODEX_HOME")
            .unwrap_or_else(|| home.join(".codex"))
            .join("tui-thread-reference-capabilities")
    });
    let copilot = var("BUSYPETS_COPILOT_SESSIONS").unwrap_or_else(|| {
        var("COPILOT_HOME")
            .unwrap_or_else(|| home.join(".copilot"))
            .join("session-state")
    });
    let agy = var("BUSYPETS_AGY_SESSIONS")
        .unwrap_or_else(|| home.join(".gemini").join("antigravity-cli").join("crashes"));
    vec![
        OpenSource {
            agent: AgentId::Codex,
            dir: codex,
        },
        OpenSource {
            agent: AgentId::Copilot,
            dir: copilot,
        },
        OpenSource {
            agent: AgentId::Antigravity,
            dir: agy,
        },
    ]
}

/// 감시가 쓰는 프로세스 조회. 앱이 macOS `proc_pidinfo`로 채운다.
pub trait OpenProcs: Send {
    /// 프로세스 시작 시각(UNIX epoch 마이크로초). 없거나 좀비면 None.
    fn start_us(&self, pid: u32) -> Option<u64>;
    fn cwd(&self, pid: u32) -> Option<PathBuf>;
    /// 명령줄(낱말을 공백으로 이은 것).
    fn args(&self, pid: u32) -> Option<String>;
    /// 공유 데몬(`app-server`)이 아닌 `codex` 프로세스의 pid.
    fn codex_tuis(&self) -> Vec<u32>;
}

/// 새로 열린 대화형 세션.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub key: SessionKey,
    pub cwd: PathBuf,
    /// 에이전트 프로세스(Codex는 데몬이 아니라 TUI).
    pub pid: u32,
    /// `pid`의 시작 시각(pid 재사용 판별).
    pub start_us: u64,
}

/// 앱이 자기 데이터를 두는 폴더(`~/Library/{Application Support,Caches,Containers,Group Containers}/…`,
/// `/Library/{Application Support,Caches}/…`) 안인가. 사람이 프로젝트를 여는 곳이 아니므로 이 cwd의
/// 에이전트 세션은 다른 앱이 뒤에서 띄운 실행으로 보고 펫을 만들지 않는다(감시와 hook 모두).
pub fn is_app_data_dir(cwd: &Path) -> bool {
    use std::path::Component;
    let parts: Vec<&std::ffi::OsStr> = cwd
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s),
            _ => None,
        })
        .collect();
    if !cwd.is_absolute() {
        return false;
    }
    // `/Library/…` 또는 `/Users/<이름>/Library/…`.
    let lib = match parts.as_slice() {
        [l, ..] if *l == "Library" => 0,
        [u, _, l, ..] if *u == "Users" && *l == "Library" => 2,
        _ => return false,
    };
    parts.get(lib + 1).is_some_and(|d| {
        [
            "Application Support",
            "Caches",
            "Containers",
            "Group Containers",
        ]
        .iter()
        .any(|n| d == n)
    })
}

/// `codex` 명령줄(낱말을 공백으로 이은 것)이 대화형 TUI인가. 실행 파일 다음의 첫 낱말(`-`로 시작하는
/// 옵션은 건너뛴다)이 TUI가 아닌 하위 명령이면 아니다. 공유 데몬(`app-server`)도 여기서 빠진다.
/// 값을 받는 옵션(`-m o3 exec`)의 값은 낱말로 보므로 그때는 TUI로 본다(전과 같다).
pub fn is_codex_tui_args(args: &str) -> bool {
    let first = args
        .split_whitespace()
        .skip(1)
        .find(|w| !w.starts_with('-'));
    !first.is_some_and(|w| CODEX_NON_TUI.contains(&w))
}

/// `8-4-4-4-12` 16진수 uuid인가.
pub fn is_uuid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// `crash_<pid>_<…>.log`의 pid.
pub fn parse_crash_name(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("crash_")?.strip_suffix(".log")?;
    rest.split_once('_')?.0.parse().ok()
}

/// `inuse.<pid>.lock`의 pid.
pub fn parse_inuse_lock(name: &str) -> Option<u32> {
    name.strip_prefix("inuse.")?
        .strip_suffix(".lock")?
        .parse()
        .ok()
}

/// 파일 앞 `max`바이트(UTF-8이 아닌 바이트는 바꾼다). 못 읽으면 None.
pub fn read_head(path: &Path, max: usize) -> Option<String> {
    let mut buf = Vec::with_capacity(max.min(HEAD_BYTES));
    File::open(path)
        .ok()?
        .take(max as u64)
        .read_to_end(&mut buf)
        .ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// `workspace.yaml`의 `cwd:` 값(절대 경로만).
pub fn workspace_cwd(text: &str) -> Option<PathBuf> {
    yaml_value(text, "cwd")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// 들여쓰기 없는 `key: value` 줄의 값.
fn yaml_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| {
        let v = l.strip_prefix(key)?.strip_prefix(':')?.trim();
        (!v.is_empty()).then_some(v)
    })
}

/// Copilot `-p`/`--prompt`(헤드리스)와 편집기가 띄운 런타임. VS Code의 Copilot 에이전트 호스트는
/// `copilot-runtime --headless --stdio`로 같은 `session-state`에 세션 폴더를 만들고, 처음에는
/// `workspace.yaml` 없이 잠금 파일만 둔다(실측 2026-12-19: cwd `/`인 펫이 떴다). 사용자가 터미널에서
/// 연 대화형 CLI가 아니므로 건너뛴다.
fn copilot_headless(args: &str) -> bool {
    args.split_whitespace().any(|w| {
        w == "-p"
            || w == "--prompt"
            || w.starts_with("--prompt=")
            || w == "--headless"
            || w == "--stdio"
            || w.rsplit('/').next() == Some("copilot-runtime")
    })
}

/// agy `-p`/`--print`/`--prompt`(헤드리스).
fn agy_headless(args: &str) -> bool {
    args.split_whitespace().any(|w| {
        ["-p", "--print", "--prompt"]
            .iter()
            .any(|f| w == *f || w.strip_prefix(f).is_some_and(|r| r.starts_with('=')))
    })
}

fn micros(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_micros() as u64)
}

/// 폴더 하나의 감시 상태.
struct Watched {
    src: OpenSource,
    mtime: Option<SystemTime>,
    /// 본 항목(풀었거나 버린 것). 폴더에서 사라지면 잊는다.
    seen: HashSet<String>,
    /// 아직 못 푼 항목 → 처음 본 시각.
    pending: HashMap<String, u64>,
}

/// 항목 하나를 풀어 본 결과.
enum Resolve {
    Open(Opened),
    /// 세션이 아니거나(헤드리스, 다른 클라이언트) 버린다.
    Skip,
    /// 나중에 다시 본다.
    Later,
}

/// 감시 폴더를 `POLL_MS`마다 보고 새 대화형 세션을 낸다.
pub struct OpenWatcher {
    watched: Vec<Watched>,
    procs: Box<dyn OpenProcs>,
    /// 감시를 만든 시각(이보다 먼저 생긴 항목은 무시한다).
    started_us: u64,
    last_poll_ms: Option<u64>,
    /// 이미 세션을 준 Codex TUI(pid → 시작 시각).
    claimed: HashMap<u32, u64>,
    /// 찾았지만 `OPEN_GRACE_MS`를 기다리는 세션과 처음 본 시각.
    held: Vec<(Opened, u64)>,
    /// 이번 폴더 보기에서 읽은 `codex_tuis`(프로세스 전체를 훑으므로 한 번만 읽는다).
    tuis: Option<Vec<u32>>,
}

impl OpenWatcher {
    /// 지금 있는 항목은 본 것으로 둔다(앱을 켜기 전 세션에는 펫을 만들지 않는다).
    pub fn new(sources: Vec<OpenSource>, procs: Box<dyn OpenProcs>) -> OpenWatcher {
        let watched = sources
            .into_iter()
            .map(|src| {
                let mtime = dir_mtime(&src.dir);
                let seen = list(&src.dir).into_iter().collect();
                Watched {
                    src,
                    mtime,
                    seen,
                    pending: HashMap::new(),
                }
            })
            .collect();
        OpenWatcher {
            watched,
            procs,
            started_us: micros(SystemTime::now()),
            last_poll_ms: None,
            claimed: HashMap::new(),
            held: Vec::new(),
            tuis: None,
        }
    }

    /// 기다리던 세션 중 `OPEN_GRACE_MS`가 지나도록 프로세스가 살아 있는 것을 돌려주고(부를 때마다),
    /// `POLL_MS`가 지났으면 폴더를 보고 새로 찾은 세션을 기다리게 둔다.
    pub fn poll(&mut self, now_ms: u64) -> Vec<Opened> {
        let mut out = self.release(now_ms);
        if self
            .last_poll_ms
            .is_some_and(|t| now_ms < t.saturating_add(POLL_MS))
        {
            return out;
        }
        self.last_poll_ms = Some(now_ms);
        let procs = &self.procs;
        self.claimed
            .retain(|pid, start| procs.start_us(*pid) == Some(*start));
        self.tuis = None;

        let mut found = Vec::new();
        for i in 0..self.watched.len() {
            let mtime = dir_mtime(&self.watched[i].src.dir);
            if mtime != self.watched[i].mtime {
                self.watched[i].mtime = mtime;
                let names = list(&self.watched[i].src.dir);
                let w = &mut self.watched[i];
                let now: HashSet<&String> = names.iter().collect();
                w.seen.retain(|n| now.contains(n));
                w.pending.retain(|n, _| now.contains(n));
                for n in names {
                    if !w.seen.contains(&n) && !w.pending.contains_key(&n) {
                        w.pending.insert(n, now_ms);
                    }
                }
            }
            // 생긴 차례로 푼다(Codex는 함께 뜬 TUI와 파일을 차례로 짝짓는다).
            let dir = &self.watched[i].src.dir;
            let mut names: Vec<(Option<u64>, String, u64)> = self.watched[i]
                .pending
                .iter()
                .map(|(n, t)| (born_us(&dir.join(n)), n.clone(), *t))
                .collect();
            names.sort();
            for (_, name, first) in names {
                let res = self.resolve(i, &name);
                let w = &mut self.watched[i];
                match res {
                    Resolve::Later if now_ms.saturating_sub(first) < PENDING_MS => continue,
                    Resolve::Open(o) => found.push((o, first)),
                    _ => {}
                }
                w.pending.remove(&name);
                w.seen.insert(name);
            }
        }
        self.held.extend(found);
        out.extend(self.release(now_ms));
        out
    }

    /// 기다리는 세션 중 그 키(또는 같은 에이전트의 같은 pid)의 것을 꺼낸다. 엔진이 hook을 받으면 불러
    /// 기다리지 않고 펫을 띄운다(hook이 왔으면 사람이 쓰는 세션이다).
    pub fn take_held(&mut self, key: &SessionKey, pid: Option<u32>) -> Option<Opened> {
        let i = self
            .held
            .iter()
            .position(|(o, _)| &o.key == key || (o.key.agent == key.agent && Some(o.pid) == pid))?;
        Some(self.held.remove(i).0)
    }

    /// 프로세스가 끝났으면(시작 시각이 다르면 pid 재사용) 버리고, `OPEN_GRACE_MS`가 지났으면 낸다.
    fn release(&mut self, now_ms: u64) -> Vec<Opened> {
        let procs = &self.procs;
        self.held
            .retain(|(o, _)| procs.start_us(o.pid) == Some(o.start_us));
        let (ready, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.held)
            .into_iter()
            .partition(|(_, since)| now_ms.saturating_sub(*since) >= OPEN_GRACE_MS);
        self.held = wait;
        ready.into_iter().map(|(o, _)| o).collect()
    }

    fn resolve(&mut self, i: usize, name: &str) -> Resolve {
        let src = self.watched[i].src.clone();
        let path = src.dir.join(name);
        // 감시보다 먼저 생긴 항목(앱을 켜는 사이에 생긴 것 포함)은 무시한다.
        let born = born_us(&path);
        match born {
            Some(b) if b >= self.started_us => {}
            Some(_) => return Resolve::Skip,
            None => return Resolve::Skip,
        }
        let born = born.unwrap_or(0);
        let res = match src.agent {
            AgentId::Codex => self.resolve_codex(name, born),
            AgentId::Copilot => self.resolve_copilot(name, &path),
            AgentId::Antigravity => self.resolve_agy(name),
            AgentId::Claude => Resolve::Skip,
        };
        match res {
            Resolve::Open(o) if is_app_data_dir(&o.cwd) => Resolve::Skip,
            r => r,
        }
    }

    fn resolve_codex(&mut self, name: &str, born_us: u64) -> Resolve {
        if !is_uuid(name) {
            return Resolve::Skip;
        }
        let tuis = match &self.tuis {
            Some(t) => t.clone(),
            None => {
                let t = self.procs.codex_tuis();
                self.tuis = Some(t.clone());
                t
            }
        };
        let limit = born_us.saturating_add(START_SLACK_US);
        type Tuis = Vec<(u32, u64)>;
        let (claimed, unclaimed): (Tuis, Tuis) = tuis
            .into_iter()
            .filter_map(|p| Some((p, self.procs.start_us(p)?)))
            .filter(|(_, s)| *s <= limit)
            .partition(|(p, s)| self.claimed.get(p) == Some(s));
        let fresh = born_us.saturating_sub(CODEX_OPEN_WINDOW_US);
        let best = unclaimed
            .iter()
            .filter(|(_, s)| *s >= fresh)
            .min_by_key(|(_, s)| *s)
            .or_else(|| {
                // 방금 띄운 TUI가 없다: 앱을 켠 뒤 시작해 아직 세션이 없는 TUI(신뢰 확인에 오래 머묾).
                let started = self.started_us;
                unclaimed
                    .iter()
                    .filter(|(_, s)| *s >= started)
                    .max_by_key(|(_, s)| *s)
            })
            .or_else(|| {
                // 앱을 켜기 전 TUI(세션을 받은 TUI가 없을 때만), 아니면 세션을 받은 TUI 하나의
                // `/new`·`/resume`. 둘 다 있거나 세션을 받은 TUI가 여럿이면 가릴 수 없다.
                match (unclaimed.is_empty(), claimed.as_slice()) {
                    (false, []) => unclaimed.iter().max_by_key(|(_, s)| *s),
                    (true, [one]) => Some(one),
                    _ => None,
                }
            })
            .copied();
        let Some((pid, start_us)) = best else {
            return if unclaimed.is_empty() && claimed.is_empty() {
                Resolve::Later
            } else {
                Resolve::Skip
            };
        };
        let Some(cwd) = self.procs.cwd(pid) else {
            return Resolve::Later;
        };
        self.claimed.insert(pid, start_us);
        Resolve::Open(Opened {
            key: SessionKey {
                agent: AgentId::Codex,
                id: name.to_string(),
            },
            cwd,
            pid,
            start_us,
        })
    }

    fn resolve_copilot(&self, name: &str, dir: &Path) -> Resolve {
        if !is_uuid(name) || !dir.is_dir() {
            return Resolve::Skip;
        }
        let Some(pid) = list(dir).iter().find_map(|n| parse_inuse_lock(n)) else {
            return Resolve::Later;
        };
        let head = read_head(&dir.join("workspace.yaml"), HEAD_BYTES).unwrap_or_default();
        if yaml_value(&head, "client_name").is_some_and(|c| c != "github/cli") {
            return Resolve::Skip;
        }
        self.process(
            AgentId::Copilot,
            name,
            pid,
            workspace_cwd(&head),
            copilot_headless,
        )
    }

    fn resolve_agy(&self, name: &str) -> Resolve {
        let Some(pid) = parse_crash_name(name) else {
            return Resolve::Skip;
        };
        self.process(
            AgentId::Antigravity,
            &format!("pid-{pid}"),
            pid,
            None,
            agy_headless,
        )
    }

    /// pid가 살아 있고 헤드리스가 아니면 세션. cwd가 없으면 프로세스의 현재 폴더.
    fn process(
        &self,
        agent: AgentId,
        id: &str,
        pid: u32,
        cwd: Option<PathBuf>,
        headless: fn(&str) -> bool,
    ) -> Resolve {
        let (Some(start_us), Some(args)) = (self.procs.start_us(pid), self.procs.args(pid)) else {
            return Resolve::Later;
        };
        if headless(&args) {
            return Resolve::Skip;
        }
        let Some(cwd) = cwd.or_else(|| self.procs.cwd(pid)) else {
            return Resolve::Later;
        };
        Resolve::Open(Opened {
            key: SessionKey {
                agent,
                id: id.to_string(),
            },
            cwd,
            pid,
            start_us,
        })
    }
}

/// 항목이 생긴 시각(없으면 수정 시각).
fn born_us(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()
        .and_then(|m| m.created().or_else(|_| m.modified()).ok())
        .map(micros)
}

fn dir_mtime(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir).ok()?.modified().ok()
}

fn list(dir: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect()
}
