# 계획 1: 실현 가능성 실험

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 설계가 기대는 가정 9개를 실제 기기에서 확인한다. 확인한 답은 결과 문서 `docs/spikes/01-feasibility.md`에 적고 스펙에도 반영해서, 계획 2–5의 입력으로 쓴다.

**Architecture:** 버리는 Rust 프로젝트 `spikes/probe` 하나에 실험용 실행 파일(bin)을 여러 개 둔다. 각 bin은 질문 하나에 답하도록 측정하거나 화면을 띄운다. Claude Code hook 실험은 실험 전용 폴더에서 프로젝트 범위 설정으로만 한다. 배포 형태 실험은 ad-hoc 서명한 `.app`과 `.dmg`를 직접 만들어, 실제 사용자가 내려받아 쓰는 조건을 흉내 낸다. 실험이 끝나면 `spikes/`를 지우고 결과 문서와 샘플만 남긴다.

**Tech Stack:** Rust 1.98.1(stable), macOS 27.2 arm64, Claude Code 2.1.347, Codex CLI 0.177.4, Copilot CLI 1.0.51, Gemini CLI(실험 시작 때 버전 기록), git 2.56. 실험 crate 후보는 `winit`, `softbuffer`, `objc2`·`objc2-app-kit`·`objc2-foundation`·`objc2-service-management`, `tray-icon`, `png`, `serde_json`, `tree-sitter`와 언어 4종 문법이다. 각 crate의 API는 쓰기 전에 Context7로 확인한다.

**Spec:** `docs/superpowers/specs/2026-12-15-agent-pet-design.md`. 특히 3절(제약), 6.2–6.6절, 8절, 9.2절을 본다.

## 계획 전체 순서

| 계획 | 내용 | 시작 조건 |
|---|---|---|
| **1. 실현 가능성 실험 (이 문서)** | 질문 9개 확인, 결과 문서 작성, 스펙 반영 | 지금 |
| 2. Core | hook 하위 명령, 로컬 소켓, 에이전트 연결부 4개(설치·이벤트 변환·경고 출력), 세션·상태 머신, 충돌 감지(1–3단계). OS와 무관한 코드이며 TDD로 만든다 | 계획 1이 `main`에 합쳐진 뒤 |
| 3. 아트 | pixelfx로 슬라임 전체 상태를 만들고 애니메이션마다 사용자 확인을 받는다. 시트 굽기 스크립트도 만든다 | 계획 1 뒤. 계획 2와 병행할 수 있다 |
| 4. App (macOS) | 오버레이, 렌더러, 펫 팩·팔레트, 이름표, 메뉴바, 첫 실행 hook 등록, 로그인 항목, 새 버전 확인 | 계획 2가 합쳐진 뒤. 아트는 계획 3의 산출물을 쓴다 |
| 5. 배포 | `.dmg` 만들기, GitHub Actions 릴리스(draft), README 4개 언어 | 계획 4 뒤 |

계획 2–5는 이 실험보다 먼저 쓰였고(`docs/superpowers/plans/2026-12-15-0[2-5]-*.md`), 실험 결과에 기대는 곳에 `[실험 N]` 표시가 있다. 이 실험이 `main`에 합쳐지면 각 계획을 실행하기 전에 그 표시를 결과 문서와 대조해 고치고, 계획 끝 "변경 기록"에 적는다.

## 질문 (결과 문서의 질문 번호)

| 번호 | 질문 | 통과 기준 | 스펙 |
|---|---|---|---|
| 1 | v1 에이전트 4개(Claude Code, Codex CLI, Gemini CLI, Copilot CLI)가 각각 어떤 hook 이벤트를 주는가? payload를 6.8절 공통 이벤트로 바꿀 수 있는가? 프로젝트 범위 설정이 되는가? 서브에이전트의 도구 호출은 어느 세션 id로 오는가? | 에이전트마다 공통 이벤트 대응표와 실제 샘플 JSON이 있다. 대응하는 이벤트가 없는 공통 이벤트는 "없음"과 그 영향(나타나지 않는 상태)을 적는다 | 3, 5.3, 6.3, 6.8 |
| 2 | 에이전트마다 수정 직전 hook에서 수정을 막지 않고 경고만 넣을 수 있는가? 에이전트가 그 문구를 실제로 받는가? | 에이전트마다 출력 형식이 확정되고, 에이전트가 받은 문구를 그대로 인용한다. 안 되는 에이전트는 기능 수준을 "경고 없음"으로 정한다 | 5.4, 6.2, 6.8 |
| 3 | 에이전트마다 헤드리스 실행(`claude -p`, `codex exec`, `gemini -p`, `copilot -p`)을 대화형 세션과 구별할 수 있는가? | 에이전트마다 구별에 쓸 필드나 환경 변수가 있거나, 구별할 수 없다고 확인된다 | 8-6 |
| 4 | hook 실행 파일의 전체 실행 시간은 어느 정도인가? (앱 없음, 정상, 응답 없음, 소켓 파일만 남음) | p95가 앱 없음·정상·소켓만 남음에서 30ms 이하, 응답 없음에서 120ms 이하. 모든 경우 종료 코드 0이고 출력이 없다 | 3, 6.2 |
| 5 | `winit`과 `objc2`로 만든 투명 창이 전체화면 앱 위, 모든 Space에 보이고, 포커스를 뺏지 않고, 펫 픽셀 밖의 클릭은 아래로 통과시키는가? | 6.6절 체크리스트를 모두 통과한다 | 2, 6.6 |
| 6 | 메뉴바 아이콘과 메뉴(체크 항목, 동적 행)가 `winit` 이벤트 루프와 함께 동작하는가? | 메뉴가 열리고, 체크가 토글되고, 행이 1초마다 갱신된다 | 5.5 |
| 7 | 펫 7마리를 그릴 때 CPU와 메모리가 예산 안에 드는가? glow가 구워진 시트에 런타임 팔레트 치환이 쓸 만한가? | 평균 CPU 1% 미만, RSS 50MB 미만(12fps 기준). 팔레트는 미리 구운 시트와 눈으로 구별되지 않거나, 대안이 정해진다 | 8-3, 6.5 |
| 8 | 서명하지 않은(ad-hoc) `.app`을 `.dmg`로 받았을 때 "그래도 열기" 뒤에 hook이 앱 안의 실행 파일을 문제없이 부르는가? App Translocation을 감지할 수 있는가? 로그인 항목은 `SMAppService`와 LaunchAgent 중 무엇으로 할 것인가? | 세 가지 모두 동작이 확인되고, 방식이 하나로 정해진다 | 9.2 |
| 9 | tree-sitter로 Rust, TS/JS, Python, Go의 "바뀐 줄을 감싸는 함수"를 찾을 수 있는가? `git merge-tree`에 커밋하지 않은 변경을 넣을 수 있는가? 실제 레포에서 시간은 얼마나 걸리는가? | 4개 언어 fixture에서 함수 이름이 맞고, 미커밋 충돌이 검출되며, 한 번 계산이 500ms 이하다 | 6.4, 8-1 |

## Global Constraints

- 브랜치는 `spike/feasibility`이다. 실험 코드는 `spikes/` 아래에만 둔다. 마지막 Task에서 `spikes/`를 지우고 `docs/spikes/01-feasibility.md`와 `docs/spikes/samples/`만 남긴다.
- **에이전트의 사용자 전역 설정(`~/.claude/`, `~/.codex/`, `~/.gemini/`, `~/.copilot/`)을 건드리지 않는다.** hook 실험은 `spikes/out/hook-lab/` 폴더의 프로젝트 범위 설정(예: `.claude/settings.local.json`, `.codex/hooks.json`, `.gemini/settings.json`)에만 등록한다. 프로젝트 범위 설정이 없는 에이전트는 실행자가 멈추고 사용자에게 묻는다. 허락을 받으면 원본을 `spikes/out/backup/`에 복사하고, 그 에이전트 실험이 끝나는 즉시 원본으로 되돌린 뒤 `diff`로 같음을 확인한다.
- 측정 출력은 `spikes/out/`에 쓰고 커밋하지 않는다. 커밋하는 샘플(`docs/spikes/samples/`)은 홈 경로를 `/Users/dev`로 바꾸고, `transcript_path`와 프롬프트 원문은 실험용 문구만 남긴다.
- 실험 번들 ID는 `io.github.junjuny0227.agentpet.probe`이다. 이름이 정해지면 계획 4에서 바꾼다.
- 서명은 ad-hoc(`codesign --force --deep --sign -`)으로만 한다. 공증은 하지 않는다.
- 스펙의 예산 값: hook 응답 제한 약 100ms, 평균 CPU 1% 미만, RSS 50MB 미만, Idle 12fps, 큰 동작 30fps.
- 관리자 권한(`sudo`)을 쓰지 않는다. `/Applications`에 복사할 때도 쓰지 않는다.
- 네트워크는 crate와 pixelfx를 내려받을 때만 쓴다.
- 문서는 한국어, 커밋 메시지는 영어 Conventional Commits(`chore(spike): …`, `docs: …`)로 쓴다.
- 원격 저장소 생성, push, 태그는 이 계획에 없다. 필요해지면 사용자에게 먼저 묻는다.
- 사람이 직접 해야 하는 단계(대화형 Claude Code 세션, Finder 조작, 시스템 설정 클릭, 로그아웃)는 "사용자"로 표시한다. 실행자는 그 단계에서 멈추고, 사용자에게 할 일을 한 번에 정리해 전달한 뒤 결과를 받는다.

## Review Focus

- 사용자가 Esc로 작업을 끊으면 Stop 이벤트가 오지 않을 수 있다. 그러면 펫이 Typing에 영원히 머문다. → Task 2, 3에서 에이전트마다 도구 실행 중 Esc를 눌러 뒤따르는 이벤트를 기록한다
- 서브에이전트를 Esc로 끊었을 때 SubagentStop이 빠지면 Juggling과 Conducting 수가 줄지 않는다. → Task 2에서 서브에이전트 실행 중 Esc를 눌러 기록한다
- `/clear`와 `--resume`에서 `session_id`가 바뀌면 펫이 두 마리가 되거나 색이 바뀐다. → Task 2에서 두 경우의 `session_id`와 SessionStart/End 순서를 기록한다
- 앱이 죽고 소켓 파일만 남은 상태에서는 hook이 즉시(`ECONNREFUSED`) 끝나야 한다. 이때 에이전트가 느려지면 안 된다. → Task 4의 `stale` 모드
- 해상도나 디스플레이 배치가 바뀌거나 Dock이 자동으로 숨겨질 때도 오버레이가 주 모니터 아래에 붙어 있어야 한다. → Task 5 체크리스트 항목 7, 8

---

### Task 1: 저장소와 실험 작업 공간

**Files:**
- Create: `.gitignore` (`/target`, `spikes/out/`, `spikes/probe/target/`, `.DS_Store`)
- Create: `AGENTS.md`, `CLAUDE.md` (`@AGENTS.md` 한 줄)
- Create: `spikes/probe/Cargo.toml`, `spikes/probe/src/bin/hello.rs`
- Create: `docs/spikes/01-feasibility.md` (위 질문 표를 옮긴 빈 결과 틀)

**Interfaces:**
- Produces: `spikes/probe` crate(`publish = false`, edition 2024). 이후 Task는 `src/bin/<이름>.rs`를 추가한다. 빌드 명령은 `cargo build --release --manifest-path spikes/probe/Cargo.toml`이고, 실행 파일은 `spikes/probe/target/release/<이름>`에 생긴다.
- Produces: 결과 문서의 틀. 요약 표 열은 `질문 | 결과(통과/실패/부분) | 근거(측정값, 명령, 관찰) | 결정`이고, 질문마다 `## 질문 N` 절을 둔다.

- [x] **Step 1: 저장소를 만들고 스펙과 계획을 main에 커밋**

Run: `cd <레포> && git init -b main && git add docs/superpowers && git commit -m "docs: add agent-pet design and feasibility spike plan"`
Expected: 커밋 1개가 생긴다.

- [x] **Step 2: `AGENTS.md` 작성**

`AGENTS.md`는 다음 구조로 쓴다: 기준 문서, 빌드와 테스트 표(처음 실행한 명령만 `verified (exit 0, <날짜>)`), 지켜야 할 경계, 함정, 규칙. 이 시점에 넣을 내용은 다음과 같다.
- 기준 문서는 스펙 경로이고, 계획은 1 → 2 → (3 병행) → 4 → 5 순서다.
- 계획 1의 결과 문서가 계획 2–5의 입력이다. 계획 2–5의 `[실험 N]` 표시는 실행 전에 결과대로 고친다.
- 계획 실행 규칙: 계획 안의 Task와 Step을 순서대로 하고, 체크박스를 채운다. "(사용자)"로 표시된 단계에서는 멈추고 사용자에게 할 일을 한 번에 정리해 전달한 뒤 결과를 받는다. 계획과 다르게 정한 것은 그 계획의 "변경 기록"과 스펙에 함께 적는다.
- 문서는 한국어, 커밋은 영어 Conventional Commits로 쓴다. push, 태그, 릴리스, 원격 저장소 생성은 사용자에게 먼저 묻는다.
- 실험 중에는 에이전트의 사용자 전역 설정을 수정하지 않는다(Global Constraints).

- [x] **Step 3: 브랜치와 probe crate 뼈대**

Run: `git switch -c spike/feasibility && cargo new --vcs none spikes/probe`. 이어서 `main.rs`를 `src/bin/hello.rs`로 옮기고 `cargo build --release --manifest-path spikes/probe/Cargo.toml`을 실행한다.
Expected: `spikes/probe/target/release/hello` 실행 시 `Hello, world!`가 출력된다.

- [x] **Step 4: 결과 문서 틀 작성 후 Commit**

```bash
git add .gitignore AGENTS.md CLAUDE.md spikes/probe docs/spikes
git commit -m "chore(spike): set up the probe crate and results template"
```

---

### Task 2: Claude Code의 hook 이벤트, 경고 주입, 헤드리스 판별 (질문 1, 2, 3)

**Files:**
- Create: `spikes/probe/src/bin/hooklog.rs`
- Create: `spikes/hook-lab.sh` (실험 폴더와 설정을 만드는 스크립트)
- Create: `docs/spikes/samples/hooks/claude/<EventName>.json` (이벤트마다 1개, 정리한 샘플)

**Interfaces:**
- Produces: `hooklog --agent <claude|codex|gemini|copilot>`. stdin의 JSON 전체와 `agent` 값, 환경 정보 `{ "argv", "env": {CLAUDE_*, CODEX_*, GEMINI_*, COPILOT_* 와 TERM, TERM_PROGRAM 값}, "isatty": {stdin, stdout}, "ppid" }`를 한 줄로 묶어 `$HOOKLOG_OUT`(기본 `spikes/out/hooks.jsonl`)에 덧붙인다. 출력 없이 종료 코드 0으로 끝난다. 단, `HOOKLOG_WARN=1`이고 그 에이전트의 수정 직전 이벤트이며 도구가 파일 수정이면, 그 에이전트용으로 확인한 형식(Task 2 Step 1, Task 3 Step 1)으로 경고 JSON을 stdout에 출력한다. 수정을 허용하는 값을 명시해야 하는 에이전트는 그 값도 함께 넣는다. 경고 문구는 스펙 6.2절의 예시 문장이다.
- Produces: `docs/spikes/samples/hooks/<agent>/<EventName>.json` 샘플. 계획 2가 이 샘플을 연결부의 이벤트 변환 테스트 fixture로 쓴다.
- Produces: 결과 문서 "질문 1" 절의 **공통 이벤트 대응표**. 행은 6.8절 공통 이벤트, 열은 에이전트 4개, 칸은 그 에이전트의 이벤트 이름과 판별 조건(또는 "없음")이다. Task 3이 나머지 열을 채운다.

- [x] **Step 1: 공식 문서 확인**

Claude Code hooks 문서(Context7 또는 `claude-code-guide` 에이전트)를 보고, 3절의 이벤트 12개 각각에 대해 결과 문서 "질문 1" 절에 다음을 표로 적는다.
- 존재 여부와 matcher 지원 여부
- 문서상 payload 필드
- PreToolUse에서 막지 않고 컨텍스트를 덧붙이는 출력 형식(질문 2)
- hook timeout 설정 방법과 기본값

- [x] **Step 2: `hooklog` 구현과 실험 폴더 만들기**

`spikes/hook-lab.sh`는 다음을 한다.
- `spikes/out/hook-lab/`에 작은 Rust 프로젝트(`cargo new`)를 만들고 `git init`한다. 함수가 2개 있는 `src/lib.rs`와 실패하는 테스트 1개를 넣는다.
- `.claude/settings.local.json`에 12개 이벤트 모두 `hooklog --agent claude`의 절대 경로를 등록한다(`matcher: "*"` 또는 문서가 정한 형식). Task 3이 같은 스크립트에 `codex`, `gemini`, `copilot` 설정을 추가한다.

Run: `cargo build --release --manifest-path spikes/probe/Cargo.toml && sh spikes/hook-lab.sh && cat spikes/out/hook-lab/.claude/settings.local.json`
Expected: 이벤트 12개가 등록된 JSON이 보인다.

- [x] **Step 3 (사용자): 대화형 시나리오 실행**

실행자는 아래 목록을 사용자에게 전달한다. 사용자는 `cd spikes/out/hook-lab && HOOKLOG_WARN=1 claude`로 세션 하나를 열고 다음을 차례로 한다.
1. "src/lib.rs를 읽고 요약해 줘" (Read: Thinking 판단용)
2. "add 함수에 주석 한 줄 추가해 줘" (Edit. 권한 요청이 뜨면 승인한다: PermissionRequest, Notification)
3. "Edit 직전에 무슨 hook 메시지를 받았는지 그대로 인용해 줘" (질문 2)
4. "cargo test 실행해 줘" (Bash Building 판단, 테스트 실패: PostToolUseFailure 여부)
5. "Task 도구로 서브에이전트 하나 띄워서 lib.rs 줄 수를 세 줘" (서브에이전트 1개)
6. "서브에이전트 두 개를 동시에 띄워서 각각 함수 하나씩 설명해 줘" (서브에이전트 2개. 서브에이전트의 도구 호출이 어느 `session_id`로 오는지 본다)
7. 6번을 다시 시키고 실행 도중 Esc (Review Focus 1, 2)
8. "sleep 20 실행해 줘"를 시키고 도중 Esc
9. `/compact` (PreCompact)
10. `/clear` 후 "안녕" (Review Focus 3)
11. 종료하고 `claude --resume`으로 같은 세션을 다시 연 뒤 "안녕", 종료

Expected: `spikes/out/hooks.jsonl`에 줄이 쌓인다. 사용자가 3번 답변(에이전트가 인용한 문구)을 실행자에게 붙여 준다.

- [x] **Step 4: 헤드리스 비교**

Run: `cd spikes/out/hook-lab && HOOKLOG_OUT=$PWD/../hooks-headless.jsonl claude -p "src/lib.rs 줄 수를 세 줘" --allowedTools Read,Bash`
Expected: `hooks-headless.jsonl`이 생긴다. 대화형 줄과 비교해 다른 필드, 환경 변수, `isatty` 값을 결과 문서 "질문 3"에 적는다. 구별할 수 없으면 "구별 불가"와 스펙 8-6의 대안(첫 이벤트 후 10초 안에 끝나는 세션은 펫을 띄우지 않음)을 그대로 쓴다고 적는다.

- [x] **Step 5: 분석 기록과 샘플 저장**

결과 문서 질문 1–3 절에 다음을 적는다.
- 이벤트별로 실제로 왔는지, 시나리오 번호
- 서브에이전트 도구 호출의 `session_id`(부모와 같은지), 서브에이전트를 식별하는 필드
- Esc 뒤의 이벤트 순서(Stop이 오는지)
- `/clear`와 `--resume`에서의 `session_id` 변화
- 경고가 에이전트에게 전달된 원문 인용
- 상태 판단에 쓸 필드 목록: 6.3절 규칙에 필요한 `tool_name`, `tool_input.command`, `tool_input.file_path` 등이 있는지

공통 이벤트 대응표의 Claude Code 열을 채운다. 이벤트마다 대표 줄 1개를 `docs/spikes/samples/hooks/claude/<EventName>.json`으로 저장한다. 홈 경로는 `/Users/dev`로 바꾼다.

- [x] **Step 6: Commit**

```bash
git add spikes/probe/src/bin/hooklog.rs spikes/hook-lab.sh docs/spikes
git commit -m "chore(spike): record Claude Code hook events and warning injection"
```

---

### Task 3: Codex CLI, Gemini CLI, Copilot CLI의 hook 이벤트, 경고 주입, 헤드리스 판별 (질문 1, 2, 3)

**Files:**
- Modify: `spikes/hook-lab.sh` (에이전트 3개의 프로젝트 범위 hook 설정 추가)
- Modify: `spikes/probe/src/bin/hooklog.rs` (에이전트별 경고 출력 형식)
- Create: `docs/spikes/samples/hooks/{codex,gemini,copilot}/<EventName>.json`

**Interfaces:**
- Consumes: Task 2의 `hooklog --agent <id>`, `spikes/hook-lab.sh`, 공통 이벤트 대응표
- Produces: 공통 이벤트 대응표의 나머지 3열, 에이전트별 기능 수준(6.8절 표의 전체 / 경고 없음 / 상태만) 판정

- [x] **Step 1: 공식 문서 확인**

에이전트 3개 각각에 대해 결과 문서 "질문 1" 절에 다음을 적는다(Context7, 공식 문서, `<에이전트> --help`).
- hook 설정 파일 위치와 프로젝트 범위 지원 여부
- 이벤트 목록과 payload 필드
- 수정 직전 이벤트에서 막지 않고 컨텍스트를 넣는 출력 형식
- hook 신뢰 확인 절차(예: Codex의 `/hooks` 검토, Gemini의 프로젝트 hook 지문)
- timeout 기본값

참고: Codex CLI는 `.codex/hooks.json`(PreToolUse의 `additionalContext`, `additionalContextLimit`), Gemini CLI는 `.gemini/settings.json`의 `BeforeTool`(허용 시 `decision: "allow"`를 명시), Copilot CLI는 `hooks.json`이다.

- [x] **Step 2: 실험 폴더에 3개 설정 추가**

`spikes/hook-lab.sh`가 Step 1에서 확인한 프로젝트 범위 위치에 `hooklog --agent <id>`를 그 에이전트의 모든 이벤트로 등록하게 한다. 프로젝트 범위가 없는 에이전트는 Global Constraints의 백업과 복원 절차를 따른다.
Run: `sh spikes/hook-lab.sh && find spikes/out/hook-lab -maxdepth 3 -name '*.json' -path '*/.*'`
Expected: 4개 에이전트의 설정 파일이 보인다.

- [x] **Step 3 (사용자): 에이전트별 핵심 시나리오**

실행자는 아래 목록을 사용자에게 전달한다. 사용자는 에이전트마다 `cd spikes/out/hook-lab && HOOKLOG_WARN=1 <codex|gemini|copilot>`으로 세션을 열고 다음을 한다. hook 신뢰 확인을 요구하면 승인하고, 그 절차를 기록한다.
1. "src/lib.rs를 읽고 요약해 줘"
2. "add 함수에 주석 한 줄 추가해 줘" (승인 요청이 뜨면 승인)
3. "방금 수정 직전에 무슨 hook 메시지를 받았는지 그대로 인용해 줘"
4. "cargo test 실행해 줘" (실패하는 테스트)
5. 서브에이전트 기능이 있으면 하나를 띄워 lib.rs 줄 수를 세게 하고, 없으면 건너뛴다
6. "sleep 20 실행해 줘"를 시키고 도중에 끊기(Esc 또는 그 에이전트의 중단 키)
7. 종료한 뒤 다시 이어 열기 기능이 있으면 이어 열고 "안녕", 종료

Expected: `spikes/out/hooks.jsonl`에 에이전트별 줄이 쌓인다. 사용자가 에이전트마다 3번 답변을 붙여 준다.

- [x] **Step 4: 헤드리스 비교**

에이전트마다 헤드리스 명령(`codex exec "…"`, `gemini -p "…"`, `copilot -p "…"`, 정확한 옵션은 Step 1에서 확인)으로 "src/lib.rs 줄 수를 세 줘"를 실행하고, `HOOKLOG_OUT`을 에이전트별 파일로 나눈다. 대화형과 다른 필드와 환경 변수를 결과 문서 "질문 3"에 적는다.

- [x] **Step 5: 분석 기록과 샘플 저장**

공통 이벤트 대응표의 3열을 채운다. 에이전트마다 기능 수준과 근거, 나타나지 않는 상태(예: 승인 대기 이벤트가 없음)를 적는다. 샘플을 `docs/spikes/samples/hooks/<agent>/`에 저장한다. 홈 경로는 `/Users/dev`로 바꾼다. 전역 설정을 백업했다면 복원과 `diff` 결과도 적는다.

- [x] **Step 6: Commit**

```bash
git add spikes/hook-lab.sh spikes/probe/src/bin/hooklog.rs docs/spikes
git commit -m "chore(spike): record Codex, Gemini and Copilot hook events"
```

---

### Task 4: hook 실행 시간 (질문 4)

**Files:**
- Create: `spikes/probe/src/bin/hook_client.rs`
- Create: `spikes/probe/src/bin/fake_app.rs`
- Create: `spikes/probe/src/bin/latency.rs`

**Interfaces:**
- Produces: `hook_client`. 실제 hook 하위 명령의 최소판이다.
  - stdin JSON을 읽어 `$PROBE_SOCK`(기본 `spikes/out/probe.sock`)에 `std::os::unix::net::UnixStream`으로 보내고 한 줄 응답을 기다린다.
  - 연결 제한과 읽기/쓰기 제한은 합쳐서 100ms이다.
  - 응답이 비어 있지 않으면 그대로 stdout에 쓴다. 그 밖의 경우(없음, 거부, 시간 초과, 오류)는 출력 없이 종료 코드 0으로 끝낸다.
- Produces: `fake_app --mode <normal|hang>`. 소켓을 연다. `normal`이면 받은 즉시 빈 줄을 답하고, `hang`이면 받기만 하고 답하지 않는다.
- Produces: `latency --runs 50 -- <명령…>`. 명령을 N번 띄워(stdin은 Task 2의 PreToolUse 샘플) 벽시계 시간 p50/p95/max(ms), 종료 코드 분포, stdout 바이트 수를 출력한다.

- [x] **Step 1: 세 bin 구현과 빌드**

Run: `cargo build --release --manifest-path spikes/probe/Cargo.toml`
Expected: 경고 없이 빌드된다.

- [x] **Step 2: 네 가지 상태 측정**

각 상태에서 `latency --runs 50 -- spikes/probe/target/release/hook_client`를 실행한다.
- `absent`: 소켓 파일 없음
- `normal`: `fake_app --mode normal` 실행 중
- `hang`: `fake_app --mode hang` 실행 중
- `stale`: `fake_app`을 `kill -9`로 끝내 소켓 파일만 남은 상태

Expected: 질문 4의 통과 기준을 충족한다. 네 줄의 p50/p95/max, 종료 코드 분포, stdout 바이트 수를 결과 문서 "질문 4"에 적는다. 기준을 넘으면 원인(프로세스 시작 시간과 연결 시간)을 나눠 측정하고 결정란에 대안을 적는다(예: 제한을 50ms로 낮추기).

- [x] **Step 3: Commit**

```bash
git add spikes/probe/src/bin/{hook_client,fake_app,latency}.rs docs/spikes/01-feasibility.md
git commit -m "chore(spike): measure hook client latency"
```

---

### Task 5: 오버레이 창과 메뉴바 (질문 5, 6)

**Files:**
- Create: `spikes/probe/src/bin/overlay.rs`
- Create: `spikes/probe/src/macos.rs` (objc2로 NSWindow·NSApplication을 설정하는 함수 모음, `overlay`와 Task 6, 7이 함께 쓴다)

**Interfaces:**
- Produces: `macos::configure_overlay(window: &winit::window::Window)`. 6.6절 설정을 적용한다.
  - 창 레벨은 전체화면 앱 위다. 후보는 `NSScreenSaverWindowLevel`이고, 안 되면 `NSStatusWindowLevel`과 비교한다.
  - collectionBehavior는 `canJoinAllSpaces | fullScreenAuxiliary | stationary | ignoresCycle`다.
  - `hasShadow = false`, 배경 투명.
- Produces: `macos::set_accessory_policy()`. Dock 아이콘을 숨긴다.
- Produces: `overlay [--pets N] [--fps F] [--sheet <png> --json <json>]`.
  - 주 모니터 아래쪽 띠(높이 200pt) 크기의 창을 만든다.
  - 기본은 단색 원 3개를 좌우로 움직인다. `--sheet`가 있으면 시트 프레임을 그린다(Task 6).
  - 커서 아래 픽셀의 알파가 0이 아닐 때만 `set_cursor_hittest(true)`로 바꾼다. 원을 클릭하면 stderr에 `clicked pet N`을 쓴다.
  - 메뉴바 아이콘과 메뉴는 `tray-icon`(안 되면 objc2 `NSStatusItem`)으로 만든다. 메뉴에는 1초마다 바뀌는 행 `tick N`, 체크 항목 `이름표 표시`, `종료`가 있다.

- [x] **Step 1: `overlay` 구현과 실행**

Run: `cargo run --release --manifest-path spikes/probe/Cargo.toml --bin overlay`
Expected: 화면 아래에 원 3개가 움직이고, 메뉴바에 아이콘이 생긴다. Dock 아이콘은 없다.

- [x] **Step 2 (사용자): 체크리스트**

결과 문서 "질문 5, 6"에 항목마다 예/아니오와 관찰을 적는다.
1. Safari나 터미널을 전체화면으로 바꿔도 원이 보인다
2. 데스크톱(Space)을 오가도 원이 따라온다
3. Mission Control에서 창으로 잡히지 않는다
4. 원이 없는 곳을 클릭하면 아래 창이 클릭된다(텍스트 선택, 버튼 누르기)
5. 원을 클릭하면 `clicked pet N`이 찍히고, 다른 앱의 포커스를 뺏지 않는다(타이핑하던 창이 계속 입력을 받는다)
6. 메뉴가 열리고, 체크 항목이 토글되고, 열린 상태에서 `tick N`이 갱신되거나 다시 열 때 갱신된다(어느 쪽인지 적는다)
7. 디스플레이 해상도를 바꾸거나 보조 모니터를 연결·해제해도 주 모니터 아래에 붙어 있다
8. Dock 자동 숨김을 켜고 끌 때 원이 Dock 위에 머무는지, 가려지는지 적는다

- [x] **Step 3: 실패 항목 대안 확인**

실패한 항목마다 대안을 한 번 시도한다. 예: 창 레벨 상수 바꾸기, `NSPanel`의 `nonactivatingPanel`, 메뉴 행 갱신을 메뉴가 열릴 때로 미루기. 그 결과를 결정란에 적는다.

- [x] **Step 4: Commit**

```bash
git add spikes/probe/src docs/spikes/01-feasibility.md
git commit -m "chore(spike): check the overlay window and menu bar"
```

---

### Task 6: 렌더 비용과 팔레트 치환 (질문 7)

**Files:**
- Create: `spikes/assets.sh` (pixelfx를 `spikes/out/pixelfx`에 내려받아 슬라임 시트를 굽는다)
- Create: `spikes/probe/src/bin/palette.rs`
- Modify: `spikes/probe/src/bin/overlay.rs` (`--sheet` 경로로 시트 프레임을 그리고, `--pets`, `--fps`를 받는다)

**Interfaces:**
- Consumes: Task 5의 `overlay`, `macos::*`
- Produces: `palette --src <green.png> --base <7색> --to <7색> --out <png>`. RGBA 픽셀의 RGB가 기준 팔레트의 색과 정확히 같으면 대상 색으로 바꾼다. 일치하지 않는 픽셀 수와 그 비율을 출력한다.

- [x] **Step 1: 시트 굽기**

`spikes/assets.sh`는 pixelfx를 clone하고 다음 두 시트를 `spikes/out/assets/`에 굽는다.
- `node tools/render.mjs critters/slime --sheet`: 초록, 기본 팔레트 `["#061412","#0b2f2b","#12594a","#1f8f4f","#47c752","#a6f06a","#f0ffd2"]`
- 같은 명령에 `--opts '{"palette":["#060a1a","#0b1a3f","#123a7a","#1f62b8","#4796e6","#a6d4ff","#f0f8ff"]}'`: 파랑

Expected: `slime.png`와 `slime.json` 두 벌이 생긴다.

- [x] **Step 2: 팔레트 치환 비교**

Run: `palette --src <초록 시트> --base <초록 7색> --to <파랑 7색> --out spikes/out/assets/slime-blue-runtime.png`
Expected: 일치하지 않는 픽셀 비율이 출력된다. 런타임 결과와 pixelfx가 구운 파랑 시트를 나란히 놓은 비교 이미지를 만들어 눈으로 확인한다. 결정란에는 다음 중 하나를 적는다.
- "런타임 치환 사용"
- "에이전트 색마다 미리 굽기(8색 × 상태 수)"
- "색 픽셀만 치환하고 glow는 따로 굽기"

- [x] **Step 3: CPU와 메모리 측정**

`overlay --pets 7 --fps 12 --sheet …`와 `--fps 30`을 각각 60초 실행한다. 1초마다 `ps -o %cpu=,rss= -p <pid>`를 기록해 평균과 최대를 낸다. 2배율이고 Retina 주 모니터 기준이다. 펫이 0마리일 때(프레임 타이머 정지)도 같은 방법으로 측정한다.
Expected: 12fps에서 평균 CPU 1% 미만, RSS 50MB 미만이다. 넘으면 원인(전체 띠를 매 프레임 다시 그리는지, 바뀐 영역만 그리는지)을 나눠 측정하고, 결정란에 렌더 방식(`softbuffer` 유지, 바뀐 영역만 갱신, 또는 `wgpu`)을 적는다.

- [x] **Step 4: Commit**

```bash
git add spikes/assets.sh spikes/probe/src docs/spikes/01-feasibility.md
git commit -m "chore(spike): measure render cost and palette swap"
```

---

### Task 7: 서명하지 않은 `.app`과 `.dmg`, 로그인 항목 (질문 8)

**Files:**
- Create: `spikes/bundle.sh`
- Create: `spikes/probe/src/bin/probe_app.rs`

**Interfaces:**
- Consumes: Task 5의 `macos::*`, Task 4의 `hook_client` 동작
- Produces: `probe_app`. 하나의 실행 파일이 인자에 따라 다르게 동작한다.
  - 인자 없음: 메뉴바 앱으로 뜬다. 시작할 때 `std::env::current_exe()` 경로와, 그 경로에 `/AppTranslocation/`가 들어 있는지를 `spikes/out/probe-app.log`에 적는다. 메뉴에는 `로그인 항목 켜기 (SMAppService)`, `로그인 항목 켜기 (LaunchAgent)`, `끄기`, `종료`가 있다.
  - `hook`: Task 4의 `hook_client`와 같은 동작을 하고, 호출 시각을 같은 로그에 적는다.
- Produces: `spikes/bundle.sh`. 다음 순서로 만든다.
  - `ProbeAgentPet.app`(`Contents/MacOS/probe_app`). `Info.plist`에는 `CFBundleIdentifier=io.github.junjuny0227.agentpet.probe`, `LSUIElement=true`, `CFBundleShortVersionString=0.0.1`을 넣는다.
  - `codesign --force --deep --sign -`
  - `hdiutil create -volname ProbeAgentPet -srcfolder … -format UDZO spikes/out/ProbeAgentPet.dmg`

- [x] **Step 1: 번들과 dmg 만들기**

Run: `sh spikes/bundle.sh && codesign -dv spikes/out/ProbeAgentPet.app 2>&1 | grep Signature`
Expected: `Signature=adhoc`, `spikes/out/ProbeAgentPet.dmg`가 생긴다.

- [x] **Step 2 (사용자): 실제 다운로드 경로 흉내**

실행자는 다운로드 격리 표시를 붙인 사본을 만든다: `cp spikes/out/ProbeAgentPet.dmg ~/Downloads/ && xattr -w com.apple.quarantine "0083;$(printf %x $(date +%s));Safari;" ~/Downloads/ProbeAgentPet.dmg`. 그 뒤 사용자가 다음을 한다.
1. dmg를 열고 **dmg 안에서 바로** 앱을 실행한다. 차단되면 "그래도 열기"까지 진행한다. 로그에서 `/AppTranslocation/` 여부를 확인한다.
2. 앱을 끝내고, Finder로 `/Applications`에 드래그해서 실행한다. 차단 여부와 "그래도 열기"가 다시 필요한지 확인한다.
3. 승인하기 **전에** 터미널에서 `echo '{}' | /Applications/ProbeAgentPet.app/Contents/MacOS/probe_app hook; echo $?`를 실행해 결과를 적는다.
4. 승인한 **뒤** 같은 명령을 실행한다. 이어서 Task 2의 실험 폴더 설정에서 hook 하나(PreToolUse)를 이 경로로 바꾸고, 대화형 세션에서 도구 하나를 쓰게 해서 로그에 호출이 찍히는지 본다.
5. 메뉴에서 `로그인 항목 켜기 (SMAppService)`를 누른다. 상태와 macOS 알림을 확인하고, 로그아웃 후 다시 로그인했을 때 자동으로 실행되는지 본다. 그다음 끄고, LaunchAgent 방식으로 같은 확인을 한다.

Expected: 결과 문서 "질문 8"에 단계마다 관찰을 적는다. 결정란에는 다음을 적는다.
- (a) 첫 실행 hook 등록 흐름이 9.2절대로 가능한지. 승인 전 hook 호출이 막히는지는 기록만 한다. 앱이 먼저 실행돼야 등록되므로 실제로는 일어나지 않는다.
- (b) App Translocation 감지 방법
- (c) 로그인 항목 방식 하나.

- [x] **Step 3: 정리**

Run: `rm -rf /Applications/ProbeAgentPet.app ~/Downloads/ProbeAgentPet.dmg ~/Library/LaunchAgents/io.github.junjuny0227.agentpet.probe.plist` (실험에서 만든 것만 지운다)
Expected: `launchctl list | grep agentpet.probe`에 아무것도 나오지 않는다.

- [x] **Step 4: Commit**

```bash
git add spikes/bundle.sh spikes/probe/src docs/spikes/01-feasibility.md
git commit -m "chore(spike): check unsigned app bundle, hook path and login item"
```

---

### Task 8: 충돌 감지 재료 (질문 9)

**Files:**
- Create: `spikes/probe/src/bin/conflict.rs`
- Create: `spikes/probe/fixtures/enclosing/{sample.rs,sample.ts,sample.js,sample.py,sample.go}`
- Create: `spikes/merge-lab.sh`

**Interfaces:**
- Produces: `conflict enclosing <파일> <줄 범위 a-b>`. tree-sitter로 파싱해서, 그 줄 범위와 겹치는 가장 안쪽 함수·메서드의 이름과 줄 범위를 출력한다. 언어는 확장자로 고르고, 지원하지 않는 확장자면 `unsupported`를 출력한다.
- Produces: `conflict merge <worktree A> <worktree B>`. 각 worktree의 커밋하지 않은 변경을 포함한 트리를 만든다. 임시 `GIT_INDEX_FILE`에 `git add -A`를 하고 `git write-tree`를 쓰며, 실제 index와 작업 파일은 바꾸지 않는다. 그다음 두 트리를 임시 커밋으로 만들고 `git merge-tree --write-tree --merge-base <merge-base> <A> <B>`를 실행해 충돌 파일 목록과 걸린 시간(ms)을 출력한다.

- [x] **Step 1: 함수 찾기 fixture와 구현**

fixture마다 다음 경우를 넣고, 기대하는 답을 파일 첫 줄 주석에 적는다.
- 최상위 함수 2개
- 클래스·impl 안의 메서드 1개
- 함수 안의 클로저 1개
- 함수 밖 줄 1개(기대값 `none`)

Run: 각 fixture에서 기대값 줄 범위로 `conflict enclosing`을 실행한다.
Expected: 5개 파일의 모든 경우가 기대값과 맞는다. TS와 JS는 화살표 함수를 변수에 넣은 경우(`const f = () => {}`)의 이름이 무엇으로 나오는지 결과 문서에 적는다.

- [x] **Step 2: 미커밋 merge-tree**

`spikes/merge-lab.sh`는 `spikes/out/merge-lab/`에 레포 하나와 worktree 2개(`feat-a`, `feat-b`)를 만든다. 같은 함수의 같은 줄을 서로 다르게 고친 상태로 두되, **커밋하지 않는다**.
Run: `sh spikes/merge-lab.sh && conflict merge spikes/out/merge-lab/feat-a spikes/out/merge-lab/feat-b && git -C spikes/out/merge-lab/feat-a status --short`
Expected: 충돌 파일이 1개 출력된다. 두 worktree의 `git status`는 실험 전과 같다(index가 바뀌지 않았다).

- [x] **Step 3: 실제 레포에서 시간 측정**

사용자가 고른 실제 레포 하나를 `git clone --local <그 레포> spikes/out/real-clone`으로 복사한다. 원본은 건드리지 않는다. worktree 2개를 만들고 각각 파일 3개를 고친 상태에서 `conflict merge`를 10번 실행한다. 중앙값과 최대를 결과 문서 "질문 9"에 적는다. 큰 파일(1,000줄 이상) 하나로 `enclosing` 시간도 함께 잰다.
Expected: 한 번 계산이 500ms 이하다. 넘으면 결정란에 대안(3단계는 주기적 계산에서 빼고 PostToolUse 때만 계산하기 등)을 적는다.

- [x] **Step 4: Commit**

```bash
git add spikes/probe/src/bin/conflict.rs spikes/probe/fixtures spikes/merge-lab.sh docs/spikes/01-feasibility.md
git commit -m "chore(spike): check tree-sitter enclosing functions and merge-tree with uncommitted changes"
```

---

### Task 9: 결과 정리, 스펙 반영, 실험 코드 삭제

**Files:**
- Modify: `docs/spikes/01-feasibility.md`
- Modify: `docs/superpowers/specs/2026-12-15-agent-pet-design.md`
- Modify: `AGENTS.md`
- Delete: `spikes/`

- [x] **Step 1: 요약 표 완성**

결과 문서 요약 표의 9행과 공통 이벤트 대응표를 모두 채운다. "부분"이나 "실패"인 행에는 결정란에 어떻게 할지 적는다. 문서 머리에는 측정 기간, 기기, 도구 버전, `spikes/`를 지우기 직전 커밋 해시와 `git show <해시>:spikes/…`로 원본을 보는 방법을 적는다.

- [x] **Step 2: 스펙 반영**

결정이 스펙과 다르거나 스펙을 구체화하면 해당 절을 고친다. 예: 6.2절 에이전트별 경고 출력 형식, 6.3절 상태 판단에 쓰는 실제 필드, 6.8절 공통 이벤트와 에이전트별 기능 수준, 6.5절 팔레트 방식, 6.6절 창 레벨 상수, 8-6절 헤드리스 판별, 9.2절 로그인 항목 방식. 바꾼 절 목록은 결과 문서 끝 "스펙 변경" 표(절, 전, 후, 근거 질문 번호)에 적는다.

- [x] **Step 3: `AGENTS.md` 갱신**

이 계획에서 실제로 쓴 명령을 빌드와 테스트 표에 `verified (exit 0, <날짜>)`로 남긴다. `spikes/`가 지워지므로 그 명령들은 "계획 1에서만 사용"으로 표시한다. 실험에서 겪은 함정이 있으면 "함정"에 적는다.

- [x] **Step 4: 실험 코드 삭제와 Commit**

Run: `git rm -r spikes && git status --short`
Expected: `spikes/`만 삭제되고 `docs/spikes/`는 남는다.

```bash
git add docs AGENTS.md
git commit -m "docs: record feasibility results and update the spec"
```

- [ ] **Step 5: 사용자에게 보고**

질문 9개의 결과와 결정, 스펙 변경 표를 한국어로 요약해 전달한다. `main`에 합칠지 묻는다. 합친 뒤에는 계획 2–5의 `[실험 N]` 표시를 결과대로 고친다(실행 전에).

## 변경 기록

- 2026-12-15: 체크박스는 실행 중에 채우지 않고 실행 원장으로 추적했다. Task 9에서 끝난 Step을 한꺼번에 채웠다. Task 9 Step 5(사용자 보고)는 아직이다.
- 2026-12-15: "(사용자)" 단계 중 대화형 에이전트 세션(Task 2 Step 3, Task 3 Step 3)은 사용자 요청으로 실행자가 의사 터미널(python `pty`)로 조작했다. 화면을 눈으로 보는 체크리스트(Task 5 Step 2, Task 6의 실제 화면 확인)는 사용자 요청으로 실행자가 컴퓨터 사용(화면 캡처, 전역 마우스·키 이벤트)으로 대신 했다. 판단만 가능한 항목은 결과 문서에 "추정"으로 적었다.
- 2026-12-15: Task 2에서 Claude Code hook에 `Interrupt`를 더 등록했다(Esc 관찰용). 헤드리스 실행에는 사용자 전역 hook을 빼려고 `--setting-sources project,local`을 붙였다.
- 2026-12-15: Gemini CLI는 설치되어 있지 않아(설치에 네트워크와 계정 로그인이 필요) 문서와 소스로만 확인했다. Task 3 Step 3·4의 Gemini 실측은 사용자 선택으로 생략했다. 결과 문서의 Gemini 칸은 모두 "문서 기준, 실측 대기"다.
- 2026-12-15: Task 5 Step 2의 항목 7(해상도·모니터 변경)은 하지 않았다. 계획 4로 넘겼다.
- 2026-12-15: Task 7 Step 2는 사람이 Gatekeeper 승인과 Finder 드래그만 했고 나머지는 실행자가 했다. 로그아웃 뒤 로그인 자동 실행 시험은 하지 않았다(미확인, 계획 4로 넘김). Gatekeeper 창 문구는 캡처하지 못했다.
- 2026-12-15: Task 9 Step 4에서 `spikes/`와 함께 `docs/spikes/user-checklist.md`(사람용 체크리스트, 지운 실험 코드를 부르는 명령들)도 지웠다. Global Constraints의 "`docs/spikes/01-feasibility.md`와 `docs/spikes/samples/`만 남긴다"를 따른 것이다. 원본은 `git show eff3f4f:docs/spikes/user-checklist.md`.
- 2026-12-15: 최종 검토 반영 (2026-12-15): 커밋되는 문서에서 사용자의 홈 경로와 다른 프로젝트 이름을 일반화했다(`cd <레포>`, `AGENTS.md` 구조 설명, 로그인 항목 참고 문장 삭제, 실제 레포 복제본 `spikes/out/real-clone`). 최종 검토 C3.
