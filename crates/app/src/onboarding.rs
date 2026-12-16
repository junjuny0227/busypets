//! 첫 실행과 에이전트 연결 (계획 4 Task 9).
//!
//! hook은 앱이 `/Applications`(또는 `~/Applications`) 안에서 translocation 없이 실행 중일 때만
//! 등록한다(Global Constraints). 그 밖의 위치에서는 Finder로 옮기라는 안내만 하고, 설정 파일은
//! 건드리지 않는다. 판단(`launch_place`, `onboarding_plan`, `apply_choice`)은 순수 함수이고,
//! 설치(`connect`, `apply_reinstall`, `disconnect_all`)는 연결부(계획 2)의 `install`·`uninstall`을
//! 그대로 부른다. hook 명령 형식은 계획 2의 `hook_cmd`가 정한다.

use std::path::{Component, Path, PathBuf};

use pet_agents::{AgentError, Connector, all_connectors};
use pet_core::event::AgentId;
use pet_engine::AppConfig;

use crate::l10n::{Lang, Msg, tr};
use crate::ui::menu_model::AgentRow;

/// 앱이 실행된 곳.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchPlace {
    /// `/Applications/` 또는 `<home>/Applications/` 아래의 `.app` 안.
    Applications,
    /// 경로에 `/AppTranslocation/`가 있다(위치와 상관없이).
    Translocated,
    /// 그 밖(dmg 볼륨, 다운로드 폴더, 개발 빌드). 실행 파일 경로를 담는다.
    Elsewhere(PathBuf),
}

impl LaunchPlace {
    /// 에이전트를 연결(hook 등록)해도 되는 곳인가. 로그인 항목도 같은 조건이다.
    pub fn can_connect(&self) -> bool {
        matches!(self, LaunchPlace::Applications)
    }
}

/// 실행 파일 경로로 앱 위치를 정한다. 경로 문자열만 본다(`SecTranslocateIsTranslocatedURL`은
/// 비공개 API이고, 계획 1의 모든 경우에 문자열 검사와 결과가 같았다).
pub fn launch_place(exe: &Path, home: &Path) -> LaunchPlace {
    // translocation은 위치 검사보다 먼저 본다(스크립트로 복사한 사본은 /Applications 안에서도
    // translocation된다).
    if exe
        .components()
        .any(|c| c == Component::Normal(std::ffi::OsStr::new("AppTranslocation")))
    {
        return LaunchPlace::Translocated;
    }
    for root in [PathBuf::from("/Applications"), home.join("Applications")] {
        if let Ok(rest) = exe.strip_prefix(&root)
            && inside_app_bundle(rest)
        {
            return LaunchPlace::Applications;
        }
    }
    LaunchPlace::Elsewhere(exe.to_path_buf())
}

/// 경로에 `.app` 성분이 있는가(번들 안의 실행 파일).
pub fn inside_app_bundle(path: &Path) -> bool {
    path.components().any(|c| match c {
        Component::Normal(n) => Path::new(n).extension().is_some_and(|e| e == "app"),
        _ => false,
    })
}

/// 시작할 때 할 일.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Onboarding {
    /// hook도 로그인 항목도 건드리지 않고 Finder로 옮기라고 안내한다.
    MoveToApplications,
    /// 첫 실행: 감지된 에이전트와 바꿀 설정 파일을 보여 주고 고르게 한다.
    AskToConnect {
        agents: Vec<AgentId>,
        files: Vec<PathBuf>,
        turn_on_login: bool,
    },
    /// 앱 위치가 바뀌었다: 연결된 에이전트를 조용히 다시 설치한다.
    Reinstall {
        agents: Vec<AgentId>,
        /// 다시 설치한 뒤 안내(`agent_note`)를 알림창으로 보여 줄 에이전트.
        notes: Vec<AgentId>,
    },
    Nothing,
}

/// 시작할 때 할 일을 정한다. `stale`은 `has_entries && !is_installed(home, exe)`인 에이전트
/// ([`stale_agents`]), `home`은 바꿀 설정 파일 경로를 만들 때만 쓴다.
pub fn onboarding_plan(
    place: &LaunchPlace,
    cfg: &AppConfig,
    agents: &[AgentRow],
    stale: &[AgentId],
    home: &Path,
) -> Onboarding {
    if !place.can_connect() {
        return Onboarding::MoveToApplications;
    }
    if !cfg.onboarded {
        let detected: Vec<AgentId> = agents.iter().filter(|a| a.detected).map(|a| a.id).collect();
        let files = all_connectors()
            .into_iter()
            .filter(|c| detected.contains(&c.id()))
            .flat_map(|c| c.config_files(home))
            .collect();
        return Onboarding::AskToConnect {
            agents: detected,
            files,
            // 연결하지 않아도 Applications이면 로그인 항목은 켠다(스펙 9.2 "기본으로 켜고").
            turn_on_login: true,
        };
    }
    if stale.is_empty() {
        return Onboarding::Nothing;
    }
    let notes = stale
        .iter()
        .copied()
        .filter(|&id| match agents.iter().find(|a| a.id == id) {
            Some(row) => row.has_note,
            None => connector(id).post_install_note().is_some(),
        })
        .collect();
    Onboarding::Reinstall {
        agents: stale.to_vec(),
        notes,
    }
}

/// 앱 시작 때의 [`onboarding_plan`]. 설정 파일을 읽지 못해 기본값으로 도는 중이면(`config_error`) 첫 실행으로
/// 보지 않는다: 첫 실행 알림, 로그인 항목 켜기, `onboarded` 저장을 하지 않는다(깨진 파일의 `onboarded`는 알 수
/// 없다). 앱을 옮긴 뒤의 다시 설치와 옮기기 안내는 그대로 한다.
pub fn startup_plan(
    place: &LaunchPlace,
    cfg: &AppConfig,
    config_error: bool,
    agents: &[AgentRow],
    stale: &[AgentId],
    home: &Path,
) -> Onboarding {
    if config_error {
        let assumed = AppConfig {
            onboarded: true,
            ..cfg.clone()
        };
        return onboarding_plan(place, &assumed, agents, stale, home);
    }
    onboarding_plan(place, cfg, agents, stale, home)
}

/// 첫 실행 알림에서 체크한 에이전트만 남긴다(계획의 순서대로). 첫 실행 계획이 아니면 빈 목록.
pub fn apply_choice(plan: &Onboarding, chosen: &[AgentId]) -> Vec<AgentId> {
    match plan {
        Onboarding::AskToConnect { agents, .. } => agents
            .iter()
            .copied()
            .filter(|id| chosen.contains(id))
            .collect(),
        _ => Vec::new(),
    }
}

/// 우리 hook 항목이 있지만 지금 실행 파일 경로가 아닌 에이전트(앱을 옮긴 경우).
pub fn stale_agents(home: &Path, exe: &Path) -> Vec<AgentId> {
    all_connectors()
        .into_iter()
        .filter(|c| c.has_entries(home) && !c.is_installed(home, exe))
        .map(|c| c.id())
        .collect()
}

fn connector(agent: AgentId) -> Box<dyn Connector> {
    all_connectors()
        .into_iter()
        .find(|c| c.id() == agent)
        .expect("모든 AgentId에 연결부가 있다")
}

/// 에이전트 하나를 연결한다. `launch_place`가 Applications일 때만 부른다.
/// 돌려주는 값은 사용자에게 보여 줄 안내(`agent_note`)가 있는가.
pub fn connect(agent: AgentId, exe: &Path, home: &Path) -> Result<bool, AgentError> {
    let c = connector(agent);
    c.install(home, exe)?;
    Ok(c.post_install_note().is_some())
}

/// `Reinstall` 계획만 실행한다(다른 계획은 아무것도 하지 않는다). 실패한 에이전트와 오류를 돌려준다.
pub fn apply_reinstall(plan: &Onboarding, exe: &Path, home: &Path) -> Vec<(AgentId, AgentError)> {
    let Onboarding::Reinstall { agents, .. } = plan else {
        return Vec::new();
    };
    agents
        .iter()
        .filter_map(|&id| connect(id, exe, home).err().map(|e| (id, e)))
        .collect()
}

/// 모든 에이전트에서 우리 hook 항목을 지운다. 실패한 에이전트와 오류를 돌려준다.
/// 로그인 항목 끄기(`unregister`)는 조립 쪽(Task 11)이 함께 한다.
pub fn disconnect_all(home: &Path) -> Vec<(AgentId, AgentError)> {
    all_connectors()
        .into_iter()
        .filter_map(|c| c.uninstall(home).err().map(|e| (c.id(), e)))
        .collect()
}

/// 첫 실행 알림의 제목과 본문. 본문에는 메뉴바 오버플로(`≪`) 안내가 들어간다.
pub fn first_run_text(lang: Lang) -> (&'static str, String) {
    (
        tr(Msg::FirstRunTitle, lang),
        format!(
            "{}\n\n{}",
            tr(Msg::FirstRunBody, lang),
            tr(Msg::MenubarOverflowHint, lang)
        ),
    )
}

/// 첫 실행인데 감지된 에이전트가 없을 때의 본문(`≪` 안내 포함).
pub fn first_run_no_agents_text(lang: Lang) -> String {
    format!(
        "{}\n\n{}",
        tr(Msg::FirstRunNoAgents, lang),
        tr(Msg::MenubarOverflowHint, lang)
    )
}

/// 응용 프로그램 폴더 밖에서 열렸을 때의 알림 제목과 본문(Finder 드래그만 안내한다).
pub fn move_text(lang: Lang) -> (&'static str, &'static str) {
    (tr(Msg::MoveTitle, lang), tr(Msg::MoveBody, lang))
}

/// 첫 실행 알림의 체크박스 문구: `이름 — 설정 파일, …`(홈 경로는 `~`로 줄인다).
pub fn checkbox_label(agent: AgentId, name: &str, home: &Path) -> String {
    let files: Vec<String> = connector(agent)
        .config_files(home)
        .iter()
        .map(|p| match p.strip_prefix(home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => p.display().to_string(),
        })
        .collect();
    format!("{name} — {}", files.join(", "))
}

/// 알림창으로 실행한 결과. 설정 저장(`onboarded = true`)과 로그인 항목 켜기는 조립 쪽이 한다.
#[derive(Debug, Default)]
pub struct Outcome {
    /// 연결(또는 다시 설치)에 성공한 에이전트.
    pub connected: Vec<AgentId>,
    pub errors: Vec<(AgentId, AgentError)>,
    /// `onboarded = true`를 저장할지(첫 실행 알림을 닫았으면 어느 버튼이든 true).
    pub mark_onboarded: bool,
    pub turn_on_login: bool,
}

/// 계획대로 알림창을 띄우고 연결한다(메인 스레드). 엔진 스레드는 그동안에도 hook에 답한다.
#[cfg(target_os = "macos")]
pub fn present(
    plan: &Onboarding,
    agents: &[AgentRow],
    exe: &Path,
    home: &Path,
    lang: Lang,
) -> Outcome {
    use crate::l10n::{agent_note, fill};
    use crate::platform::macos::alert;

    let name_of = |id: AgentId| match agents.iter().find(|a| a.id == id) {
        Some(row) => row.name,
        None => connector(id).display_name(),
    };
    let show_note = |id: AgentId, title: Msg| {
        if let Some(note) = agent_note(id, lang) {
            alert::inform(&fill(tr(title, lang), &[("agent", name_of(id))]), note);
        }
    };
    let show_errors = |errors: &[(AgentId, AgentError)]| {
        for (id, e) in errors {
            let title = fill(
                tr(Msg::ConnectFailedTitle, lang),
                &[("agent", name_of(*id))],
            );
            alert::inform(&title, &e.to_string());
        }
    };

    let mut out = Outcome::default();
    match plan {
        Onboarding::Nothing => {}
        Onboarding::MoveToApplications => {
            let (title, body) = move_text(lang);
            alert::inform(title, body);
        }
        Onboarding::Reinstall { agents: ids, notes } => {
            out.errors = apply_reinstall(plan, exe, home);
            out.connected = ids
                .iter()
                .copied()
                .filter(|id| !out.errors.iter().any(|(e, _)| e == id))
                .collect();
            show_errors(&out.errors);
            for &id in notes.iter().filter(|id| out.connected.contains(id)) {
                show_note(id, Msg::ReinstalledNoteTitle);
            }
        }
        Onboarding::AskToConnect {
            agents: ids,
            turn_on_login,
            ..
        } => {
            out.mark_onboarded = true;
            out.turn_on_login = *turn_on_login;
            let (title, body) = first_run_text(lang);
            if ids.is_empty() {
                alert::inform(title, &first_run_no_agents_text(lang));
                return out;
            }
            let options: Vec<(String, bool)> = ids
                .iter()
                .map(|&id| (checkbox_label(id, name_of(id), home), true))
                .collect();
            let buttons = [tr(Msg::ConnectButton, lang), tr(Msg::LaterButton, lang)];
            let (button, checked) = alert::ask_with_options(title, &body, &buttons, &options);
            if button != 0 {
                return out;
            }
            let chosen: Vec<AgentId> = ids
                .iter()
                .zip(&checked)
                .filter_map(|(&id, &on)| on.then_some(id))
                .collect();
            for id in apply_choice(plan, &chosen) {
                match connect(id, exe, home) {
                    Ok(has_note) => {
                        out.connected.push(id);
                        if has_note {
                            show_note(id, Msg::ConnectedNoteTitle);
                        }
                    }
                    Err(e) => out.errors.push((id, e)),
                }
            }
            show_errors(&out.errors);
        }
    }
    out
}
