//! 전역 단축키(펫 숨기기 ⌥⌘P, 기다리는 에이전트로 가기 ⇧⌥⌘P)와 방해 금지 (계획 4 Task 10).
//!
//! 방해 금지(30분)는 `dnd_until_ms = now + 30분`을 설정에 저장해 펫만 숨긴다. 메뉴바는 남고,
//! 에이전트 충돌 경고 설정(`conflict_warnings`)은 건드리지 않는다(안전에 관한 것이므로, 스펙 8-8).
//! 엔진은 경고를 보낼 때 `conflict_warnings`만 보고 `dnd_until_ms`는 보지 않는다. 앱을 다시 켜도
//! 설정 파일의 시각으로 남은 시간을 지키고, 시간이 지나면 `expire_dnd`가 지운다.

use pet_engine::AppConfig;

/// 방해 금지 길이(30분).
pub const DND_MS: u64 = 1_800_000;

/// 방해 금지가 지금 켜져 있는가.
pub fn dnd_active(cfg: &AppConfig, now_ms: u64) -> bool {
    cfg.dnd_until_ms.is_some_and(|until| now_ms < until)
}

/// 메뉴 "방해 금지 (30분)": 켜져 있으면 끄고, 아니면 지금부터 30분을 건다.
pub fn toggle_dnd(cfg: &mut AppConfig, now_ms: u64) {
    cfg.dnd_until_ms = if dnd_active(cfg, now_ms) {
        None
    } else {
        Some(now_ms + DND_MS)
    };
}

/// 끝난 방해 금지를 지운다. 바뀌었으면 true(조립 쪽이 설정을 저장한다).
pub fn expire_dnd(cfg: &mut AppConfig, now_ms: u64) -> bool {
    if cfg.dnd_until_ms.is_some() && !dnd_active(cfg, now_ms) {
        cfg.dnd_until_ms = None;
        return true;
    }
    false
}

/// 펫을 숨기는가. `hidden`은 펫 숨기기(⌥⌘P, 메뉴)의 토글 값이다.
pub fn pets_hidden(hidden: bool, cfg: &AppConfig, now_ms: u64) -> bool {
    hidden || dnd_active(cfg, now_ms)
}

/// 전역 단축키가 하는 일.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyAction {
    /// 펫 숨기기(⌥⌘P).
    HidePets,
    /// 기다리는 에이전트로 가기(⇧⌥⌘P).
    JumpWaiting,
}

#[cfg(target_os = "macos")]
pub use macos::Hotkeys;

#[cfg(target_os = "macos")]
mod macos {
    use global_hotkey::hotkey::{Code, HotKey, Modifiers};
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

    use super::HotkeyAction;
    use crate::brand::APP_NAME;

    /// 등록된 전역 단축키. 놓으면(drop) 모두 풀린다.
    pub struct Hotkeys {
        manager: Option<GlobalHotKeyManager>,
        keys: Vec<(HotKey, HotkeyAction)>,
    }

    impl Hotkeys {
        /// 메인 스레드에서 이벤트 루프가 돈 뒤(`StartCause::Init`) 부른다. 다른 앱이 이미 쓰고 있는 등
        /// 등록에 실패한 단축키만 빠지고([`Hotkeys::has`]), 조립 쪽은 메뉴에서 그 단축키 표시를 지운다.
        pub fn register() -> Hotkeys {
            let manager = GlobalHotKeyManager::new()
                .inspect_err(|e| eprintln!("{APP_NAME}: hotkeys: {e}"))
                .ok();
            // META는 macOS의 ⌘다(global-hotkey 0.11에서 SUPER는 deprecated).
            let hide = Modifiers::ALT | Modifiers::META;
            let mut keys = Vec::new();
            for (mods, action) in [
                (hide, HotkeyAction::HidePets),
                (hide | Modifiers::SHIFT, HotkeyAction::JumpWaiting),
            ] {
                let key = HotKey::new(Some(mods), Code::KeyP);
                match manager.as_ref().map(|m| m.register(key)) {
                    Some(Ok(())) => keys.push((key, action)),
                    None => {}
                    Some(Err(e)) => eprintln!("{APP_NAME}: hotkey {action:?}: {e}"),
                }
            }
            Hotkeys { manager, keys }
        }

        /// 그 단축키를 등록했는가.
        pub fn has(&self, action: HotkeyAction) -> bool {
            self.keys.iter().any(|(_, a)| *a == action)
        }

        /// 단축키를 누를 때마다(놓을 때는 아님) `f`를 부른다. `f`는 이벤트 루프로 넘기기만 한다
        /// (`EventLoopProxy::send_event`). `global-hotkey`는 처리기를 하나만 받으므로 여기서 id로 가른다.
        pub fn set_handler<F: Fn(HotkeyAction) + Send + Sync + 'static>(&self, f: F) {
            let ids: Vec<(u32, HotkeyAction)> =
                self.keys.iter().map(|(k, a)| (k.id(), *a)).collect();
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state() == HotKeyState::Pressed
                    && let Some((_, action)) = ids.iter().find(|(id, _)| *id == e.id())
                {
                    f(*action);
                }
            }));
        }
    }

    impl Drop for Hotkeys {
        fn drop(&mut self) {
            if let Some(manager) = &self.manager {
                for (key, _) in &self.keys {
                    let _ = manager.unregister(*key);
                }
            }
        }
    }
}
