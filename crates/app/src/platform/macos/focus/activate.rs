//! 앱 활성화(마지막 방법) (계획 4 Task 7a).
//!
//! `NSRunningApplication activateWithOptions:`를 메인 스레드에서 부른다. 작업 스레드는 요청을 채널로 넘기고
//! 답을 기다린다([`MainActivator`]). 메인 스레드는 `OverlayView::tick`에서 [`ActivationInbox::serve`]로 처리한다.
//! busypets는 accessory 앱이고 오버레이 패널은 key가 되지 않으므로, 활성화되는 것은 에이전트의 앱뿐이다.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};
use objc2_foundation::NSString;

use crate::focus::{AppRef, FocusError, FocusTarget, Focuser, Method, activation_target};

/// 메인 스레드의 답을 기다리는 시간. 메인 스레드는 펫이 있는 동안 33–250ms마다 `tick`을 돈다.
const MAIN_WAIT: Duration = Duration::from_secs(2);

type Request = (AppRef, Sender<bool>);

/// 작업 스레드 쪽: 활성화를 메인 스레드에 맡긴다.
#[derive(Clone)]
pub struct MainActivator {
    tx: Sender<Request>,
}

/// 메인 스레드 쪽: 쌓인 활성화 요청을 처리한다.
pub struct ActivationInbox {
    rx: Receiver<Request>,
}

pub fn channel() -> (MainActivator, ActivationInbox) {
    let (tx, rx) = mpsc::channel();
    (MainActivator { tx }, ActivationInbox { rx })
}

impl MainActivator {
    /// 앱을 활성화한다(메인 스레드에서). 실행 중인 앱이 없거나 시스템이 거절하면 Err.
    pub fn activate(&self, app: &AppRef) -> Result<(), FocusError> {
        let (reply, answer) = mpsc::channel();
        self.tx
            .send((app.clone(), reply))
            .map_err(|_| FocusError::Failed("overlay is gone".into()))?;
        match answer.recv_timeout(MAIN_WAIT) {
            Ok(true) => Ok(()),
            Ok(false) => Err(FocusError::Failed(format!("could not activate {app:?}"))),
            Err(_) => Err(FocusError::Failed("main thread did not answer".into())),
        }
    }
}

impl ActivationInbox {
    pub fn serve(&self, _mtm: MainThreadMarker) {
        while let Ok((app, reply)) = self.rx.try_recv() {
            let _ = reply.send(activate_now(&app));
        }
    }
}

fn running(app: &AppRef) -> Option<Retained<NSRunningApplication>> {
    if let Some(pid) = app.pid
        && let Some(r) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)
    {
        return Some(r);
    }
    let bundle = NSString::from_str(app.bundle_id.as_deref()?);
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&bundle)
        .iter()
        .find(|r| !r.isTerminated())
}

fn activate_now(app: &AppRef) -> bool {
    running(app).is_some_and(|r| r.activateWithOptions(NSApplicationActivationOptions::empty()))
}

/// 설치된 앱 번들 경로(LaunchServices). 앱 안의 CLI를 절대 경로로 찾을 때 쓴다.
pub fn app_bundle_path(bundle_id: &str) -> Option<PathBuf> {
    let ws = NSWorkspace::sharedWorkspace();
    let url = ws.URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;
    Some(PathBuf::from(url.path()?.to_string()))
}

/// 실행 중인 앱(pid)의 번들 경로.
pub fn running_bundle_path(pid: u32) -> Option<PathBuf> {
    let r = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)?;
    Some(PathBuf::from(r.bundleURL()?.path()?.to_string()))
}

/// 마지막 방법: 프로세스 사슬의 GUI 앱(없으면 환경 변수로 본 터미널 번들)을 활성화한다.
pub struct ActivateFocuser {
    pub main: MainActivator,
}

impl Focuser for ActivateFocuser {
    fn method(&self) -> Method {
        Method::Activate
    }

    fn focus(&self, t: &FocusTarget) -> Result<(), FocusError> {
        let app = activation_target(t).ok_or(FocusError::NotFound)?;
        self.main.activate(&app)
    }
}
