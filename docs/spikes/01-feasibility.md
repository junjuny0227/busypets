# 실현 가능성 실험 결과

계획: `docs/superpowers/plans/2026-12-15-01-feasibility-spike.md`
스펙: `docs/superpowers/specs/2026-12-15-agent-pet-design.md`

## 실험 환경

- 측정 기간:
- 기기:
- 도구 버전: Rust / macOS / Claude Code 2.1.347 / Codex CLI / Gemini CLI / Copilot CLI / git

## 요약

| 질문 | 결과(통과/실패/부분) | 근거(측정값, 명령, 관찰) | 결정 |
|---|---|---|---|
| 1. v1 에이전트 4개(Claude Code, Codex CLI, Gemini CLI, Copilot CLI)가 각각 어떤 hook 이벤트를 주는가? | Claude Code: 부분(헤드리스로 12개 중 11개 확인, Notification과 Esc·`/clear`는 사용자 시나리오 대기) | 헤드리스 실행 10회(r1–r8), `docs/spikes/samples/hooks/claude/` | Claude Code 열 채움. 서브에이전트 도구 호출은 부모 `session_id` + `agent_id` |
| 2. 에이전트마다 수정 직전 hook에서 수정을 막지 않고 경고만 넣을 수 있는가? | Claude Code: 통과 | r3에서 경고 출력 후 Edit 성공, transcript에 `<system-reminder>`로 들어간 원문 확인, r2b에서 Claude가 인용 | Claude Code 수준 "전체" |
| 3. 에이전트마다 헤드리스 실행(`claude -p`, `codex exec`, `gemini -p`, `copilot -p`)을 대화형 세션과 구별할 수 있는가? | Claude Code: 부분(헤드리스 쪽 값 확인, 대화형 hook 값은 사용자 시나리오 대기) | hook 환경 변수 `CLAUDE_CODE_ENTRYPOINT=sdk-cli`, `CLAUDE_CODE_SESSION_ATTENDED=0`(TTY 없음과 의사 TTY 모두) | 잠정: `CLAUDE_CODE_ENTRYPOINT`(sdk-cli)를 주 신호로(의사 TTY에서도 같음, 대화형 비교 후 확정) |
| 4. hook 실행 파일의 전체 실행 시간은 어느 정도인가? | | | |
| 5. `winit`과 `objc2`로 만든 투명 창이 전체화면 앱 위, 모든 Space에 보이고, 포커스를 뺏지 않고, 펫 픽셀 밖의 클릭은 아래로 통과시키는가? | | | |
| 6. 메뉴바 아이콘과 메뉴(체크 항목, 동적 행)가 `winit` 이벤트 루프와 함께 동작하는가? | | | |
| 7. 펫 7마리를 그릴 때 CPU와 메모리가 예산 안에 드는가? | | | |
| 8. 서명하지 않은(ad-hoc) `.app`을 `.dmg`로 받았을 때 "그래도 열기" 뒤에 hook이 앱 안의 실행 파일을 문제없이 부르는가? | | | |
| 9. tree-sitter로 Rust, TS/JS, Python, Go의 "바뀐 줄을 감싸는 함수"를 찾을 수 있는가? | | | |

## 질문 1

- 질문: v1 에이전트 4개(Claude Code, Codex CLI, Gemini CLI, Copilot CLI)가 각각 어떤 hook 이벤트를 주는가? payload를 6.8절 공통 이벤트로 바꿀 수 있는가? 프로젝트 범위 설정이 되는가? 서브에이전트의 도구 호출은 어느 세션 id로 오는가?
- 통과 기준: 에이전트마다 공통 이벤트 대응표와 실제 샘플 JSON이 있다. 대응하는 이벤트가 없는 공통 이벤트는 "없음"과 그 영향(나타나지 않는 상태)을 적는다
- 스펙: 3, 5.3, 6.3, 6.8절

### 공통 이벤트 대응표

| 공통 이벤트 | Claude Code | Codex CLI | Gemini CLI | Copilot CLI |
|---|---|---|---|---|
| 세션 시작 | `SessionStart`. `source`가 `startup`이면 새 세션. `resume`·`compact`(그리고 문서상 `clear`·`fork`)에서도 다시 온다. `resume`·`compact`는 같은 `session_id`로 왔다(헤드리스 r2b, r7). `clear`의 `session_id`는 대기: 사용자 시나리오 (user-checklist.md Task 2) | | | |
| 세션 끝 | `SessionEnd`. `reason`: `clear`, `resume`, `logout`, `prompt_input_exit`, `other`. 헤드리스는 매번 `other` | | | |
| 프롬프트 제출 | `UserPromptSubmit`(`prompt`). 헤드리스 `-p "/compact"`에서는 오지 않았다(r7) | | | |
| 도구 시작 | `PreToolUse`. 종류는 `tool_name`으로 판별: `Read`·`Grep`·`Glob` → 읽기, `Edit`·`Write`·`MultiEdit`·`NotebookEdit` → 파일 수정(`tool_input.file_path`는 절대 경로, `Edit`는 `old_string`·`new_string`), `Bash` → 명령 실행(`tool_input.command`), `Agent` → 기타(서브에이전트 실행). `agent_id`가 있으면 서브에이전트 안의 도구 호출 | | | |
| 도구 끝 | 성공 `PostToolUse`(`tool_response`, `duration_ms`), 실패 `PostToolUseFailure`(`error`, `is_interrupt`). `tool_use_id`로 시작과 짝. Bash 종료 코드가 0이 아니면 실패로 온다(r4b). 권한 거부나 다른 hook이 막은 호출은 둘 다 오지 않는다(r2, r6) | | | |
| 승인 대기 | `PermissionRequest`(`tool_name`, `tool_input`, `permission_suggestions`. `tool_use_id` 없음). 헤드리스에서도 오고 곧바로 거부된다(r6). `Notification`(`notification_type: permission_prompt`)은 대기: 사용자 시나리오 (user-checklist.md Task 2) | | | |
| 서브에이전트 시작 | `SubagentStart`(`agent_id`, `agent_type`) | | | |
| 서브에이전트 끝 | `SubagentStop`(`agent_id`, `agent_type`, `agent_transcript_path`, `last_assistant_message`). `/compact` 요약기도 `SubagentStart` 없이 `agent_type: ""`인 `SubagentStop`을 보낸다(r7). 시작에서 본 `agent_id`만 센다 | | | |
| 응답 완료 | `Stop`(`last_assistant_message`, `stop_hook_active`). Esc로 끊었을 때 오는지는 대기: 사용자 시나리오 (user-checklist.md Task 2). Esc 전용 `Interrupt` 이벤트(v2.1.335+)도 함께 등록해 관찰한다 | | | |
| 컨텍스트 압축 | `PreCompact`(`trigger`: `manual`·`auto`, `custom_instructions`). 뒤이어 같은 `session_id`로 `SessionStart(source: compact)`가 온다(r7, `/compact`를 `-p`로 보냄). 대화형 `/compact`는 대기: 사용자 시나리오 (user-checklist.md Task 2) | | | |

### Claude Code: 문서 확인

출처(2026-12-15 확인): Claude Code hooks 레퍼런스 https://code.claude.com/docs/en/hooks (Context7 `/websites/code_claude`로 조회, 같은 페이지의 `hooks.md` 원문을 WebFetch로 읽음), hooks 가이드 https://code.claude.com/docs/en/hooks-guide, `claude --help`(2.1.347).

공통 입력 필드(모든 이벤트): `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `prompt_id`(첫 입력 전에는 없음), `permission_mode`(`default`·`plan`·`acceptEdits`·`auto`·`dontAsk`·`bypassPermissions`), `effort`. 서브에이전트 안에서 실행되면 `agent_id`, `agent_type`이 붙는다. 실제로는 도구 이벤트에 `model`, `context_window`도 왔다.

| 이벤트 | 존재 | matcher | 문서상 이벤트별 payload 필드 |
|---|---|---|---|
| SessionStart | 있음 | 있음(`startup`·`resume`·`clear`·`compact`·`fork`) | `source`, `model`(선택), `agent_type`(`--agent`일 때), `session_title`(선택). `resume`·`fork`에서는 `seconds_since_last_response`, `context_tokens`, `prompt_cache_likely_expired`, `estimated_cache_write_usd` |
| SessionEnd | 있음 | 있음(`reason` 값) | `reason`: `clear`, `resume`, `logout`, `prompt_input_exit`, `other` |
| UserPromptSubmit | 있음 | 없음 | `prompt`, `session_title`(선택) |
| PreToolUse | 있음 | 있음(도구 이름) | `tool_name`, `tool_input`, `tool_use_id`, MCP면 `mcp_server` |
| PostToolUse | 있음 | 있음(도구 이름) | `tool_name`, `tool_input`, `tool_response`, `tool_use_id`, `duration_ms`(선택) |
| PostToolUseFailure | 있음 | 있음(도구 이름) | `tool_name`, `tool_input`, `tool_use_id`, `error`, `is_interrupt`(선택), `duration_ms`(선택). 문서: 실행 중인 도구를 취소하면 이 hook은 오지 않는다 |
| Notification | 있음 | 있음(`notification_type`) | `message`, `title`(선택), `notification_type`(`permission_prompt`, `idle_prompt`, `agent_needs_input` 등) |
| PermissionRequest | 있음 | 있음(도구 이름) | `tool_name`, `tool_input`, `permission_suggestions`(선택). `tool_use_id` 없음 |
| SubagentStart | 있음 | 있음(`agent_type`) | `agent_id`, `agent_type` |
| SubagentStop | 있음 | 있음(`agent_type`) | `agent_id`, `agent_type`, `agent_transcript_path`, `last_assistant_message`, `stop_hook_active`, `background_tasks`, `session_crons`. 내부 에이전트는 `agent_type`이 빈 문자열일 수 있다 |
| Stop | 있음 | 없음 | `stop_hook_active`, `last_assistant_message`, `background_tasks`, `session_crons` |
| PreCompact | 있음 | 있음(`manual`·`auto`) | `trigger`, `custom_instructions` |
| (참고) Interrupt | 있음(v2.1.335+) | 없음 | Esc 등으로 턴이 끊길 때. `source`(`user`·`session`·`system`), `reason`(`stop`·`permission_denied`·`rewind`·`other`), `via`(선택). 스펙의 12개에는 없지만 Esc 관찰용으로 함께 등록했다 |

- 수정을 막지 않고 컨텍스트만 넣는 출력(질문 2): 종료 코드 0, stdout에 `{"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"..."}}`. `permissionDecision`을 넣지 않으면 평소 권한 흐름이 그대로 간다. 문서: `additionalContext`는 system reminder로 감싸여 hook이 실행된 자리에 들어가고, 10,000자를 넘으면 파일로 빠진다. PreToolUse의 일반 텍스트 stdout은 Claude에게 가지 않는다. 종료 코드 2는 막기, 그 밖의 0 아닌 코드는 막지 않는 오류다.
- timeout: hook 항목의 `timeout`(초). 기본값은 `command` hook 600초, `UserPromptSubmit` 30초, `SessionEnd`는 전체 1.5초 예산, `Interrupt` 30초.
- 설정 위치: `~/.claude/settings.json`(사용자), `.claude/settings.json`(프로젝트, 공유), `.claude/settings.local.json`(프로젝트, 로컬). 실험은 마지막 것만 썼다. 문서: `-p`와 SDK 세션은 폴더 신뢰 창 없이 신뢰한 것으로 보고 프로젝트 hook을 실행한다. 대화형은 신뢰를 수락해야 실행한다.

### Claude Code: 헤드리스 실행 기록

모두 `spikes/out/hook-lab`에서, 셸의 `claude` 래퍼 스크립트를 거치지 않고 설치된 `claude` 실행 파일(2.1.347)을 직접, 깨끗한 환경(`env -i`로 HOME, USER, PATH, LANG, `TERM=xterm-256color`, `TERM_PROGRAM`만 남김)에서 실행했다. 실행기는 TTY가 없는 프로세스다(r8만 의사 TTY). 기록 파일은 `spikes/out/hooks-headless.jsonl`(71줄, 커밋 안 함). 공통 옵션은 `--output-format json --model sonnet --max-budget-usd 0.5`(r5는 1). r3부터는 사용자가 따로 설치한 전역 hook의 간섭을 빼려고 `--setting-sources project,local`을 붙였다.

| 실행 | 명령(요지) | 관찰한 이벤트 |
|---|---|---|
| r1 | `-p "src/lib.rs 줄 수를 세 줘" --allowedTools Read,Bash` (Step 4 원문) | SessionStart(startup) → UserPromptSubmit → PreToolUse(Bash) → PostToolUse(Bash) → Stop → SessionEnd(other) |
| r2 | `HOOKLOG_WARN=1`, add에 주석 추가, `--allowedTools Read,Edit --permission-mode acceptEdits`, 사용자 설정 포함 | 경고 출력. 첫 Edit는 사용자 전역 hook(파일을 처음 고치기 전에 확인을 요구하는 hook)이 막음(이 호출은 Post 이벤트 없음), Claude가 grep 후 다시 Edit해 성공 |
| r2b | `--resume <r2 id>` 받은 hook 메시지 원문 인용 요청 | SessionStart(resume, **같은 session_id**) → UserPromptSubmit → Stop → SessionEnd |
| r3 | `HOOKLOG_WARN=1`, mul에 주석 추가, `acceptEdits`, `project,local`만 | PreToolUse(Edit, 경고 출력) → PostToolUse(Edit). 수정 성공 |
| r4 | `cargo test` 실행 요청 | Claude가 `cargo test 2>&1 \| tail -40`으로 실행 → 파이프 때문에 PostToolUse(성공) |
| r4b | 파이프 없이 `cargo test`만 실행 요청 | PreToolUse(Bash) → **PostToolUseFailure**(`error: "Exit code 101 …"`, `is_interrupt: false`) |
| r5 | Agent 도구로 서브에이전트 2개 동시 실행 | PreToolUse(Agent) → SubagentStart ×2(겹침) → 서브에이전트의 PreToolUse/PostToolUse(Read) → SubagentStop ×2 → PostToolUse(Agent) ×2 → Stop |
| r6 | Edit 요청, `--allowedTools Read --permission-mode default` | PreToolUse(Edit) → **PermissionRequest**(Edit) → (자동 거부, Post 이벤트 없음) → Stop |
| r7 | `-p "/compact" --resume <r5 id>` | SessionStart(resume) → **PreCompact**(manual) → SubagentStop(`agent_type: ""`, 짝 없는 내부 요약기) → SessionStart(compact, 같은 session_id) → SessionEnd. UserPromptSubmit 없음 |
| r8 | `script -q /dev/null env -i … claude -p "안녕이라고만 답해 줘" --setting-sources project,local` (의사 TTY에서 실행, 기록은 `spikes/out/hooks-pty-p.jsonl`) | SessionStart → UserPromptSubmit → Stop → SessionEnd. 질문 3 확인용 |

헤드리스에서 보지 못한 것: Notification, Interrupt, Esc 뒤의 순서, `/clear`. 모두 대기: 사용자 시나리오 (user-checklist.md Task 2).

### 결과

**Claude Code** (헤드리스 기준. 대화형은 사용자 시나리오 대기)
- 스펙 3절의 12개 이벤트는 모두 현재 문서에 있다. 헤드리스로 11개를 실제로 받았다(Notification 빼고). 샘플: `docs/spikes/samples/hooks/claude/`.
- 프로젝트 범위 설정 `.claude/settings.local.json`의 hook이 `claude -p`에서 바로 실행된다.
- 서브에이전트의 도구 호출은 **부모와 같은 `session_id`**로 오고, `agent_id`(예: `a273362b590ca56e3`)와 `agent_type`(예: `general-purpose`)이 붙는다. 같은 `agent_id`가 SubagentStart·SubagentStop에도 온다. 부모의 도구 호출에는 `agent_id`가 없다. 동시에 띄운 두 서브에이전트는 서로 다른 `agent_id`로 구별된다.
- `--resume`(`-p`)과 `/compact`에서 `session_id`는 바뀌지 않는다. 대신 SessionStart가 `source: resume`/`compact`로 다시 온다. `/clear`와 대화형 `--resume`은 대기: 사용자 시나리오 (user-checklist.md Task 2).
- 6.3절 상태 판단에 필요한 필드가 모두 있다: `tool_name`, `tool_input.command`(Bash), `tool_input.file_path`(Edit/Write/Read, 절대 경로), `tool_input.old_string`·`new_string`(Edit), `tool_use_id`, `agent_id`, `cwd`.
- Esc 뒤의 이벤트 순서(Stop이 오는지, Interrupt, SubagentStop이 빠지는지): 대기: 사용자 시나리오 (user-checklist.md Task 2).

### 근거

- 실행 명령과 이벤트 순서: 위 "헤드리스 실행 기록" 표. 원본 `spikes/out/hooks-headless.jsonl`, 각 실행의 결과 JSON `spikes/out/run-*.json`.
- 샘플(모두 헤드리스에서 기록, 파일마다 `_note`에 실행 번호): `SessionStart.json`, `SessionStart.resume.json`, `SessionStart.compact.json`, `SessionEnd.json`, `UserPromptSubmit.json`, `PreToolUse.json`(Edit, 경고 출력), `PreToolUse.subagent.json`(서브에이전트 안 Read, `agent_id` 있음), `PostToolUse.json`, `PostToolUseFailure.json`, `PermissionRequest.json`, `SubagentStart.json`, `SubagentStop.json`, `SubagentStop.compact-internal.json`, `Stop.json`, `PreCompact.json`. 샘플은 hooklog 한 줄 전체이고 hook stdin은 `input` 필드다.

### 결정

**Claude Code**
- 연결부는 SessionStart의 `source`가 `startup`이 아니어도 같은 `session_id`면 기존 펫을 그대로 쓴다(`resume`, `compact`에서 펫이 새로 생기지 않게).
- 서브에이전트 수는 SubagentStart에서 본 `agent_id` 집합으로 센다. 모르는 `agent_id`의 SubagentStop(예: `/compact` 요약기)은 무시한다.
- 서브에이전트 안의 도구 호출(`agent_id` 있음)은 부모 세션의 펫 상태에 넣는다. 충돌 감지에서 파일 경로는 부모 세션의 것으로 본다.
- 도구 시작 뒤 Post 이벤트가 안 올 수 있다(권한 거부, 다른 hook의 차단). 상태는 다음 이벤트나 Stop으로 넘어가게 하고, `tool_use_id` 짝을 기다리지 않는다.
- 에러 상태는 PostToolUseFailure로 켠다. Bash 종료 코드 0이 아니면(테스트 실패 포함) 온다. 파이프 뒤에 숨은 실패는 감지하지 못한다.
- Esc, Notification, `/clear` 관련 결정은 사용자 시나리오 결과를 보고 정한다.

## 질문 2

- 질문: 에이전트마다 수정 직전 hook에서 수정을 막지 않고 경고만 넣을 수 있는가? 에이전트가 그 문구를 실제로 받는가?
- 통과 기준: 에이전트마다 출력 형식이 확정되고, 에이전트가 받은 문구를 그대로 인용한다. 안 되는 에이전트는 기능 수준을 "경고 없음"으로 정한다
- 스펙: 5.4, 6.2, 6.8절

### 결과

**Claude Code: 통과(헤드리스로 확인).** PreToolUse에서 수정을 막지 않고 경고를 넣을 수 있고, Claude가 그 문구를 받는다.

- 출력 형식(종료 코드 0, stdout):

  ```json
  {"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"<경고 문구>"}}
  ```

  `permissionDecision`은 넣지 않는다. 넣지 않으면 평소 권한 흐름(승인 창, `acceptEdits` 등)이 그대로 간다. "허용" 값을 따로 줄 필요가 없다.
- 대상 도구: `tool_name`이 `Edit`, `Write`, `MultiEdit`, `NotebookEdit`일 때만 출력한다(`hooklog`의 `warning_output`).
- r3(사용자 전역 hook 없이)에서 경고를 출력한 Edit가 그대로 성공했다(PreToolUse(Edit, 경고) → PostToolUse(Edit), 파일 바뀜). hook 실행 시간은 transcript 기록상 14ms였다.
- Claude는 경고를 tool 결과 뒤의 system reminder로 받는다. r3 transcript(`~/.claude/projects/…/652d72c1-….jsonl`, 읽기만 함)에 기록된 실제 주입 원문:

  ```
  <system-reminder>
  PreToolUse:Edit hook additional context: ⚠ agent-pet: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).
  </system-reminder>
  ```

- Claude가 받은 문구를 직접 인용한 답(r2b, `claude -p --resume <r2 id> "방금 Edit 직전이나 직후에 hook이나 system reminder로 받은 메시지가 있으면 … 원문 그대로 인용해 줘"`)에서 해당 부분:

  ```
  PreToolUse:Edit hook additional context: ⚠ agent-pet: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).
  ```

  인용을 요청하지 않은 r2, r3에서도 Claude는 최종 답에 경고를 스스로 언급했다(r3: "편집할 때 agent-pet 훅이 경고를 띄웠습니다. `codex · fix-session`(워크트리 `fix-session`)이 `src/auth.rs`의 `verify_token()`을 수정 중이라 병합 충돌이 날 수 있다는 내용입니다 …").
- 다른 hook이 같은 Edit를 막아도(r2의 사용자 전역 hook) 우리 `additionalContext`는 전달됐다.
- 대화형 세션에서의 인용(시나리오 3번)은 대기: 사용자 시나리오 (user-checklist.md Task 2).

### 근거

- `docs/spikes/samples/hooks/claude/PreToolUse.json`(`"warned": true`), `PostToolUse.json`(같은 `tool_use_id`).
- `spikes/out/run-r2b-resume-quote.json`(Claude의 인용 답), `spikes/out/run-r3-edit-clean.json`.
- 문서: https://code.claude.com/docs/en/hooks 의 "PreToolUse decision control", "Add context for Claude".

### 결정

- Claude Code 연결부의 수준은 **전체**다.
- 경고는 위 형식으로 출력하고 `permissionDecision`은 넣지 않는다. Claude는 문구 앞에 `PreToolUse:Edit hook additional context:`가 붙은 system reminder로 받는다.
- 관찰: 실험 문구가 실제 상황(`src/auth.rs`의 `verify_token()`)과 다르면 Claude는 "파일과 함수가 다르다"고 판단하고 그대로 진행했다. 경고에는 실제 파일과 함수 이름을 정확히 넣어야 한다.

## 질문 3

- 질문: 에이전트마다 헤드리스 실행(`claude -p`, `codex exec`, `gemini -p`, `copilot -p`)을 대화형 세션과 구별할 수 있는가?
- 통과 기준: 에이전트마다 구별에 쓸 필드나 환경 변수가 있거나, 구별할 수 없다고 확인된다
- 스펙: 8-6절

### 결과

**Claude Code: 부분(잠정).** 헤드리스 쪽 값은 확인했다. 대화형 hook에서 같은 값이 어떻게 오는지는 대기: 사용자 시나리오 (user-checklist.md Task 2, 12번 포함).

| 항목 | 헤드리스, TTY 없음(r1–r7, 71줄) | 헤드리스, 의사 TTY(r8, 4줄) | 대화형 |
|---|---|---|---|
| hook 환경 변수 `CLAUDE_CODE_ENTRYPOINT` | `sdk-cli` | `sdk-cli` | 대기. 참고: 대화형 Claude Code 세션의 Bash 도구 환경에서는 `cli`였다(hook 프로세스가 아님) |
| hook 환경 변수 `CLAUDE_CODE_SESSION_ATTENDED` | `0` | `0` | 대기. 참고: 위와 같은 Bash 도구 환경에서는 `1` |
| hook 환경 변수 `CLAUDE_CODE_CHILD_SESSION` | `1` | `1` | 대기 |
| payload 필드 | 헤드리스를 표시하는 필드 없음(문서에도 없음). `permission_mode`는 실행 옵션값 그대로(`default`, `acceptEdits`) | 같음 | 대기 |
| `isatty` (hook 프로세스의 stdin/stdout/stderr) | 모두 `false` | 모두 `false` | hook stdin은 항상 파이프라서 구별에 못 쓸 것으로 본다. 대기 |
| 기타 | transcript 각 줄의 `"entrypoint": "sdk-cli"` | | 대기 |

### 근거

- `spikes/out/hooks-headless.jsonl`의 71줄 모두 `env.CLAUDE_CODE_ENTRYPOINT == "sdk-cli"`, `env.CLAUDE_CODE_SESSION_ATTENDED == "0"`이다. 샘플의 `env` 필드에서도 볼 수 있다.
- 헤드리스 실행은 `env -i`로 환경을 비우고 했다. 따라서 세 값(`CLAUDE_CODE_CHILD_SESSION=1` 포함)은 실행기 쪽에서 물려받은 것이 아니고 `claude`가 hook에 넣은 값이다. `CHILD_SESSION=1`은 "Claude Code가 띄운 자식 프로세스"라는 표시로 보이며, 실행이 다른 세션 안에 중첩됐다는 증거는 아니다.
- **측정의 한계:** r1–r7은 TTY가 없는 프로세스(에이전트의 Bash 도구)에서 실행했다. 그래서 `ATTENDED=0`이 `-p` 때문인지 TTY가 없어서인지 이 측정만으로는 나눌 수 없다. 실제 사용자는 TTY가 있는 터미널에서 `claude -p`를 친다.
- r8에서 이 한계를 일부 확인했다. `script -q /dev/null`로 claude의 stdin/stdout에 의사 TTY를 주고(같은 방법으로 `test -t 0 && test -t 1` 통과 확인) `env -i`로 `claude -p`를 실행했다. 이때도 `ENTRYPOINT=sdk-cli`, `ATTENDED=0`이었다. TTY가 있어도 `-p`이면 두 값은 바뀌지 않았다. 다만 실행기가 여전히 에이전트의 프로세스 트리 안이었으므로, 사람이 쓰는 실제 터미널 값은 체크리스트 12번(`hooks-tty-p.jsonl`)으로 확인한다.
- 대화형 참고값은 이 실험을 돌린 대화형 Claude Code 세션 안에서 `hooklog`를 직접 실행했을 때의 환경이다. hook 경로가 아니므로 근거로는 약하다.

### 결정

- **잠정(대화형 비교가 들어올 때까지 확정하지 않음):** Claude Code 연결부는 `CLAUDE_CODE_ENTRYPOINT`를 주 신호로 쓴다. 값이 `sdk`로 시작하면(`sdk-cli` 등) 헤드리스로 보고 펫과 충돌 감지에서 뺀다. `CLAUDE_CODE_SESSION_ATTENDED == "0"`은 보조 신호로만 기록한다.
- ENTRYPOINT를 주 신호로 고른 이유:
  1. 값이 실행 방식 자체(`cli`와 `sdk-cli`)를 이름으로 나타낸다.
  2. TTY가 있든 없든(r1–r7, r8) 같았다.
  3. transcript에도 `entrypoint` 필드로 남는다. Claude Code가 세션 종류로 다루는 개념이다.

  `ATTENDED`는 뜻이 문서에 없고, 원격이나 백그라운드 세션처럼 사람이 보지 않는 대화형 세션에서도 `0`이 될 수 있어 판별 기준으로는 넓다.
- 대화형 hook에서 `ENTRYPOINT=cli`가 오는지(체크리스트 1–11번), 실제 터미널의 `claude -p`가 `sdk-cli`인지(12번) 확인한 뒤 확정한다.
- 두 값 모두 공개 문서에 없는 내부 환경 변수다. 버전이 바뀌면 사라질 수 있으므로 스펙 8-6의 대안(첫 이벤트 후 10초 안에 끝나는 세션은 펫을 띄우지 않음)을 함께 둔다.
- Agent SDK(`sdk-ts`, `sdk-py` 등)에서의 값은 확인하지 않았다.

## 질문 4

- 질문: hook 실행 파일의 전체 실행 시간은 어느 정도인가? (앱 없음, 정상, 응답 없음, 소켓 파일만 남음)
- 통과 기준: p95가 앱 없음·정상·소켓만 남음에서 30ms 이하, 응답 없음에서 120ms 이하. 모든 경우 종료 코드 0이고 출력이 없다
- 스펙: 3, 6.2절

### 결과

### 근거

### 결정

## 질문 5

- 질문: `winit`과 `objc2`로 만든 투명 창이 전체화면 앱 위, 모든 Space에 보이고, 포커스를 뺏지 않고, 펫 픽셀 밖의 클릭은 아래로 통과시키는가?
- 통과 기준: 6.6절 체크리스트를 모두 통과한다
- 스펙: 2, 6.6절

### 결과

### 근거

### 결정

## 질문 6

- 질문: 메뉴바 아이콘과 메뉴(체크 항목, 동적 행)가 `winit` 이벤트 루프와 함께 동작하는가?
- 통과 기준: 메뉴가 열리고, 체크가 토글되고, 행이 1초마다 갱신된다
- 스펙: 5.5절

### 결과

### 근거

### 결정

## 질문 7

- 질문: 펫 7마리를 그릴 때 CPU와 메모리가 예산 안에 드는가? glow가 구워진 시트에 런타임 팔레트 치환이 쓸 만한가?
- 통과 기준: 평균 CPU 1% 미만, RSS 50MB 미만(12fps 기준). 팔레트는 미리 구운 시트와 눈으로 구별되지 않거나, 대안이 정해진다
- 스펙: 8-3, 6.5절

### 결과

### 근거

### 결정

## 질문 8

- 질문: 서명하지 않은(ad-hoc) `.app`을 `.dmg`로 받았을 때 "그래도 열기" 뒤에 hook이 앱 안의 실행 파일을 문제없이 부르는가? App Translocation을 감지할 수 있는가? 로그인 항목은 `SMAppService`와 LaunchAgent 중 무엇으로 할 것인가?
- 통과 기준: 세 가지 모두 동작이 확인되고, 방식이 하나로 정해진다
- 스펙: 9.2절

### 결과

### 근거

### 결정

## 질문 9

- 질문: tree-sitter로 Rust, TS/JS, Python, Go의 "바뀐 줄을 감싸는 함수"를 찾을 수 있는가? `git merge-tree`에 커밋하지 않은 변경을 넣을 수 있는가? 실제 레포에서 시간은 얼마나 걸리는가?
- 통과 기준: 4개 언어 fixture에서 함수 이름이 맞고, 미커밋 충돌이 검출되며, 한 번 계산이 500ms 이하다
- 스펙: 6.4, 8-1절

### 결과

### 근거

### 결정

## 스펙 변경

| 절 | 전 | 후 | 근거 질문 번호 |
|---|---|---|---|
| | | | |
