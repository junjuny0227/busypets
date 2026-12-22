# 소리 알림과 기다리는 에이전트로 가기 구현 계획

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 승인 대기와 완료를 소리로 알리고, 단축키 하나로 기다리는 에이전트 창을 앞으로 가져온다.

**Architecture:** "소리를 낼지"와 "어디로 갈지"는 새 파일 `attention.rs`의 순수 함수가 정한다. `app.rs`가 snapshot을 받을 때 묻고, 소리 재생과 맨 앞 앱 조회만 `platform/macos/sound.rs`가 한다. 창 가져오기는 펫 클릭이 쓰는 `FocusWorker`를 그대로 쓴다.

**Tech Stack:** Rust 2024, objc2-app-kit(`NSSound`, `NSWorkspace`), global-hotkey.

**Spec:** `docs/superpowers/specs/2026-12-22-sound-and-jump-design.md`(승인 2026-12-22)

## Global Constraints

- 설정 키 `sounds`, 기본 `false`. 소리 이름은 승인 대기 `Ping`, 완료 `Glass`. 단축키는 `⇧⌥⌘P`.
- `pet-core`는 바꾸지 않는다. 새 타이머로 가만히 있을 때 CPU를 더 쓰지 않는다.
- 문구는 `l10n.rs`에 한국어와 영어로 둔다. 커밋과 푸시는 사용자가 요청할 때 한다.

## Review Focus

- 앱을 다시 켜 되살린 대기·완료: 울리지 않는다(시작 시각이 앱 시작보다 앞).
- 소리를 끈 동안 시작된 대기: 켜도 뒤늦게 울리지 않는다.
- `/clear`로 세션 키가 바뀐 같은 완료: 다시 울리지 않는다.
- 펫을 숨긴 채 단축키: 1초 넘게 늦지 않고 창이 온다.
- 단축키 하나만 등록에 실패: 다른 하나는 그대로 동작한다.

### Task 1: 판단 규칙(`attention.rs`)

**Files:** Create `crates/app/src/attention.rs`, `crates/app/tests/attention.rs`; Modify `crates/app/src/lib.rs`, `crates/pet-engine/src/{ack,lib}.rs`

**Interfaces:** Produces
`enum Chime { Waiting, Done }`, `ChimeWatch::new(started_ms: u64)`,
`ChimeWatch::on_snapshot(&mut self, snap: &Snapshot, silent: bool, front: impl FnOnce() -> Option<ActiveApp>) -> Option<Chime>`,
`jump_target(&Snapshot) -> Option<&SessionView>`, `pet_engine::runs_in(&SessionInfo, &ActiveApp) -> bool`

- [x] 실패하는 테스트: 새 대기·완료에 한 번, 대기 우선, 충돌에 가려도, 되살린 세션, 조용한 동안, 키 바뀜, 앞 앱(세션 하나/여럿), 숨은 세션, 갈 곳 고르기
- [x] `cargo test -p busypets --test attention`이 `attention` 없음으로 실패
- [x] 구현: 앞 snapshot의 `(Chime, 시작 시각)` 집합과 비교한다(세션 키로 비교하지 않는다)
- [x] 같은 명령 통과

### Task 2: 설정·메뉴 항목

**Files:** Modify `crates/pet-engine/src/config.rs`, `crates/app/src/l10n.rs`, `crates/app/src/ui/{settings_model,menu_model}.rs`; Test `crates/app/tests/{settings_model,menu_model,dnd}.rs`

**Interfaces:** Produces `AppConfig.sounds`, `SettingsAction::Sounds(bool)`, `SettingsView.sounds`, `MenuId::JumpWaiting`(키 `jump-waiting`), `UiState.jump_hotkey_ok`, `Msg::{Sounds, JumpWaiting, JumpWaitingHotkey}`

- [x] 실패하는 테스트: `sounds` 저장·읽기와 기본 꺼짐, 동작이 그 키만 바꿈, 메뉴 순서와 갈 곳이 없으면 `enabled: false`, 단축키 표시
- [x] 구현 뒤 `cargo test -p busypets -p pet-engine` 통과

### Task 3: macOS 연결

**Files:** Create `crates/app/src/platform/macos/sound.rs`; Modify `crates/app/Cargo.toml`(`NSSound`), `crates/app/src/{hotkey,app}.rs`, `crates/app/src/ui/overlay_view.rs`, `crates/app/src/platform/macos/{mod,settings_window}.rs`

**Interfaces:** Consumes Task 1·2. Produces `Hotkeys::register() -> Hotkeys`, `HotkeyAction { HidePets, JumpWaiting }`, `OverlayView::focus_session(&mut self, &SessionView, now_ms)`, `sound::{play, front_app}`

- [x] `global-hotkey`는 처리기를 하나만 받으므로 `HideHotkey`를 `Hotkeys` 하나로 바꾸고 단축키마다 따로 등록한다
- [x] `focus_session` 뒤 결과가 올 때까지(최대 3초) `tick`이 50ms마다 깨운다
- [x] 설정 창 체크를 더하고, 켜는 순간 승인 대기 소리를 낸다
- [x] 전체 테스트, clippy, fmt, `check-core-deps.sh` 통과. 임시 `HOME`과 데이터 폴더로 띄워 설정 창과 Idle CPU를 확인

### Task 4: 문서

**Files:** README 4개, `site/src/locales/*.json`, 기준 스펙, `docs/qa/app-checklist.md`

- [x] 메뉴·설정 설명과 스펙 5.5, 6.3, 6.9, 8-4를 고치고 사이트 테스트 통과

## 변경 기록

| 날짜 | 내용 |
|---|---|
| 2026-12-22 | Task 1–4를 끝냈다. `Hotkeys::register`는 오류를 돌려주지 않고 등록한 단축키만 담는다(하나가 실패해도 나머지는 동작. 0.1.7이 떠 있는 맥에서 ⌥⌘P만 실패하고 앱은 계속 도는 것을 확인). 테스트 523개 통과 |
| 2026-12-22 | 임시 `HOME`으로 띄워 확인: 승인 대기 이벤트에 CoreAudio 재생이 시작됐고, 설정 창에 새 체크가 보인다. 세션 3개로 0.1.7과 동시에 45초 잰 CPU 평균 0.64%와 0.67%. ⇧⌥⌘P를 실제로 눌러 창이 오는 것은 확인하지 않았다(사용자가 쓰는 동안 전역 키를 보내지 않는다, `docs/qa/app-checklist.md` 16) |
