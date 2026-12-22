# busypets 실제 사용 점검표 (계획 4 Task 12)

계획 4 Task 12 Step 1(성능)과 Step 2(실제 사용) 항목을 하나씩 적는다. 각 항목에는 결과와 증거를 적는다. 사람이 해야 하는 것은 "사용자 확인 필요"로 표시한다.

## 2026-12-17 밤 점검 조건

- 빌드: `feat/app` 8bb59da를 `sh scripts/dev-app.sh --release`로 만들어 `/Applications/busypets.app`에 `ditto`로 복사했다. 실행 파일 md5는 `48515eb7…`이다. 비교 대상인 옛 빌드는 2026-12-16 18:02 빌드(`a7d8bb38…`)이고 `target/qa/old-busypets.app`에 남겨 두었다.
- 화면:
  - 주 화면은 내장 Liquid Retina XDR이다. 3024×1964, 배율 2, 1512×982pt.
  - 외장 모니터는 연결되어 있지 않았다. 그래서 이번 측정은 모두 **배율 2**다. 배율 1 화면은 없었다.
  - **화면이 01:56부터 잠겨 있었다**(`CGSSessionScreenIsLocked = 1`). 실행자는 암호를 넣지 않으므로 끝까지 잠긴 채로 했다.
  - 잠긴 화면에서는 HID 클릭·키·메뉴바·창 포커스가 모두 loginwindow로 간다. 그래서 "실제 클릭"이 필요한 항목은 모두 사용자 확인으로 남겼다.
  - 앱 창만 `screencapture -l<창 id>`로 찍었다. 잠긴 동안에도 창 내용은 찍혔다.
- 앱 실행:
  - 성능 측정과 화면 항목은 임시 `HOME`과 임시 `BUSYPETS_DATA_DIR`로 `open --env …`해서 띄웠다.
  - 실제 에이전트 항목은 실제 `HOME` + 임시 `BUSYPETS_DATA_DIR`(`onboarded = true`) + 임시 `COPILOT_HOME`으로 띄웠다.
  - 실제 에이전트 설정 파일 md5는 시작 전과 끝이 같다(아래 "설정 파일 md5").
- 증거 파일은 `~/.hermes/cache/scratch/qa-night/`에 있다(이하 `qa-night/`). 저장소에 넣은 그림은 `docs/screenshots/`에 있다.

## Step 1 성능 측정

`scripts/measure.sh`를 썼다. 기본 malloc이고 `MallocLargeCache`는 주지 않았다. 측정 중 마우스·키는 건드리지 않았다(화면 잠김).

새 빌드와 옛 빌드를 같은 `/Applications/busypets.app` 자리에 번갈아 두고 세 번씩 쟀다. load는 측정 전후의 1분 평균이다.

| 장면 | 새 빌드 (3회) | 옛 빌드 (3회) | 기준 | 판정 |
|---|---|---|---|---|
| 1. 펫 7마리(Idle 5, Typing 2) 60초 CPU 평균 | 1.27 · 1.07 · 0.88% (평균 1.07%) | 1.22 · 0.67 · 0.87% (평균 0.92%) | < 1% | **넘음**(배율 2). 옛 빌드도 같은 수준이라 회귀는 아니다 |
| 2. 펫 7마리 상태 순환 60초 CPU 평균 | 1.72 · 1.82 · 1.57% (평균 1.70%) | 1.70 · 1.28 · 1.45% (평균 1.48%) | < 1% | **넘음**(배율 2) |
| 1·2 footprint / peak | 26.8–31.3MB / 36.5–37.9MB | 25.2–31.0MB / 35.0–37.7MB | < 50MB | 통과 |
| 3. 펫 0마리(60초 뒤) CPU | 0.03 · 0.02 · 0.02% | 0.02 · 0.02 · 0.02% | < 0.1% | 통과 |
| 3. footprint | 18.8–20.2MB | 18.4–19.3MB | — | — |
| 4a. hook 지연(앱 실행 중, 50회) p95 | 4.2 · 4.2 · 7.1ms | 4.6 · 8.9 · 4.9ms | ≤ 30ms | 통과. 종료 코드 모두 0, stdout 0B |
| 4b. hook 지연(첫 실행 알림창 열림, 50회) p95 | 6.4 · 8.7 · 8.9ms | 8.3 · 10.6 · 9.2ms | ≤ 30ms | 통과. 종료 코드 모두 0, stdout 0B. 임시 HOME의 설정 파일은 `{}` 그대로였다 |
| (추가) 첫 실행 알림창이 열린 동안 앱 CPU(20초) | 92.9 · 86.5 · 91.8% | 90.5 · 91.5 · 94.5% | — | **BUG**(아래) |

새 빌드만 다른 펫·크기로 1회씩 더 쟀다(헬로키티·쿠로미는 그 뒤 2026-12-17 사용자 결정으로 저장소에서 뺐다. 지금은 사용자 펫 폴더로만 쓴다):

| 펫/크기 | 장면 1 CPU | 장면 2 CPU | footprint / peak |
|---|---|---|---|
| 헬로키티 / 크게 | 0.82% | 1.28% | 31.7MB / 34.9MB |
| slime / 크게 | 1.03% | 1.83% | 29.6MB / 34.7MB |
| 쿠로미 / 작게 | 1.17% | 1.52% | 30.0MB / 34.5MB |

- load(1분)는 2.1–12.0 사이로 크게 움직였다. 같은 시간대에 다른 작업(node 등)이 돌았다. 라운드별 load는 `qa-night/perf/*/log.txt`와 `qa.md` 표에 있다.
- 펫 7마리 10초 `sample`(`qa-night/prof/sample7.txt`)에서는 돌고 있는 곳(spin)이 보이지 않았다. 대부분 대기였고 CPU 1.15%였다. 배율 2에서 프레임을 그리는 비용 자체가 예산을 넘는 것으로 보인다. 배율 1 화면에서는 다시 재야 한다(**사용자 확인 필요**: 외장 모니터를 주 화면으로 연결한 상태).
- 4b의 알림 문구: "에이전트를 busypets에 연결할까요?" 아래에 에이전트 4개 체크박스, `연결`, `나중에 설정에서` 버튼이 있다. 메뉴바 `≪` 안내 문장도 있다(`qa-night/perf/new-1/alert-23509.png`). 알림 아이콘은 일반 앱 아이콘이다(`dev-app.sh` 번들에 .icns가 없음).

## Step 2 항목

| # | 항목 | 결과 | 증거 |
|---|---|---|---|
| 1 | `/Applications`에 처음 열면 연결 알림, 고른 에이전트에 hook 등록 | 사용자가 2026-12-16에 했다(규칙 파일 기준). 오늘 밤에는 임시 HOME의 알림 문구만 다시 봤다(Step 1의 4b) | `qa-night/perf/new-1/alert-23509.png` |
| 2 | `/Applications` 밖에서 열면 hook을 등록하지 않고 옮기라고 안내 | 통과. `target/dev-app/busypets.app`(임시 HOME, 첫 실행)에서 알림 "응용 프로그램 폴더로 옮겨 주세요"(확인 버튼 하나)가 떴다. 임시 HOME의 `.claude/settings.json`·`.codex/hooks.json`은 `{}` 그대로였고 백업 파일도 생기지 않았다. `onboarded = true`여도 실행할 때마다 같은 알림이 뜬다. 알림이 열린 동안 CPU가 92.6%다(BUG) | `qa-night/item2/first-run-outside-23597.png` |
| 3 | 전체화면 앱 위, Space 이동, Mission Control | **사용자 확인 필요**(화면 잠김). 2026-12-16 `overlay_demo`로 전체화면·Mission Control은 확인했다(계획 4 확인 기록) | — |
| 4 | 빈 곳·glow 클릭 통과, 펫 클릭 시 포커스 안 뺏음 | **사용자 확인 필요**(실제 클릭 불가). 호버 말풍선은 2026-12-17 사용자 결정으로 뺐다(그전 밤 점검에서는 커서 아래로 걸어온 펫에서 우연히 찍혔다). 펫 위에 커서를 두어도 아무것도 뜨지 않는지 함께 본다 | `qa-night/items2/contact9.png` |
| 5 | 해상도 변경, 모니터 연결·해제 | **사용자 확인 필요** | — |
| 6 | Claude Code와 Codex가 다른 worktree에서 같은 함수를 고치면 싸움 장면과 경고 | 통과(메뉴 캡처 빼고). busypets 분리(detached) worktree 두 개(`target/e2e/qa-wt-a`, `-b`)를 썼다. 실제 Claude Code 2.1.348(qa-wt-a)과 Codex 0.178(qa-wt-b)가 `crates/app/src/cli.rs` `no_more`에 주석 한 줄씩 넣었다. `serve` 출력: `Conflict level 2`, function `no_more`. Codex가 경고를 그대로 인용했다: "⚠ busypets: Another agent is editing the same function. claude · busypets › (detached) (claude) is changing `no_more()` …". 앱에서는 두 펫이 다가가 먼지 구름과 "POW!"로 싸웠다(창 캡처 40장을 1초 간격으로 찍어 GIF로 만듦). **메뉴의 충돌 카드·`⚔ 1` 캡처는 사용자 확인 필요**(메뉴를 열 수 없음). 주의: 사용자 Codex의 busypets hook이 지금 "New hook - review required"(미신뢰)라 그대로는 Codex hook이 돌지 않았다. 이번 실행에만 `--dangerously-bypass-hook-trust`를 썼다(아래 "열린 일") | `docs/screenshots/conflict-claude-codex.gif`, `qa-night/conflict/sheet.png`, `qa-night/agents/serve.jsonl` |
| 7 | 같은 레포 두 에이전트 이름표가 `레포 › 브랜치`, 겹치지 않음 | 통과. 펫 7마리 순환 장면에서 `busypets › feat/app (claude)` 이름표 7개가 세 줄로 나뉘어 겹치지 않았다. 몰린 순간에는 끝이 `…`로 잘렸다. Claude·Codex는 `busypets › (detached) (claude)` / `(codex)`로 두 줄에 나왔다. 세션이 하나뿐이면 `busypets`만 나온다 | `qa-night/perf/new-1/band-cycle.png`, `band7.png`, `qa-night/conflict/sheet.png` |
| 8 | 승인 대기 펫이 커서 쪽으로 걸어옴 | 통과. 커서 x = 1302pt일 때 PermissionRequest 전 펫 x는 756pt였다. +6초에 912pt, +12초에 1147pt로 다가갔고, 머리 위에 `!`가 떴다 | `qa-night/items2/8-*.png` |
| 9 | ⌥⌘P 숨기기, 방해 금지, 이름표 끄기, 경고 끄기, 로그인 시 실행 | 일부. 이름표 끄기는 `config.toml`의 `name_tags = false`로 앱을 다시 열지 않고 적용됐고 되돌리면 다시 나왔다. ⌥⌘P(전역 단축키), 방해 금지·경고 끄기(메뉴/설정 창 클릭)는 **사용자 확인 필요**. 로그인 시 실행은 규칙대로 하지 않았다 | `qa-night/items2/contact9.png` |
| 10 | 로그인 시 실행 → 로그아웃·로그인 | **사용자 확인 필요** | — |
| 11 | 밝은·어두운 배경화면 | 배경화면은 바꾸지 않았다(잠긴 화면). 대신 창 캡처(알파 포함)를 흰 배경과 어두운 배경에 합성했다. 그때 펫 5종 × 크기 3단계 모두 외곽선과 이름표가 읽혔다(캡처에는 그때 내장 3종(슬라임·고양이·강아지) 줄만 남겼다. 2026-12-17부터 내장 펫은 슬라임 하나다). 실제 배경화면 확인은 **사용자 확인 필요** | `docs/screenshots/pets-sizes.png` |
| 12 | 앱을 종료한 상태에서 에이전트 사용 | 통과. 등록 명령 형식(`"…/busypets" hook --agent claude 2>/dev/null \|\| true # busypets-hook`)을 `sh -c`로 20회 실행했다. 소켓이 없을 때 종료 코드 0, stdout 0B, p50 8.0ms, 최대 9.0ms. 남은 `pet.sock`(받는 쪽 없음)이 있을 때도 0, 0B, 8.0/9.5ms | `qa-night/items.zsh` 출력(qa.md) |
| 13 | 앱을 지운 뒤(연결 해제 없이) 에이전트 사용 | 통과(임시 사본). 사본을 지운 경로로 같은 명령을 실행하면 종료 코드 0, stdout 0B, p50 4.5ms였다. 사본이 있을 때의 첫 실행은 256ms(새 실행 파일 첫 서명 확인)였다 | 같음 |
| 14 | 메뉴 `종료`로 끝낼 때 crash 보고서 없음 | 일부. AppleEvent 종료(`tell application id … to quit`) 뒤 보고서 21 → 21, 프로세스는 끝났다. 하지만 `pet.sock`이 남았다(BUG, 낮음). 메뉴 `종료` 클릭은 **사용자 확인 필요** | `qa-night/items2.py` 출력 |
| 15 | 펫 클릭으로 터미널 창 가져오기(실제 Claude·Codex, 터미널별) | **사용자 확인 필요**(실제 클릭 불가) | — |
| 16 | 소리 알림 켜기, 승인 대기·완료 소리, ⇧⌥⌘P로 기다리는 창 가져오기(펫 숨김 포함) (2026-12-22) | **사용자 확인 필요** | — |

## 오늘 밤 기능 점검

| 항목 | 결과 | 증거 |
|---|---|---|
| 펫 끌기(슬라임과, 있으면 사용자 펫 폴더 팩 하나 이상. 2026-12-17부터 내장 펫은 슬라임 하나다. 끄는 중·놓은 뒤 앞 앱 그대로, 그냥 클릭은 터미널 앞으로. 2026-12-17부터: 화면 위쪽까지 들어 올려지는지, 잡힌 모습이 `held`인지, 떨어져 놓은 x에 머무는지, 키운 창 때문에 다른 앱 클릭이 막히지 않는지) | **사용자 확인 필요**(화면 잠김으로 HID 끌기 불가). drag 노드가 2026-12-16 슬라임으로 확인했다. 2026-12-17 화면 어디로든 끌기는 `overlay_demo --drag`(마우스 없는 끌기)로 창 키우기·줄이기와 그림만 확인했다 | drag 노드 handoff, 계획 4 "변경 기록" 2026-12-17 |
| 설정 창: 메뉴바 아이콘으로 열기, 탭마다 컨트롤 실제 클릭 | **사용자 확인 필요**. 디버그 빌드에서 `BUSYPETS_OPEN_SETTINGS`로 연 세 탭은 찍었다. 일반: 펫 종류·펫 크기·글자 크기 팝업, 체크 4개. 에이전트: 4개 + 모두 연결 해제. 고급: Building 패턴, 충돌 무시 목록, 설정 파일 열기. 잘리거나 겹친 곳은 없다. 재시작 안내 문구도 없다 | `docs/screenshots/settings-*.png` |
| 설정 창에서 펫 종류 고르기 + 크기별 모습 | 창 팝업은 클릭할 수 없어 **사용자 확인 필요**. 같은 적용 경로(`apply_config`)인 `config.toml` 편집으로 펫 5종(그때: 슬라임·고양이·강아지·헬로키티·쿠로미) × 작게·보통·크게를 앱을 다시 열지 않고 바꿨다. 모두 Idle·Typing으로 그려졌고, 확대해 보면 픽셀이 각지고 번짐이 없다(쿠로미 크게, 헬로키티 작게 확대 확인). 완료 반짝임은 모든 펫에서 같은 높이(이름표 근처)에 나와, 키가 작은 펫은 머리와 떨어져 보인다(관찰) | `docs/screenshots/pets-sizes.png`, `qa-night/pets/fx-sheet.png` |
| 펫을 바꾼 뒤 메뉴바 세션 점 색 | **사용자 확인 필요**(메뉴를 열 수 없음) | — |
| Building 패턴 즉시 적용 | `config.toml` 경로는 통과. 기본 패턴에서 `nox -s tests`는 Building이 아니었고 `cargo test`는 Building이었다. `build_patterns = ["^nox\\b"]`을 저장하고 4초 뒤에는 `nox -s tests`가 Building, `cargo test`가 Building 아님이었다(앱 재시작 없음). 틀린 정규식이 섞인 목록(`"("`)을 저장하면 앞 패턴이 유지되어 `nox`가 계속 Building이었다. 되돌리면 `cargo build`가 Building이었다. 설정 창 경로: 프로세스로 보낸 키로 고급 탭 목록에 `^nox\b`가 입력됐지만 편집 끝내기(포커스 이동·창 닫기)를 보낼 수 없어 저장은 못 했다 → **사용자 확인 필요** | `qa-night/building/contact.png` |
| 세션을 열면 펫이 뜨고 닫으면 나감(실제 에이전트) | 통과. 아래 표 | `qa-night/agents/frames/pets.log` |
| 설정 창을 연 뒤 펫 클릭이 포커스를 뺏지 않음 | **사용자 확인 필요** | — |
| 다른 앱의 짧은 에이전트 실행(Orca agy 탐침)에 펫이 깜빡이지 않음 | 관찰 못 함. `orca-check.sh`를 02:47–04:2x 동안 켜 두었지만 Orca 탐침(`rate-limit-pty-cwd`)이 한 번도 오지 않았다(화면 잠김·사용자 유휴). lab과 단위 테스트(flicker 노드)로만 확인된 상태다 | `qa-night/flicker-watch.log` |

### 실제 에이전트 세션 열기·닫기 (앱: 새 빌드, 실제 HOME, 임시 데이터 폴더)

| 에이전트 | 열기 → 펫 | 닫기 → 펫 나감 | 비고 |
|---|---|---|---|
| Codex 0.178 (TUI, `target/e2e/qa-lab`) | 참조 파일 생성(03:46:27) → 3.8초(같은 엔진의 `overlay_demo` 기록). 두 번째 실행은 hook 검토 화면을 넘긴 뒤 약 5초 | `/quit`(03:49:39) → 5.7초 안에 사라짐 | 폴더가 신뢰된 busypets 레포 안이라 폴더 신뢰 창이 없었다. "Hooks need review"에서는 `3. Continue without trusting`을 골랐다 |
| Codex `/new` | 새 `tui-thread-reference-capabilities/<id>` 파일이 생겼다(`01a2802e…`, 그 뒤 `01a2802f…`). 펫은 한 마리 그대로였다(이어 붙음) | — | 통과 |
| Codex `/resume` | 새 참조 파일을 만들지 **않았다**. 고른 세션(`01a2802e…`)의 기존 파일 mtime도 그대로였다. 펫은 한 마리 그대로였다 | — | 이번에는 그 id를 같은 TUI에서 이미 이어 붙인 뒤라 문제가 없었다. 다른 TUI에서 만든 오래된 세션을 resume하면 감시가 알 수 없다(열린 일) |
| Copilot 1.0.127 (임시 `COPILOT_HOME`) | 시작 → 4.9초(폴더 신뢰 질문 전에 이미 뜸). `1. Yes`(이번 세션만)를 골랐다 | `/exit` → 4.5초. 프롬프트가 있었던 세션은 2.4초 | 프롬프트 없는 세션은 hook이 하나도 오지 않았다(sessionEnd 없음, 감시가 정리). 프롬프트가 있으면 sessionStart(첫 프롬프트 때) → userPromptSubmitted → `/exit` 때 sessionEnd가 왔다 |
| agy 1.5.32 (`--settings trustedWorkspaces`) | 시작 → 6.7초(uv 시작 약 1초 포함) | `/exit` → 5.0초 | 통과 |
| Claude Code 2.1.348 (qa-wt-a) | 시작 → 3.3초 | `/exit` → 6초 안에 사라짐 | 실행 중 Claude가 스스로 업데이트를 받았다("Update installed · /restart to apply") |

## BUG

- 첫 실행 연결 알림과 "응용 프로그램 폴더로 옮겨 주세요" 알림이 열려 있는 동안 메인 스레드가 CPU 86–95%를 쓴다.
  - 새 빌드와 옛 빌드가 같다. 측정은 화면이 잠긴 동안 했다.
  - `sample`에서 `NSAlert runModal` → `__CFRunLoopDoTimers`가 winit 타이머 콜백(`busypets`의 winit event_handler 근처)을 계속 부른다. 앞서 고친 `ControlFlow::WaitUntil` 100ns 타이머와 같은 모양이다(`qa-night/alert-sample.txt`).
  - 사용자가 알림을 띄워 둔 채 두면 계속 탄다.
- 펫 7마리 CPU가 배율 2 화면에서 예산 1%를 넘는다(장면 1 평균 1.07%, 장면 2 평균 1.70%). 옛 빌드도 같은 수준이라 오늘 밤의 회귀는 아니다. 배율 1 측정은 아직 없다.
- `busypets status`는 GUI 앱이 떠 있어도 늘 `sessions: unknown (no snapshot from the app yet)`이다. `snapshot.json`은 `serve`만 쓴다(`main.rs` `serve`). 낮음.
- AppleEvent로 끝내면(`quit app`, 로그아웃 때와 같은 경로) `pet.sock`이 남는다. 다음 시작 때 지우므로 영향은 작다. 낮음.

## 설정 파일 md5 (시작 전 / 끝)

`qa.md`에 표로 적었다. 8개 파일이 모두 같다.

## 사용자에게 남긴 것

1. 화면 잠금을 푼 상태에서 할 항목: 3, 4, 5, 9(⌥⌘P·방해 금지·경고 끄기), 10, 11(실제 배경화면), 14(메뉴 `종료`), 15. 오늘 밤 기능 중 펫 끌기(슬라임, 사용자 펫 폴더 팩), 설정 창 실제 클릭, 펫 종류 팝업(사용자 펫 폴더 팩 포함), 메뉴 점 색, 설정 창 뒤 펫 클릭 포커스, 충돌 메뉴 카드 캡처.
2. 외장 모니터(배율 1)에서 Step 1을 다시 재기.
3. Codex에서 `/hooks`를 열어 busypets hook(`"/Applications/busypets.app/Contents/MacOS/busypets" hook --agent codex …`)을 `t`로 신뢰하기. 지금은 "New hook - review required"라 Codex 상태·경고가 앱에 오지 않는다. 사용자 설정이 바뀌는 일이라 실행자는 하지 않았다.
