//! 앱을 다시 켜도(업데이트, 종료 뒤 실행) 열려 있는 세션의 펫을 이어 간다. 끝낼 때 세션을 데이터 폴더에
//! 저장하고, 켤 때 에이전트 프로세스가 그대로 살아 있는 것만 되살린다. 충돌과 수정 범위는 저장하지 않는다.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use pet_core::session::SavedSession;
use serde::{Deserialize, Serialize};

use super::state::Track;
use super::{Engine, lock};

/// 저장한 세션 하나와 그 에이전트 프로세스.
#[derive(Serialize, Deserialize)]
struct Saved {
    session: SavedSession,
    interactive: Option<bool>,
    pid: u32,
    /// `pid`의 시작 시각(pid 재사용 판별).
    start_us: u64,
}

impl Engine {
    fn saved_path(&self) -> PathBuf {
        self.data_dir.join("sessions.json")
    }

    /// 생존을 확인하는 세션을 저장한다(스레드를 멈춘 뒤 부른다). 프로세스를 모르는 세션은 다시 켰을 때
    /// 살아 있는지 알 수 없으므로 뺀다. `with_alive`가 없으면(`serve`) 아무것도 하지 않는다.
    pub(crate) fn save_sessions(&self) {
        if self.alive.is_none() {
            return;
        }
        // 마지막 tick 뒤에 생긴 세션의 프로세스도 정한다.
        self.check_alive();
        let saved: Vec<Saved> = {
            let st = lock(&self.state);
            st.tracker
                .save()
                .into_iter()
                .filter_map(|session| {
                    let t = st.track.get(&session.key)?;
                    Some(Saved {
                        interactive: st.interactive.get(&session.key).copied().flatten(),
                        pid: t.pid,
                        start_us: t.start?,
                        session,
                    })
                })
                .collect()
        };
        if let Err(e) = self.write_saved(&saved) {
            eprintln!("{}: cannot save sessions: {e}", self.app_name);
        }
    }

    fn write_saved(&self, saved: &[Saved]) -> io::Result<()> {
        let path = self.saved_path();
        let tmp = path.with_extension("json.tmp");
        let _ = std::fs::remove_file(&tmp);
        // 작업 폴더 경로가 들어 있으므로 사용자만 읽게 한다.
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(&serde_json::to_vec(saved)?)?;
        std::fs::rename(&tmp, &path)
    }

    /// 저장한 세션을 되살린다(이벤트 큐에서, 첫 이벤트보다 먼저). 파일은 한 번만 쓰고 지운다.
    pub(super) fn restore_sessions(&self, now_ms: u64) {
        let Some(alive) = &self.alive else {
            return;
        };
        let path = self.saved_path();
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        let _ = std::fs::remove_file(&path);
        let saved: Vec<Saved> = match serde_json::from_slice(&bytes) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{}: ignoring saved sessions: {e}", self.app_name);
                return;
            }
        };
        for s in saved {
            if alive(s.pid) != Some(s.start_us) {
                continue;
            }
            let key = s.session.key.clone();
            let cwd = s.session.cwd().to_path_buf();
            let repo = self.repo_lookup(&cwd, now_ms);
            let mut st = lock(&self.state);
            for alias in &s.session.aliases {
                st.aliases.insert(alias.clone(), key.clone());
            }
            st.tracker.restore(s.session);
            st.agent_pid.insert(key.clone(), s.pid);
            st.interactive.insert(key.clone(), s.interactive);
            if let Some(r) = &repo {
                st.cwd_repo.insert(cwd, r.clone());
            }
            st.session_repo.insert(key.clone(), repo);
            st.track.insert(
                key,
                Track {
                    pid: s.pid,
                    start: Some(s.start_us),
                    misses: 0,
                },
            );
        }
    }
}
