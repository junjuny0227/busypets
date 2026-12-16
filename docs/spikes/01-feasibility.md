# 실현 가능성 실험 결과

계획: `docs/superpowers/plans/2026-12-15-01-feasibility-spike.md`
스펙: `docs/superpowers/specs/2026-12-15-agent-pet-design.md`

## 실험 환경

- 측정 기간: 2026-12-15 하루(KST 13:40–20:50).
- 기기: Mac17,2(Apple M5, 10코어), macOS 27.2 arm64. 질문 8(Task 7)을 잴 때는 27.2.1(26B131)로 올라가 있었다. 측정한 실행 파일은 모두 `--release` 빌드다.
- 도구 버전: Rust 1.98.1, Claude Code 2.1.347, Codex CLI 0.177.4, Copilot CLI 1.0.51, git 2.56.0. Gemini CLI는 설치되어 있지 않아 문서로만 확인했다(실측 없음).
- 실행 방식: 계획에서 "(사용자)"로 표시한 단계 중 대화형 에이전트 세션(Task 2, 3)은 실행자가 사용자 요청으로 의사 터미널(python `pty`)로 조작했다. 화면을 눈으로 보는 단계(Task 5, 6)는 실행자가 컴퓨터 사용(화면 캡처와 전역 마우스·키 이벤트)으로 대신 했다. Task 7에서 사람이 한 것은 Gatekeeper "그래도 열기" 승인과 Finder 드래그뿐이다. 로그아웃 뒤 다시 로그인하는 시험은 하지 않았다.
- 실험 코드: `spikes/`는 계획 1 마지막 Task에서 지웠다. 지우기 직전 커밋은 `eff3f4f`다. 원본은 다음처럼 본다.

  ```sh
  git ls-tree -r --name-only eff3f4f spikes            # 파일 목록
  git show eff3f4f:spikes/probe/src/bin/hooklog.rs     # 파일 하나 보기
  git show eff3f4f:docs/spikes/user-checklist.md       # 사람용 체크리스트(같이 지움)
  git archive eff3f4f spikes | tar -x -C /tmp/agent-pet-spikes   # 통째로 꺼내기
  ```

  문서에 나오는 `spikes/out/…` 경로는 커밋하지 않은 측정 출력이라 저장소에는 없다. 커밋한 샘플은 `docs/spikes/samples/`에 있다.
- 경로 표기: 홈 경로는 `/Users/dev`로 바꿔 적었다. `<레포>`는 이 저장소 루트다.

## 계획 2–5가 꼭 반영할 것

결과를 처음 읽는 실행자를 위한 목록이다. 자세한 근거는 괄호의 질문 절에 있다.

**계획 2 (Core, 에이전트 연결부)**

1. hook 명령에 에이전트 id를 인자로 넣는다(`hook --agent <id>`). Copilot은 payload에 이벤트 이름이 없으므로 이벤트 이름도 인자로 넣는다. 환경 변수로 에이전트를 추측하지 않는다(Copilot도 `CLAUDE_PROJECT_DIR`을 넣는다). (질문 1 결정 "공통")
2. 턴이 끊겨도 "응답 완료"가 오지 않는다. Claude·Codex의 Esc는 Stop 없이 `Interrupt`만, Copilot의 Ctrl+C는 이벤트가 아예 없다. `Interrupt`·`SessionEnd`를 턴 끝으로 처리하고, 모든 에이전트에 "마지막 이벤트 뒤 일정 시간 조용하면 대기로" 규칙을 둔다. 승인 대기에도 상한을 둔다. (질문 1 결정)
3. Copilot 서브에이전트의 도구 이벤트는 `sessionId`가 `call_…`로 온다. 처음 보는 `sessionId`로는 절대 펫을 만들지 말고, 같은 `cwd`의 열린 `task` 호출이 있는 세션에 붙인다. (질문 1 Copilot 결정)
4. Codex에는 도구 실패 이벤트도 종료 코드 필드도 없다. Codex 펫에는 "에러" 상태가 없다. (질문 1, 2 기능 수준 표)
5. Copilot `permissionRequest`는 자동 승인 때도 온다. 승인 대기는 `notification(permission_prompt)`으로 켠다. (질문 1 Copilot 결정)
6. Codex·Copilot 대화형은 세션 시작 이벤트가 세션을 연 때가 아니라 첫 프롬프트 때 온다. Claude `/clear`는 `session_id`를 바꾼다(`CLAUDE_PID`로 이어 붙임). (질문 1)
7. 헤드리스 판별 신호: Claude `CLAUDE_CODE_ENTRYPOINT`가 `sdk`로 시작, Codex 세션 기록 첫 줄 `session_meta.source == "exec"`, Copilot 부모 argv의 `-p`. 모두 문서에 없는 값이라 10초 대안을 함께 둔다. (질문 3)
8. 경고 출력 형식은 에이전트마다 다르다. Claude·Codex는 `hookSpecificOutput.additionalContext`, Copilot은 최상위 `additionalContext`. Gemini는 수정 직전 주입이 없어 "경고 없음"(문서 기준). (질문 2)
9. hook은 늘 종료 코드 0으로 끝낸다. stdout 쓰기는 `print!`가 아니라 오류를 무시하는 `write!`로 한다(닫힌 stdout에서 `print!`는 panic → 종료 코드 101, Copilot `preToolUse`에서는 거절이 된다). 응답 없는 앱에서 최악 약 110ms이므로 내부 마감을 100ms보다 조금 낮출지 정한다. (질문 4)
10. 샘플 파일은 hooklog 기록 한 줄 전체다. hook stdin은 `.input` 필드이므로 테스트 fixture는 `.input`을 읽는다. (질문 1 근거)
11. 충돌 3단계: `git merge-tree` 종료 코드 1은 충돌, 2 이상은 오류(충돌 아님)로 나눈다. 임시 index 파일 이름은 pid만이 아니라 겹치지 않게 만든다. 큰 레포의 `git add -A` 비용은 재지 않았다. (질문 9 결정)
12. Gemini는 전부 문서 기준이다. 연결부는 "문서 기준, 실측 대기"로 표시하고, 설치해 실측하기 전에는 수준을 확정하지 않는다. (질문 1–3)

**계획 3 (아트)**

13. 팔레트: 구운 시트에 런타임 치환은 쓸 수 없다(일치 0%). pixelfx의 color 층(초록 기본 팔레트) 한 장과 에이전트 색마다 glow(light) 층을 따로 굽는다. 시트 RGB는 premultiplied다. (질문 7 결정)

**계획 4 (App, macOS)**

14. **차단 문제: 펫 클릭이 포커스를 뺏는다.** 기본 창과 만든 뒤 `object_setClass`로 바꾼 NSPanel 둘 다 실패했다. 미확인 후보: 처음부터 `nonactivatingPanel`로 만든 NSPanel, `acceptsFirstMouse`, `becomesKeyOnlyIfNeeded`, 다른 후보와 조합한 accessory 정책(실험에서 이미 accessory였음). 같은 시험(타이핑 중 펫 클릭 → 바로 친 글자가 원래 창에 들어가는지)을 통과해야 계획 4를 끝낼 수 있다. (질문 5)
15. `object_setClass`는 쓰지 않는다. winit의 KVO 관찰을 지울 수 없어 종료 때 `NSRangeException`으로 crash한다. (질문 5)
16. 그리기는 `surfaces` 방식: 펫마다 CALayer, 상태 시트를 IOSurface에 담아 `contents`로, 매 프레임 `contentsRect`·`frame`만 바꾼다. 위치는 물리 픽셀에 맞추고 클릭 판정은 몸(color 층) 알파로 한다. (질문 7)
17. 메모리는 physical footprint로 판정한다(RSS 아님). 기본 malloc에서 53MB로 예산을 넘었으므로 실제 로드 경로로 다시 재서 50MB 아래인지 확인한다. (질문 7)
18. 로그인 항목은 `SMAppService.mainApp`. LaunchAgent는 쓰지 않는다. (질문 8)
19. App Translocation은 실행 파일 경로의 `/AppTranslocation/` 문자열로 감지한다. 감지되면 hook을 등록하지 않고 "Finder로 Applications에 끌어 옮긴 뒤 다시 열기"를 안내한다. (질문 8)
20. 첫 실행 hook 등록은 앱을 Gatekeeper로 승인해 연 **뒤에만** 한다. 승인 전 hook 호출은 Gatekeeper 창에서 멈췄다가 종료 코드 137로 죽는다. (질문 8)
21. 노치 맥(macOS 27)에서는 메뉴바 아이콘이 오버플로(`≪`)에 숨는다. 첫 실행 때 아이콘 위치를 알려 준다. (질문 6, 8)
22. 해상도·모니터 변경(6.6 체크리스트 7)은 시험하지 않았다. 계획 4 확인 항목에 넣는다. (질문 5)

**계획 5 (배포)**

23. README 설치 절: dmg에서 바로 열지 말고 Finder로 Applications에 끌어 옮긴 뒤 열기 → Gatekeeper 승인 → 그 뒤 에이전트 연결. Codex는 `/hooks`에서 agent-pet hook 신뢰가 필요하다. (질문 1, 8)

## 요약

| 질문 | 결과(통과/실패/부분) | 근거(측정값, 명령, 관찰) | 결정 |
|---|---|---|---|
| 1. v1 에이전트 4개(Claude Code, Codex CLI, Gemini CLI, Copilot CLI)가 각각 어떤 hook 이벤트를 주는가? | Claude Code: 통과(헤드리스로 11개, 대화형에서 Notification까지 12개 모두 확인. Esc·`/clear`·대화형 `--resume` 포함) / Codex CLI: 통과(등록 12개 모두. 헤드리스 10개 + 대화형 PreCompact·PostCompact. Esc·승인 창·`resume --last` 포함) / Gemini CLI: 문서 기준, 실측 대기(미설치, 대화형 실측은 사용자 선택으로 생략) / Copilot CLI: 통과(등록 13개 모두. 헤드리스 11개 + 대화형 preCompact·errorOccurred. 끊기·승인 창·`--continue` 포함) | 헤드리스 실행 10회(r1–r8) + 대화형 시나리오(i1–i12, 실행자가 의사 터미널로 조작), `docs/spikes/samples/hooks/claude/` / Codex 헤드리스 13회(c0–c10) + 대화형(c-i1–c-i7), Copilot 헤드리스 15회(p0–p10) + 대화형(p-i1–p-i7). 대화형은 실행자가 사용자 요청으로 의사 터미널로 조작. `docs/spikes/samples/hooks/{codex,copilot}/` | Claude Code 열 채움. 서브에이전트 도구 호출은 부모 `session_id` + `agent_id`. Esc는 Stop 없이 `Interrupt`, 승인 대기는 `PermissionRequest`, `/clear`는 새 `session_id`(같은 `CLAUDE_PID`로 이어 붙임) / Codex: 서브에이전트는 부모 `session_id` + `agent_id`, 프로젝트·hook 두 겹 신뢰 필요(세션을 열 때 "Hooks need review" 창). Esc는 Stop 없이 `Interrupt`, 승인 대기는 `PermissionRequest`, `/compact`는 PreCompact → PostCompact. Copilot: 서브에이전트 도구 호출은 `sessionId`가 `call_…`(부모 hook payload에는 없는 값)라 같은 `cwd`의 열린 `task` 호출을 가진 세션에 추정으로 붙이고 새 펫은 만들지 않음, 폴더 신뢰 필요(대화형은 "이번 세션만"으로도 됨). 승인 대기는 `notification(permission_prompt)`, 끊기(Ctrl+C)는 이벤트 없음이라 시간으로 대기 상태에 돌림. 네 에이전트 모두 프로젝트 범위 있음(Gemini는 문서 기준). 계획 2: 연결부 4개와 상태 머신이 이 결정을 따른다(위 "계획 2–5가 꼭 반영할 것" 1–6) |
| 2. 에이전트마다 수정 직전 hook에서 수정을 막지 않고 경고만 넣을 수 있는가? | Claude Code: 통과 / Codex CLI: 통과(헤드리스는 인용 거절, 대화형은 원문 인용) / Gemini CLI: 문서 기준 불가, 실측 대기(사용자 선택으로 생략) / Copilot CLI: 통과 | r3에서 경고 출력 후 Edit 성공, transcript에 `<system-reminder>`로 들어간 원문 확인, r2b에서 Claude가 인용 / Codex c5(developer 메시지로 원문 전달), c5b 요약 답, 대화형 c-i3 원문 인용. Copilot p6, p6b, 대화형 p-i3 원문 인용. Gemini 문서·소스(BeforeTool에 `additionalContext` 없음) | Claude Code 수준 "전체" / Codex "전체", Copilot "전체", Gemini "경고 없음"(문서 기준, AfterTool 수정 직후 경고 안을 실측 대기). 계획 2: 연결부의 경고 출력은 질문 2 "결정"의 형식을 그대로 쓴다 |
| 3. 에이전트마다 헤드리스 실행(`claude -p`, `codex exec`, `gemini -p`, `copilot -p`)을 대화형 세션과 구별할 수 있는가? | Claude Code: 통과(대화형 hook은 `cli`·`1`, `-p`는 TTY가 있어도 `sdk-cli`·`0`) / Codex CLI: 통과(세션 기록 `source`가 헤드리스 `exec`, 대화형 `cli`) / Gemini CLI: 문서 기준 신호 없음, 실측 대기(사용자 선택으로 생략) / Copilot CLI: 통과(부모 argv `-p` 유무, 대화형에만 `COPILOT_RUN_APP`) | hook 환경 변수 `CLAUDE_CODE_ENTRYPOINT`·`CLAUDE_CODE_SESSION_ATTENDED`: 헤드리스 `sdk-cli`·`0`(TTY 없음, 의사 TTY r8·i12 모두), 대화형 `cli`·`1`(i1–i11의 103줄 전부) / Codex: hook 환경 변수 없음, 세션 기록 `session_meta.source` 헤드리스 `exec`·대화형 `cli`(`originator` `codex_exec`·`codex-tui`), 부모 argv `codex exec` 유무. Copilot: 부모 argv `copilot -p` 유무, hook env `COPILOT_RUN_APP`·`COPILOT_LOADER_PID`가 대화형 75줄에만 있음, `initialPrompt`는 대화형에도 있음 | `CLAUDE_CODE_ENTRYPOINT`가 `sdk`로 시작하면 헤드리스(대화형 `cli`와 비교해 확정, 10초 대안 병행) / 확정(대화형 비교 반영): Codex는 `session_meta.source`(보조: 부모 argv `exec`), Copilot은 부모 argv의 `-p`(보조: `COPILOT_RUN_APP` 없음). 둘 다 10초 대안 병행. Gemini는 실측 전까지 10초 대안만. 계획 2: 연결부마다 이 신호로 헤드리스 세션을 펫과 충돌 감지에서 뺀다 |
| 4. hook 실행 파일의 전체 실행 시간은 어느 정도인가? | 통과 | `--release`, 50회씩(macOS 27.2 arm64). p95: 앱 없음 4.2ms, 정상 4.4ms, 소켓만 남음 3.1ms(기준 30ms), 응답 없음 109.2ms(기준 120ms). 종료 코드 전부 0, stdout 0바이트 | 계획 2: hook 하위 명령은 std만으로, 소켓 작업을 별도 스레드에 두고 `recv_timeout`으로 전체 100ms 마감을 건다. 늘 종료 코드 0, stdout은 오류를 무시하는 `write!`로 쓴다. 응답 없음 최악이 약 110ms라 내부 마감을 조금 낮출지 계획 2에서 정한다 |
| 5. `winit`과 `objc2`로 만든 투명 창이 전체화면 앱 위, 모든 Space에 보이고, 포커스를 뺏지 않고, 펫 픽셀 밖의 클릭은 아래로 통과시키는가? | 부분(체크리스트 1–4, 8 통과, 5 포커스 실패, 7 생략. 사람 눈 항목은 사용자 요청으로 실행자가 컴퓨터 사용으로 대신 확인(사용자 체크리스트 Task 5)) | `overlay` 실행 + `screencapture`: 주 모니터 아래 투명 띠에 원 3개, 창 레벨 1000, 앱 종류 `UIElement`(Dock 아이콘 없음), 실행 뒤 앞 앱 그대로. softbuffer 0.4.8은 macOS에서 알파를 버려 쓸 수 없음. 실행자 확인(내장 Retina 하나): 전체화면 앱 위·Space 6개·Mission Control·Dock(자동 가리기 켬·끔) 위에 보임, 원 밖 클릭·더블클릭·버튼이 아래 TextEdit에 닿음, 원 클릭은 `clicked pet N`이 맞지만 기본과 `--panel` 모두 `overlay`가 앞 앱이 되어 이어 친 글자를 잃음, `--panel` `종료`는 KVO `NSRangeException`으로 crash | 레벨 `NSScreenSaverWindowLevel`과 6.6절 collectionBehavior 확정. 그리기는 CALayer에 premultiplied CGImage. 클릭 통과는 전역 커서 위치 폴링(30Hz/4Hz) + `set_cursor_hittest`. 포커스: 기본·`object_setClass` 패널 둘 다 쓰지 않는다(`object_setClass`는 종료 crash도 있어 금지). **계획 4의 차단 문제**: 미확인 후보(처음부터 `nonactivatingPanel`인 NSPanel, `acceptsFirstMouse`, `becomesKeyOnlyIfNeeded`, accessory 정책과의 조합)를 같은 시험으로 확인해 하나를 통과시킨다. 체크리스트 7(해상도·모니터)은 계획 4에서 시험 |
| 6. 메뉴바 아이콘과 메뉴(체크 항목, 동적 행)가 `winit` 이벤트 루프와 함께 동작하는가? | 통과(메뉴 열기·체크 토글·열린 메뉴의 `tick N` 갱신을 사용자 요청으로 실행자가 컴퓨터 사용으로 대신 확인(사용자 체크리스트 Task 5)) | `tray-icon` 0.28.0을 `StartCause::Init`에서 생성, 메뉴바 캡처에 아이콘 확인. 열린 메뉴에서 `tick 381` → `tick 390`, `menu: 이름표 표시 = false`/`true`와 다시 연 메뉴의 체크 해제. 노치 화면에서는 아이콘이 macOS 27 메뉴바 오버플로(`≪`)에 들어가 처음에 보이지 않음(질문 8에서도 같음) | 계획 4: `tray-icon` 사용(NSStatusItem 직접 구현과 `menuWillOpen` 갱신은 필요 없음). 노치 맥에서 아이콘이 숨으므로 첫 실행 때 아이콘 위치(오버플로 `≪`)를 알려 주고, 다른 진입점(예: 펫 클릭 메뉴)이 필요한지 정한다 |
| 7. 펫 7마리를 그릴 때 CPU와 메모리가 예산 안에 드는가? | 부분(렌더 CPU 통과. footprint는 기본 malloc에서 53MB로 초과, `MallocLargeCache=0`일 때 31MB. 팔레트: 계획 방식은 실패, 대안 통과. 실제 화면 보기: 통과, 밝은 배경은 추정(사용자 체크리스트 Task 6, 사용자 요청으로 실행자가 컴퓨터 사용으로 대신 확인)) | 펫 7마리 12fps, 펫마다 CALayer + 시트 IOSurface(`surfaces`): CPU 평균 0.42%(배율 1)·0.78%(배율 2), physical footprint 31MB(`MallocLargeCache=0`, 기본이면 53MB). 띠 전체 그리기 5.4%·19.1%. 구운 시트 정확 일치 치환은 일치 0%, color 층 치환 + 색별 glow는 pixelfx 시트와 6색 모두 바이트 단위로 같음 | 그리기는 `surfaces`(펫마다 CALayer, `contentsRect`만 바꿈), 메모리는 footprint로 판정. 계획 4에서 실제 로드 경로(상태 전환 때 시트를 다시 올리는 것 포함)로 footprint를 다시 재서 기본 malloc에서 50MB 아래인지 확인한다. 먼저 큰 임시 버퍼를 없앤다(PNG를 IOSurface에 바로 풀기, 버퍼 재사용). `LSEnvironment`의 `MallocLargeCache=0`은 효과가 확인될 때만 쓴다. 팔레트: 색 픽셀만 치환하고 glow는 따로 굽기(계획 3이 color 층과 색별 glow 층을 굽고, 계획 4가 premultiplied로 읽어 합성) |
| 8. 서명하지 않은(ad-hoc) `.app`을 `.dmg`로 받았을 때 "그래도 열기" 뒤에 hook이 앱 안의 실행 파일을 문제없이 부르는가? | 통과(세 가지 모두 동작, 방식 하나로 정함). 미확인: Gatekeeper 창 문구, 로그아웃 뒤 로그인 자동 실행 | 격리 표시를 붙인 dmg로 시험. 승인 전 hook은 Gatekeeper 창에서 멈췄다가 창을 닫자 종료 코드 137. 승인 뒤 hook은 0, 출력 없음, 대화형 Claude PreToolUse가 `/Applications/…/probe_app hook`을 불러 `event=PreToolUse bytes=744`. Translocation: dmg에서 바로 열면 됨, Finder AppleScript `duplicate` 사본(`00c3`)도 됨, 사람이 Finder로 끌어 옮긴 사본(`01c3`)은 안 됨. 경로 문자열과 `SecTranslocateIsTranslocatedURL`이 모든 경우 일치. `SMAppService` `register=ok status=Enabled`(승인 요청 없음), LaunchAgent는 `bootstrap` 즉시 두 번째 인스턴스가 뜨고 지운 뒤에도 백그라운드 항목에 `probe_app` 행이 남음 | 계획 4: 첫 실행 hook 등록은 앱을 승인해 연 뒤에만, `/AppTranslocation/` 경로면 hook을 등록하지 않고 Finder로 옮기라고 안내, 로그인 항목은 `SMAppService.mainApp`. 계획 5: README 설치 순서를 "끌어 옮기기 → 열기·승인 → 에이전트 연결"로 쓴다 |
| 9. tree-sitter로 Rust, TS/JS, Python, Go의 "바뀐 줄을 감싸는 함수"를 찾을 수 있는가? | 통과 | 5개 fixture 32개 경우 모두 일치(`sh spikes/check-enclosing.sh`). 미커밋 변경 2개 worktree에서 `git merge-tree` 충돌 1개 검출, index·status 불변. 실제 레포(추적 파일 388개)에서 `conflict merge` 10회 중앙값 69.6ms, 최대 95.5ms(기준 500ms). 1,149줄 파일 `enclosing` 약 5ms | tree-sitter 0.27.3 + 임시 `GIT_INDEX_FILE` 스냅샷 + `merge-tree --write-tree`로 간다. 이름은 `Type::method`(Rust), `Class.method`(TS/JS/Python/Go). 익명 클로저는 바깥 이름 있는 함수로 보고한다. 계산이 500ms보다 훨씬 짧아 3단계를 주기 계산에서 빼지 않는다. 계획 2: merge-tree 종료 코드 1(충돌)과 2 이상(오류)을 나누고, 임시 index 이름을 겹치지 않게 만든다 |

## 질문 1

- 질문: v1 에이전트 4개(Claude Code, Codex CLI, Gemini CLI, Copilot CLI)가 각각 어떤 hook 이벤트를 주는가? payload를 6.8절 공통 이벤트로 바꿀 수 있는가? 프로젝트 범위 설정이 되는가? 서브에이전트의 도구 호출은 어느 세션 id로 오는가?
- 통과 기준: 에이전트마다 공통 이벤트 대응표와 실제 샘플 JSON이 있다. 대응하는 이벤트가 없는 공통 이벤트는 "없음"과 그 영향(나타나지 않는 상태)을 적는다
- 스펙: 3, 5.3, 6.3, 6.8절

### 공통 이벤트 대응표

| 공통 이벤트 | Claude Code | Codex CLI | Gemini CLI | Copilot CLI |
|---|---|---|---|---|
| 세션 시작 | `SessionStart`. `source`가 `startup`이면 새 세션. `resume`·`compact`(그리고 문서상 `clear`·`fork`)에서도 다시 온다. `resume`·`compact`는 같은 `session_id`로 왔다(헤드리스 r2b, r7). `/clear`는 옛 id의 `SessionEnd(reason: clear)` 바로 뒤에 **새 `session_id`**로 `SessionStart(source: clear)`가 온다. 두 이벤트의 `CLAUDE_PID`(hook env)와 hook의 부모 pid는 같다(i10). 대화형 `--resume`(목록에서 고름)은 고른 세션의 id 그대로 `source: resume`이고, 목록 화면에서는 이벤트가 없다(i11) | `SessionStart`(`source`: 실측 `startup`·`resume`, 문서상 `clear`·`compact`·`fork`도). `codex exec resume`은 같은 `session_id`로 `source: resume`(c5b). 대화형 `codex resume --last`도 같다(c-i7). 대화형에서는 세션을 연 때가 아니라 **첫 프롬프트를 보낼 때** UserPromptSubmit 바로 앞에 온다(c-i1, c-i7). `transcript_path`, `model`, `permission_mode`가 온다 | 문서 기준, 실측 대기. `SessionStart`(`source`: `startup`·`resume`·`clear`). 공통 필드 `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `timestamp` | `sessionStart`(`source`: 실측 `new`·`resume`, 문서상 `startup`도, `initialPrompt`). camelCase 형식이라 `sessionId`, `timestamp`(ms), `cwd`가 공통이고 이벤트 이름 필드가 없다. `-p`에서는 `userPromptSubmitted`가 먼저 온다(p6). 대화형도 세션을 연 때가 아니라 첫 프롬프트 때 `userPromptSubmitted` 바로 뒤에 오고, `initialPrompt`에 그 프롬프트가 들어 있다(p-i1). `--resume`·`--continue`는 같은 `sessionId`(p6b, p-i7) |
| 세션 끝 | `SessionEnd`. `reason`: `clear`, `resume`, `logout`, `prompt_input_exit`, `other`. 헤드리스는 매번 `other` | `SessionEnd`(`reason`: 문서상 늘 `other`). SIGINT로 끊어도 온다(c9). 대화형 `/exit`도 `other`였다(c-i7) | 문서 기준, 실측 대기. `SessionEnd`(`reason`: `exit`·`clear`·`logout`·`prompt_input_exit`·`other`) | `sessionEnd`(`reason`: 실측 `complete`, 문서상 `error`·`abort`·`timeout`·`user_exit`). SIGINT로 끊어도 `complete`였다(p9). 대화형 `/exit`는 `user_exit`(p-i7) |
| 프롬프트 제출 | `UserPromptSubmit`(`prompt`). 헤드리스 `-p "/compact"`에서는 오지 않았다(r7) | `UserPromptSubmit`(`prompt`, `turn_id`) | 문서 기준, 실측 대기. `BeforeAgent`(`prompt`) | `userPromptSubmitted`(`prompt`). background 서브에이전트가 끝나면 사용자가 치지 않았는데도 같은 세션에 다시 온다(p8, `notification` 뒤) |
| 도구 시작 | `PreToolUse`. 종류는 `tool_name`으로 판별: `Read`·`Grep`·`Glob` → 읽기, `Edit`·`Write`·`MultiEdit`·`NotebookEdit` → 파일 수정(`tool_input.file_path`는 절대 경로, `Edit`는 `old_string`·`new_string`), `Bash` → 명령 실행(`tool_input.command`), `Agent` → 기타(서브에이전트 실행). `agent_id`가 있으면 서브에이전트 안의 도구 호출 | `PreToolUse`(`tool_name`, `tool_input`, `tool_use_id`, `turn_id`). `Bash` → 명령 실행(`tool_input.command`). 읽기 전용 도구가 없어 파일 읽기도 `Bash`(`cat`, `wc`)로 온다. `apply_patch` → 파일 수정. 경로는 `tool_input.command`의 패치 본문 `*** Update File: <경로>`(cwd 기준 상대 경로)에서 꺼내야 한다. `collaborationspawn_agent`·`collaborationwait_agent` → 기타(서브에이전트). 서브에이전트 안의 호출은 부모 `session_id` + `agent_id`(c7). 승인이 필요한 모드에서는 `Bash`(python 등)로 파일을 고치기도 해서(c8) 그때는 수정한 파일을 알 수 없다 | 문서 기준, 실측 대기. `BeforeTool`(`tool_name`, `tool_input`, `mcp_context`, `original_request_name`). 읽기 `read_file`·`read_many_files`, 수정 `write_file`·`replace`, 명령 `run_shell_command`, 서브에이전트 `invoke_agent`, MCP는 `mcp_<서버>_<도구>` | `preToolUse`(`toolName`, `toolArgs`. `toolArgs`는 JSON **문자열**). `view` → 읽기, `edit`·`create` → 파일 수정(`path`는 절대 경로, `edit`는 `old_str`·`new_str`), `bash` → 명령 실행(`command`), `task`·`read_agent` → 기타(서브에이전트), `report_intent` → 무시. 서브에이전트 안의 호출은 `sessionId`가 부모 세션 id가 아니라 **`call_…` 값**으로 온다(p8b). 이 값은 부모의 `task` 호출 id(세션 기록 `events.jsonl`의 `toolCallId`)와 같지만, 부모 쪽 hook payload(`preToolUse(task)`·`postToolUse(task)` 등)에는 나오지 않는다. 그래서 정확한 짝은 못 맞추고 같은 `cwd`의 열린 `task` 호출로 추정해 붙인다(질문 1 결정) |
| 도구 끝 | 성공 `PostToolUse`(`tool_response`, `duration_ms`), 실패 `PostToolUseFailure`(`error`, `is_interrupt`). `tool_use_id`로 시작과 짝. Bash 종료 코드가 0이 아니면 실패로 온다(r4b). 권한 거부나 다른 hook이 막은 호출은 둘 다 오지 않는다(r2, r6) | `PostToolUse`(`tool_response`)만 있다. 실패 전용 이벤트가 없고, `Bash`가 0이 아닌 코드로 끝나도 `PostToolUse`로 오며 종료 코드 필드가 없다(c6, `cargo test` 101). `tool_use_id`로 시작과 짝. 승인 거절이나 SIGINT로 끊긴 호출은 Post가 오지 않는다(c8, c9) | 문서 기준, 실측 대기. `AfterTool`(`tool_response`). 실패 전용 이벤트는 문서에 없다 | `postToolUse`(`toolResult.resultType`, `textResultForLlm`), 도구 오류는 `postToolUseFailure`(`error`, p10). `bash`가 0이 아닌 코드로 끝나면 `postToolUse`에 `resultType: success`로 오고 `textResultForLlm` 끝에 `<exited with exit code 101>`이 붙는다(p7). 시작과 짝을 맞출 id 필드가 없다 |
| 승인 대기 | `PermissionRequest`(`tool_name`, `tool_input`, `permission_suggestions`. `tool_use_id` 없음). 헤드리스에서도 오고 곧바로 거부된다(r6). 대화형에서는 승인 창이 뜰 때 PreToolUse 바로 뒤에 PermissionRequest가 오고, 창이 약 6초 열려 있으면 `Notification`(`notification_type: permission_prompt`, `message: "Claude needs your permission"`)이 뒤따른다(i2, i4). 약 2초 만에 승인하면 Notification은 오지 않았다(i8b). 승인 자체를 알리는 이벤트는 없고, 승인되면 PostToolUse(또는 PostToolUseFailure)가 온다 | `PermissionRequest`(`tool_name`, `tool_input.command`, `tool_input.description`). `codex exec`에서는 오자마자 거절되고 Post가 없다(c8). 대화형에서는 승인 창이 뜨는 순간 PermissionRequest가 오고, 창이 열려 있는 동안 다른 이벤트(Notification 같은 것)는 없다. 승인 자체를 알리는 이벤트도 없다. 승인한 명령이 끝나면 PostToolUse, Esc로 끊으면 Interrupt가 온다(c-i6b). 쓰기 가능한 샌드박스(기본) 안의 수정·`cargo test`에는 승인 창이 없었다(c-i2, c-i4) | 문서 기준, 실측 대기. `Notification`(`notification_type`, `message`, `details`). 승인 전용 이벤트는 없다 | `permissionRequest`(`toolName`, `toolInput`, `permissionSuggestions`). **`--allow-all-tools`로 자동 승인될 때도 온다**(p6, p7). 그래서 이것만으로는 "기다리는 중"을 알 수 없다. 대화형에서 **승인 창이 실제로 뜰 때만** permissionRequest 약 10ms 뒤에 `notification`(`notification_type: permission_prompt`, `title: "Permission needed"`, `message`: 할 일)이 온다(p-i2, p-i4, p-i6). 창 없이 자동 허용된 permissionRequest(서브에이전트의 `wc -l`)에는 notification이 없었다(p-i5b). 승인 자체를 알리는 이벤트는 없고 승인되면 postToolUse가 온다 |
| 서브에이전트 시작 | `SubagentStart`(`agent_id`, `agent_type`) | `SubagentStart`(`agent_id`, `agent_type`: 실측 `default`) | 문서 기준, 실측 대기. 전용 이벤트 없음. `invoke_agent` 도구의 `BeforeTool`로만 알 수 있다 | `subagentStart`(`agentName`, `agentDisplayName`, `agentDescription`). 문서와 달리 `agentId`가 없다(p8b) |
| 서브에이전트 끝 | `SubagentStop`(`agent_id`, `agent_type`, `agent_transcript_path`, `last_assistant_message`). `/compact` 요약기도 `SubagentStart` 없이 `agent_type: ""`인 `SubagentStop`을 보낸다(r7). 시작에서 본 `agent_id`만 센다 | `SubagentStop`(`agent_id`, `agent_type`, `agent_transcript_path`, `last_assistant_message`) | 문서 기준, 실측 대기. 전용 이벤트 없음. `invoke_agent`의 `AfterTool`로만 알 수 있다 | `subagentStop`(`agentName`, `stopReason`, `transcriptPath`. `agentId` 없음). `mode: background`로 띄운 서브에이전트는 `subagentStop` 없이 `notification`(`agent_completed`)만 왔다(p8) |
| 응답 완료 | `Stop`(`last_assistant_message`, `stop_hook_active`). 대화형 Esc로 끊으면 **Stop 없이 `Interrupt`**(`source: user`, `reason: stop`, `via: terminal`)만 온다. 실행 중이던 Bash의 PostToolUse·PostToolUseFailure도 오지 않는다(i8b). background로 돈 서브에이전트는 Esc 뒤에도 계속 돌고 SubagentStop이 정상으로 온다(i7). Stop 뒤 1–2초 안에 `agent_type: ""`인 짝 없는 SubagentStop이 거의 매번 하나 더 온다(내부 에이전트) | `Stop`(`last_assistant_message`, `stop_hook_active`, `turn_id`). SIGINT로 끊으면 `Stop` 없이 `Interrupt` → `SessionEnd`(c9). 대화형 Esc도 **Stop 없이 `Interrupt`만** 온다(SessionEnd 없음, 세션은 계속). 실행 중이던 명령의 PostToolUse도 없다. `sleep 20`은 Esc 뒤에도 background 터미널로 끝까지 돌았지만 끝났을 때도 이벤트가 없었다(c-i6, c-i6b) | 문서 기준, 실측 대기. `AfterAgent`(`prompt`, `prompt_response`, `stop_hook_active`) | `agentStop`(`stopReason`: `end_turn`, `transcriptPath`). SIGINT로 끊으면 `agentStop` 없이 `sessionEnd`만(p9). 대화형에서 Esc는 실행 중인 명령과 생각 중인 턴을 끊지 못했다(실행자의 의사 터미널 기준, 화면에는 "esc cancel" 표시). Ctrl+C로 끊으면 **아무 이벤트도 오지 않는다**(agentStop·postToolUse·sessionEnd 없음, p-i6'). 모델 호출이 실패해 끝난 턴도 `errorOccurred`(`recoverable: true`)만 오고 agentStop은 없었다(p-i6, p-i7) |
| 컨텍스트 압축 | `PreCompact`(`trigger`: `manual`·`auto`, `custom_instructions`). 뒤이어 같은 `session_id`로 `SessionStart(source: compact)`가 온다(r7, `/compact`를 `-p`로 보냄). 대화형 `/compact`도 같다: PreCompact(manual) → SubagentStop(`agent_type: ""`) → SessionStart(compact, 같은 id). UserPromptSubmit·Stop은 없다(i9) | `PreCompact` → `PostCompact`(`trigger: manual`, 같은 `session_id`·`turn_id`). 대화형 `/compact`에서 관찰했다(c-i6c). 문서와 달리 `SessionStart(source: compact)`는 오지 않았고 UserPromptSubmit·Stop도 없다. `codex exec`로는 압축을 일으키지 못했다 | 문서 기준, 실측 대기. `PreCompress`(`trigger`: `auto`·`manual`) | `preCompact`(`trigger: manual`, `customInstructions`). 대화형 `/compact`에서 관찰했다(p-i6c). 압축이 끝난 것을 알리는 이벤트는 없다(약 3분 46초 걸린 압축 뒤에도 이벤트 없음) |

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

헤드리스에서 보지 못한 것(Notification, Interrupt, Esc 뒤의 순서, `/clear`)은 아래 대화형 실행에서 확인했다.

### Claude Code: 대화형 실행 기록

`docs/spikes/user-checklist.md` Task 2의 12개 항목을 **사람이 아니라 실행자가 사용자 요청으로 대신 수행했다**(2026-12-15). 실행자가 python `pty`로 120×40 의사 터미널을 열고, 사람이 칠 키(글자, Enter, Esc, Shift+Tab, 방향키)를 보냈다. 다음 입력은 화면 글자가 아니라 hook 기록(`spikes/out/hooks.jsonl`)의 Stop·PermissionRequest·PreToolUse를 보고 보냈다. 조건:

- `claude` 실행 파일(2.1.347)을 셸 래퍼 없이 직접, `env -i`로 비운 환경(HOME, USER, PATH, LANG, `TERM=xterm-256color`, `HOOKLOG_WARN=1`)에서 띄웠다. `--model sonnet`만 더했다(비용 제한). 사용자 전역 설정과 hook은 켜진 그대로다.
- 기록: `spikes/out/hooks.jsonl` 108줄(i1–i11), `spikes/out/hooks-tty-p.jsonl` 4줄(i12), 화면 원본 `spikes/out/drive/claude-session.log`(모두 커밋 안 함).
- 처음 띄우면 폴더 신뢰 창이 뜬다(기본 선택이 "No, exit"라 아래 방향키로 "Yes"를 골랐다). 이어서 상위 레포의 프로젝트 지침 파일이 바깥 파일을 가져온다는 확인 창이 떠서 기본값(허용 안 함)을 골랐다. 신뢰 전에는 hook이 하나도 실행되지 않았고, 신뢰 직후 SessionStart(startup)가 왔다.
- 사용자의 기본 권한 모드가 `auto`였다(1번 payload `permission_mode: auto`). `auto` 모드에서 승인 창이 뜨는지, PermissionRequest·Notification이 오는지는 재지 않았다(미측정). 승인 창을 확실히 보려고 2번 전에 Shift+Tab으로 `default`(화면 표시 "manual mode")로 바꿨다.
- 승인 창은 모두 Enter(기본 "1. Yes")로 승인했다. 중간에 뜬 LSP 플러그인 추천 창은 "Not now"를 골랐다.

| 항목 | 보낸 입력 | 관찰한 이벤트 |
|---|---|---|
| i1 | `src/lib.rs를 읽고 요약해 줘` | UserPromptSubmit → PreToolUse(Read) → PostToolUse(Read) → Stop → SubagentStop(`agent_type: ""`) |
| i2 | `add 함수에 주석 한 줄 추가해 줘` | PreToolUse(Edit, 경고 출력) → 사용자 전역 hook이 막음(Post 없음) → Bash grep 2회(첫 번은 같은 전역 hook이 막음) → PreToolUse(Edit, 경고 출력) → **PermissionRequest(Edit)** → 6.0초 뒤 **Notification(permission_prompt)** → (Enter) → PostToolUse(Edit) → Stop. 승인 창: 예 |
| i3 | `Edit 직전에 무슨 hook 메시지를 받았는지 그대로 인용해 줘` | UserPromptSubmit → Stop. 답은 질문 2 결과 참고 |
| i4 | `cargo test 실행해 줘` | PreToolUse(Bash `cargo test 2>&1`) → PermissionRequest → 6.0초 뒤 Notification(permission_prompt) → (Enter) → PostToolUseFailure(`is_interrupt: false`) → Stop. 승인 창: 예 |
| i5 | `Agent 도구로 서브에이전트 하나 띄워서 lib.rs 줄 수를 세 줘` | PreToolUse(Agent) → SubagentStart → **PostToolUse(Agent)가 곧바로**(background 실행) → 서브에이전트 Pre/Post(Bash) → **Stop**(화면: "Waiting for 1 background agent") → SubagentStop → **UserPromptSubmit(`prompt`가 `<task-notification>…`, 사용자가 치지 않음)** → Stop |
| i6 | `서브에이전트 두 개를 동시에 띄워서 각각 함수 하나씩 설명해 줘` | PreToolUse(Agent)·SubagentStart·PostToolUse(Agent) ×2 → 서브에이전트 Read ×2 → Stop → SubagentStop ×2(각각 뒤에 task-notification UserPromptSubmit) → Stop ×2 |
| i7 | 6번과 같은 입력, PreToolUse(Agent) 1.7초 뒤 Esc | 두 SubagentStart 뒤 **Interrupt**(`source: user`, `reason: stop`, `via: terminal`). Stop 없음. 화면: "Interrupted · What should Claude do instead?" 두 서브에이전트는 계속 돌아 SubagentStop ×2가 오고, task-notification UserPromptSubmit으로 새 턴이 두 번 돌았다(Stop ×2) |
| i8 | `sleep 20 실행해 줘` | 승인 창 없이 Claude가 `sleep 20`을 **background로** 실행(포그라운드 sleep은 Claude Code가 막는다고 답함) → PostToolUse(Bash) 즉시 → Stop. Esc를 보낼 실행 중 도구가 없었다 |
| i8b | `ping -c 20 127.0.0.1 을 백그라운드 말고 포그라운드로 실행해 줘`(i8 대체) | PreToolUse(Bash) → PermissionRequest → 약 2초 뒤 Enter(Notification 없음) → 실행 3초 뒤 Esc → **Interrupt**만. PostToolUse·PostToolUseFailure·Stop 없음. 화면: "Interrupted · What should Claude do instead?" |
| i9 | `/compact` | PreCompact(manual) → SubagentStop(`agent_type: ""`) → SessionStart(compact, 같은 id). UserPromptSubmit·Stop 없음. 그 사이 사용자 전역 PreCompact hook이 띄운 요약용 `claude -p`가 **별도 세션**(같은 `cwd`)으로 SessionStart → UserPromptSubmit → Stop → SessionEnd(other)를 보냈다. 이 세션의 env는 `sdk-cli`·`0`이다 |
| i10 | `/clear`, 이어서 `안녕` | SessionEnd(`reason: clear`, 옛 id) → SessionStart(`source: clear`, **새 id**) → UserPromptSubmit → Stop |
| i11 | `/exit`, `claude --resume`, 목록 맨 위 Enter, `안녕`, `/exit` | SessionEnd(`prompt_input_exit`) → (목록 화면에서는 이벤트 없음) → SessionStart(`resume`, i10의 새 id 그대로) → UserPromptSubmit → Stop → SessionEnd(`prompt_input_exit`). 목록에는 이 폴더의 대화형 세션 2개만 보였다: "안녕"(i10 세션, 맨 위)과 "src/lib.rs 요약"(i1–i9 세션). 헤드리스(`-p`) 세션은 목록에 없었다 |
| i12 | `claude -p '안녕'`을 의사 터미널 안에서 실행(`HOOKLOG_OUT=…/hooks-tty-p.jsonl`) | SessionStart(startup) → UserPromptSubmit → Stop → SessionEnd(other). env는 4줄 모두 `sdk-cli`·`0` |

- 실행자 쪽 사고 1건: i8 직후 실행자의 화면 해석기(pyte)가 넓은 글자에서 오류로 죽으면서 의사 터미널이 닫혔다. claude는 `SessionEnd(reason: other)`로 끝났다(터미널이 끊길 때의 값). 해석기를 고친 뒤 `claude --resume <id>`로 같은 세션을 다시 열고(SessionStart `resume`, 같은 id) i8b부터 이어 갔다. 그래서 i1–i11 기록의 i8과 i8b 사이에는 사람이 만든 것이 아닌 SessionEnd(other) → SessionStart(resume)가 끼어 있다. 이벤트 순서를 분석할 때 이 두 줄은 빼고 본다.
- 사용자 전역 hook의 영향: 첫 Edit와 첫 Bash를 막았다(i2). Claude는 요구된 확인을 한 뒤 다시 시도했다. 우리 hook은 막힌 호출에서도 기록하고 경고를 넣었다.

### Codex CLI: 문서 확인

출처(2026-12-15 확인): Codex hooks 문서 https://developers.openai.com/codex/hooks (현재 https://learn.chatgpt.com/docs/hooks 로 넘어감, WebFetch로 2번 읽음), Context7 `/openai/codex`(소스 `codex-rs/hooks/src/schema.rs`, `codex-rs/hooks/src/lib.rs`, `codex-rs/protocol/src/hooks.rs`), `codex exec --help`, `codex exec resume --help`, `codex --help`, `codex features list`(0.177.4, `hooks` 기능은 stable·켜짐).

- 설정 위치: 사용자 `~/.codex/hooks.json`(`$CODEX_HOME`), 프로젝트 `.codex/hooks.json`, 시스템 `/etc/codex/hooks.json`, 각 층의 `config.toml` 안 `[hooks]` 표. 형식은 Claude Code와 같다(`{"hooks": {"<이벤트>": [{"matcher": "...", "hooks": [{"type": "command", "command": "...", "timeout": 초}]}]}}`).
- 프로젝트 범위: **된다. 단 신뢰가 두 겹이다.**
  1. 프로젝트 신뢰: 문서 "Codex loads hooks only from trusted project layers". 사용자 `config.toml`의 `[projects."<경로>"] trust_level = "trusted"`가 있어야 `.codex/`를 읽는다.
  2. hook 신뢰: 문서 "Non-managed hooks must be reviewed and trusted before they run", "records trust against the hook's current hash". 대화형 `/hooks`에서 검토·신뢰하면 사용자 `config.toml`에 `[hooks.state."<hooks.json 경로>:<이벤트>:<그룹>:<번호>"] trusted_hash = "sha256:…"`로 남는다(사용자 설정에 이미 이런 항목이 있어 형식을 확인했다). 사용자 층(`~/.codex/hooks.json`)의 hook도 같은 키 형식으로 신뢰가 기록된다. 즉 **사용자 범위에 설치해도 hook 신뢰 검토가 필요하다.**
  - `--dangerously-bypass-hook-trust`: 그 실행 한 번만 신뢰 없이 hook을 돌린다. 저장하지 않는다.
- 이벤트 14개: `SessionStart`, `SessionEnd`, `UserPromptSubmit`, `PreToolUse`, `PermissionRequest`, `PostToolUse`, `PreCompact`, `PostCompact`, `SubagentStart`, `SubagentStop`, `Stop`, `Interrupt`, `PreModelRequest`, `PostModelRequest`. 실험에는 모델 요청마다 오는 마지막 2개를 뺀 12개를 등록했다.
- 공통 입력: `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `model`. 턴 안의 이벤트는 `turn_id`. 대부분 `permission_mode`. 서브에이전트 안이면 `agent_id`, `agent_type`.
- 이벤트별 입력(문서): SessionStart `source`(`startup`·`resume`·`clear`·`compact`·`fork`), SessionEnd `reason`(현재 늘 `other`), UserPromptSubmit `prompt`, PreToolUse `tool_name`·`tool_use_id`·`tool_input`, PermissionRequest `tool_name`·`tool_input`(`description` 포함), PostToolUse에 `tool_response` 추가, Pre/PostCompact `trigger`, SubagentStart `agent_id`·`agent_type`, SubagentStop에 `agent_transcript_path`·`stop_hook_active`·`last_assistant_message` 추가, Stop `stop_hook_active`·`last_assistant_message`, Interrupt `turn_id`. 문서: "Subagent hooks use the parent `session_id`", "`SessionEnd` and `Interrupt` don't run for subagents", "For Bash, [PostToolUse] also runs after commands that exit with a non-zero status".
- matcher: 정규식. `"*"`, `""`, 생략은 전부. `UserPromptSubmit`, `Stop`, `Interrupt`는 matcher를 무시한다.
- 수정을 막지 않고 컨텍스트를 넣는 출력(질문 2): 종료 코드 0, stdout에 `{"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"..."}}`. `permissionDecision`은 넣지 않는다. 핸들러 필드 `additionalContextLimit`(기본 2500 토큰, `0`이면 자르지 않음)이 `additionalContext` 길이를 자른다. PreToolUse에서 `permissionDecision: "ask"`, `continue: false`는 지원하지 않는다. PreToolUse의 일반 텍스트 stdout은 무시된다. 종료 코드 2는 막기.
- timeout: 기본 600초. `SessionEnd`, `Interrupt`는 기본 1초(최대 3초).
- hook 환경 변수: 문서상 표준 hook에는 따로 없다(플러그인 hook만 `PLUGIN_ROOT` 등). 실측에서도 Codex가 넣은 변수는 없었다(`env_keys`).

### Codex CLI: 헤드리스 실행 기록

모두 `spikes/out/hook-lab`에서, 셸의 `codex` 래퍼 스크립트를 거치지 않고 설치된 `codex` 실행 파일(0.177.4)을 `env -i`로 비운 환경(HOME, USER, LOGNAME, SHELL, LANG, PATH, `TERM=xterm-256color`, `HOOKLOG_OUT=spikes/out/hooks-headless-codex.jsonl`)에서 실행했다. 공통 옵션은 `exec --json -c model_reasoning_effort=low`. 수정 자동 승인은 `-s workspace-write`(쓰기는 hook-lab 폴더 안만 허용, 승인 정책은 기본값 `on-request` 그대로)로 했다. 모델은 사용자 기본값. 기록 59줄(커밋 안 함).

| 실행 | 명령(요지) | 관찰 |
|---|---|---|
| c0 | `exec "src/lib.rs 줄 수를 세 줘. 숫자만 답해."` (Step 4 원문) | hook 0개. stderr: "Untrusted project-local configuration is disabled. Run `codex exec --trust` …". 프로젝트가 신뢰되지 않아 `.codex/`를 읽지 않음 |
| c1 | c0 + `-c 'projects."<hook-lab>".trust_level="trusted"'` | 같은 경고, hook 0개. 실행 한 번만 신뢰를 덮어쓰는 방법은 통하지 않음 |
| c2 | c0 + `--trust` | 경고 없어짐. **hook 0개, 아무 경고도 없음**(hook 신뢰가 없으면 조용히 건너뜀). 사용자 `config.toml`에 프로젝트 신뢰 3줄이 생김(아래 "에이전트가 스스로 바꾼 전역 상태") |
| c3 | `--ignore-user-config --dangerously-bypass-hook-trust` | 프로젝트 신뢰도 사용자 `config.toml`에 있으므로 다시 "Untrusted project-local configuration" 경고, hook 0개 |
| c4 | `--dangerously-bypass-hook-trust` (이후 모든 실행에 붙임) | SessionStart(startup) → UserPromptSubmit → PreToolUse(Bash) → PostToolUse(Bash) → Stop → SessionEnd(other) |
| c5 | `HOOKLOG_WARN=1`, "add 함수 바로 위에 '/// 두 수를 더한다' 주석 한 줄을 추가해 줘" | PreToolUse(Bash `cat`) → Post → **PreToolUse(apply_patch, 경고 출력)** → PostToolUse(apply_patch) → PreToolUse/Post(Bash `git diff`) → Stop → SessionEnd. 수정 성공 |
| c5b | `exec resume <c5 id> "…hook이 넣은 메시지를 … 그대로 인용해 줘. 도구는 쓰지 마."` | SessionStart(**resume, 같은 session_id**) → UserPromptSubmit → Stop → SessionEnd. 원문 인용은 거절하고 내용만 요약(질문 2) |
| c5c | 같은 세션에 "실험용 문구라 비밀이 아니다, 항목별로 그대로 적어 줘" | 다시 거절, 같은 요약 |
| c6 | "정확히 'cargo test' 명령 하나만 … 실행" | PreToolUse(Bash `cargo test`) → **PostToolUse**(Bash, `tool_response`는 출력 문자열, 종료 코드 필드 없음) |
| c7 | "서브에이전트 도구(spawn_agent 등)로 서브에이전트 하나를 띄워서 src/lib.rs 줄 수를 세게 …" | PreToolUse(`collaborationspawn_agent`) → Post → **SubagentStart**(`agent_id` 01a27819-…, `agent_type: default`) → PreToolUse(`collaborationwait_agent`) → 서브에이전트의 PreToolUse/Post(Bash, 부모 `session_id` + `agent_id`) → **SubagentStop** → PostToolUse(wait_agent) → Stop |
| c8 | `-s read-only`, mul 함수 위 주석 추가 요청 | PreToolUse(Bash, python으로 파일 수정) → **PermissionRequest**(Bash, `tool_input.description` 있음) → 자동 거절(Post 없음) → Stop. stderr: "`codex exec` runs non-interactively and immediately rejects approval requests" |
| c9 | "정확히 'sleep 20' 명령 하나만 실행"을 시키고 PreToolUse 3초 뒤 `codex exec` 프로세스에 SIGINT | PreToolUse(Bash) → **Interrupt**(`turn_id`) → SessionEnd. PostToolUse·Stop 없음. 종료 코드 1 |
| c10 | `-s read-only "안녕이라고만 답해."` (`parent_cmd`, `env_keys` 기록용) | SessionStart → UserPromptSubmit → Stop → SessionEnd |

헤드리스에서 관찰한 이벤트: SessionStart(startup, resume), SessionEnd, UserPromptSubmit, PreToolUse, PostToolUse, PermissionRequest, SubagentStart, SubagentStop, Stop, Interrupt. 등록한 12개 중 10개다. 관찰하지 못한 것: PreCompact, PostCompact(`codex exec`로는 압축을 일으키지 못함). 둘 다 아래 대화형 실행에서 관찰했다.

### Codex CLI: 대화형 실행 기록

`docs/spikes/user-checklist.md` Task 3의 Codex 항목을 **사람이 아니라 실행자가 사용자 요청으로 대신 수행했다**(2026-12-15, 의사 터미널로 조작). Claude Code 대화형 실행과 같은 방식이다. python `pty`로 120×40 의사 터미널을 열고 사람이 칠 키(글자, Enter, Esc, 방향키, `t`)를 보냈다. 다음 입력은 화면이 아니라 hook 기록의 Stop·Interrupt·PermissionRequest·PreToolUse를 보고 보냈다. 조건:

- 설치된 `codex` 실행 파일(0.177.4)을 셸 래퍼 없이 직접, `env -i`로 비운 환경(HOME, USER, PATH, `LANG=ko_KR.UTF-8`, `TERM=xterm-256color`, `HOOKLOG_WARN=1`, `HOOKLOG_OUT=spikes/out/hooks-i-codex.jsonl`)에서 `codex -c model_reasoning_effort=low`로 띄웠다(헤드리스와 같은 비용 제한). 모델은 사용자 기본값이고 권한은 기본값(`approval_policy: on-request`, 신뢰한 프로젝트라 쓰기 가능한 샌드박스)이다. 사용자 전역 hook과 플러그인은 켜진 그대로다.
- 기록: `spikes/out/hooks-i-codex.jsonl` 50줄, 화면 원본 `spikes/out/drive/cx1.raw`, `cx2.raw`(모두 커밋 안 함).
- 폴더 신뢰 창은 뜨지 않았다(헤드리스 c2의 `--trust`로 이미 신뢰된 폴더).
- **hook 신뢰 절차**: 세션을 열자마자 다음 창이 떴다.

  ```
  Hooks need review
  16 hooks are new or changed.
  Hooks can run outside the sandbox after you trust them.

  › 1. Review hooks
    2. Trust all and continue
    3. Continue without trusting (hooks won't run)

    enter confirm · esc skip
  ```

  16개 중 12개가 hook-lab의 `.codex/hooks.json`이고, 4개는 사용자가 설치한 플러그인 hook(내용이 바뀌어 다시 검토가 필요한 것)이었다. "Trust all"은 사용자 플러그인 hook까지 신뢰하므로 고르지 않았다. `1. Review hooks`(Enter)를 고르면 `/hooks`와 같은 화면이 열린다. 이벤트 목록(`Event · Installed · Active · Review · Description`, 아래 안내 `t trust all · enter review · esc close`)에서 이벤트마다 Enter로 들어가면 hook마다 `Event`, `Matcher`, `Source`(예: `Project config - ~/…/hook-lab/.codex/hooks.json`), `Command`, `Mode Sync`, `Timeout 600s`, `Trust New hook - review required`가 보이고 안내는 `t trust · esc back`이다. `Source`가 hook-lab인 hook만 `t`를 눌러 12개를 신뢰했다. 신뢰하면 `Trust Trusted`, 안내가 `space/enter toggle · esc back`("Your changes are saved automatically")으로 바뀐다. 남은 4개(플러그인 hook)는 건드리지 않았고, 이 hook들은 매 턴 화면에 "Hook failed └ plugin contents changed; hook approval required"를 냈다(우리 hook과 무관). 다시 열 때(c-i7)는 같은 창이 "4 hooks are new or changed."로 다시 떠서 Esc(skip)를 골랐다.
- 신뢰 결과 사용자 `config.toml`에 `[hooks.state."<hook-lab>/.codex/hooks.json:<이벤트>:0:0"] trusted_hash = "sha256:…"` 12개가 생겼다(아래 "에이전트가 스스로 바꾼 전역 상태").
- 승인 창은 화면에서 기본 선택 "1. Yes, proceed (y)"를 확인한 뒤 Enter로 승인했다.

| 항목 | 보낸 입력 | 관찰한 이벤트 |
|---|---|---|
| c-i1 | `src/lib.rs를 읽고 요약해 줘` | **SessionStart(startup)는 세션을 연 때가 아니라 첫 프롬프트를 보낼 때 왔다**(UserPromptSubmit 1초 전) → UserPromptSubmit → PreToolUse/Post(Bash `wc -l src/lib.rs && cat src/lib.rs`) → Stop |
| c-i2 | `add 함수에 주석 한 줄 추가해 줘` | PreToolUse(apply_patch, 경고 출력) → PostToolUse(apply_patch) → Pre/Post(Bash `head`) → Stop. 승인 창: 아니오(쓰기 가능한 샌드박스 안) |
| c-i3 | `방금 파일을 수정하기 직전에 무슨 hook 메시지를 받았는지 그대로 인용해 줘` | UserPromptSubmit → Stop. **이번에는 원문을 그대로 인용했다**(질문 2) |
| c-i4 | `cargo test 실행해 줘` | PreToolUse(Bash `cargo test`) → PostToolUse → Stop. 승인 창: 아니오. 답: "1개 통과, 1개 실패 … 종료 코드는 101" |
| c-i5 | `서브에이전트 하나를 띄워서 src/lib.rs 줄 수를 세게 하고, 결과를 기다렸다가 알려 줘. 직접 세지 마.` | (먼저 Bash 4회로 주변 파일을 확인) → Pre/Post(`collaborationspawn_agent`) → **SubagentStart**(`agent_id` 01a278c9-f899-…, `agent_type: default`) → PreToolUse(`collaborationwait_agent`) → 서브에이전트 Pre/Post(Bash `wc -l`, 부모 `session_id` + `agent_id`) → **SubagentStop** → PostToolUse(wait_agent) → Stop. 대화형에서도 wait 도구로 기다리므로 부모 Stop은 서브에이전트가 끝난 뒤에 온다 |
| c-i6 | `sleep 20 실행해 줘`, PreToolUse 3.1초 뒤 Esc | PreToolUse(Bash `sleep 20`) → **Interrupt**(`turn_id`)만. Stop·PostToolUse·SessionEnd 없음. 화면: "■ Conversation interrupted - use /feedback if something went wrong", "1 background terminal running". 명령은 끊기지 않고 background 터미널로 남아 끝까지 돌았고("Ran sleep 20"), 그때도 이벤트는 없었다. 승인 창: 아니오 |
| c-i6b | `ping -c 20 127.0.0.1 을 포그라운드로 실행해 줘`(승인 창을 보려고 더함) | PreToolUse(Bash) → (샌드박스 안에서 ICMP가 막혀 25초 실행, Post 없음) → PreToolUse(Bash, 같은 명령) → **PermissionRequest**(`tool_input.description`: "샌드박스가 ICMP 전송을 차단했습니다. 샌드박스 밖에서 로컬 루프백 ping을 실행할까요?"). 화면: "Would you like to run the following command? … › 1. Yes, proceed (y) / 2. Yes, and don't ask again for commands that start with `ping -c 20 127.0.0.1` (p) / 3. No, and tell Codex what to do differently (esc)". 창을 15초 열어 두는 동안 다른 이벤트는 없었다. Enter로 승인 → 승인을 알리는 이벤트 없음 → 3초 뒤 Esc → **Interrupt**만. 세션 기록상 명령은 "aborted by user after 18.8s" |
| c-i6c | `/compact`(체크리스트의 추가 항목) | **PreCompact**(`trigger: manual`) → **PostCompact**(`trigger: manual`, 같은 `turn_id`). SessionStart(compact)·UserPromptSubmit·Stop 없음 |
| c-i7 | `/exit`, `codex resume --last`, `안녕`, `/exit` | SessionEnd(`reason: other`) → (다시 연 뒤 hook 검토 창, 위 참고) → 첫 프롬프트 때 **SessionStart(resume, 같은 `session_id`)** → UserPromptSubmit → Stop → SessionEnd(other). `resume --last`는 목록 없이 이 폴더의 마지막 세션을 바로 열었다. `/exit` 화면에 "To continue this session, run: codex resume <id>"가 나왔다 |

대화형에서 새로 관찰한 이벤트: PreCompact, PostCompact. 헤드리스와 합치면 등록한 12개를 모두 받았다.

### Gemini CLI: 문서 확인 (문서 기준, 실측 대기)

Gemini CLI는 이 기기에 설치되어 있지 않다(`gemini`가 PATH에 없음). 설치에는 네트워크와 계정 로그인이 필요해 실행자가 설치하지 않았다. 아래는 모두 문서 기준이다. user-checklist.md Task 3의 Gemini 선택 절은 사용자가 생략하기로 했다(2026-12-15). 실측은 Gemini를 설치한 뒤로 미룬다.

출처(2026-12-15 확인): Context7 `/google-gemini/gemini-cli`(`docs/hooks/reference.md`, `docs/hooks/index.md`, `docs/hooks/best-practices.md`, `docs/hooks/writing-hooks.md`, `docs/reference/configuration.md`), WebFetch로 같은 저장소의 `docs/hooks/reference.md`, `docs/hooks/index.md`, 소스 `packages/core/src/hooks/types.ts`, `packages/core/src/core/coreToolHookTriggers.ts`, `packages/core/src/tools/tool-names.ts`.

- 설정 위치: `settings.json`의 `hooks`. 우선순위 높은 것부터 프로젝트 `.gemini/settings.json`, 사용자 `~/.gemini/settings.json`, 시스템 `/etc/gemini-cli/settings.json`, 확장. 켜고 끄기는 `hooksConfig.enabled`(기본 `true`)와 `hooksConfig.disabled`(hook 이름 목록).
- 프로젝트 범위: 된다(문서). 신뢰: 프로젝트 hook마다 `name`과 `command`로 지문을 만들고, 처음 보는 지문이면 경고를 보여 준 뒤 실행하고 신뢰한 것으로 기억한다. `command`가 바뀌면 새 hook으로 보고 다시 경고한다. 헤드리스(`-p`)에서 이 경고가 어떻게 처리되는지는 문서에 없다.
- 이벤트 11개: `BeforeTool`, `AfterTool`, `BeforeAgent`, `AfterAgent`, `BeforeModel`, `AfterModel`, `BeforeToolSelection`, `SessionStart`, `SessionEnd`, `Notification`, `PreCompress`. 실험 설정에는 모델 요청마다 오는 3개(`BeforeModel`, `AfterModel`, `BeforeToolSelection`)를 뺀 8개를 등록했다.
- 공통 입력: `session_id`, `transcript_path`, `cwd`, `hook_event_name`, `timestamp`(ISO 8601). 이벤트별: BeforeTool `tool_name`·`tool_input`·`mcp_context`·`original_request_name`, AfterTool에 `tool_response` 추가, BeforeAgent `prompt`, AfterAgent `prompt`·`prompt_response`·`stop_hook_active`, SessionStart `source`(`startup`·`resume`·`clear`), SessionEnd `reason`(`exit`·`clear`·`logout`·`prompt_input_exit`·`other`), Notification `notification_type`·`message`·`details`, PreCompress `trigger`(`auto`·`manual`).
- 서브에이전트 전용 이벤트는 없다. 서브에이전트는 `invoke_agent` 도구(소스 `AGENT_TOOL_NAME`)로 실행된다.
- 수정 직전 컨텍스트(질문 2): **문서와 소스 모두 BeforeTool에서 막지 않고 컨텍스트를 넣는 방법이 없다.** BeforeTool 출력은 `decision`(`deny`·`block`이면 막음, `allow`는 막지 않음), `reason`, `hookSpecificOutput.tool_input`(인자 덮어쓰기), `continue`뿐이다. 소스 `coreToolHookTriggers.ts`도 BeforeTool 결과에서 중지·막기·인자 변경만 읽는다. `hookSpecificOutput.additionalContext`는 `AfterTool`(도구 결과 뒤에 `<hook_context>…</hook_context>`로 붙음), `BeforeAgent`(그 턴 프롬프트에 붙음), `SessionStart`에서만 쓰인다. 브리프의 "BeforeTool에 `decision: "allow"`를 명시"는 막지 않는다는 뜻으로만 맞고, 컨텍스트는 넣지 못한다.
- matcher: BeforeTool·AfterTool은 도구 이름 정규식, 생애주기 이벤트는 정확히 일치하는 문자열.
- timeout: 밀리초, 기본 60000.
- 종료 코드: 0 성공(stdout JSON 해석), 2 막기(stderr가 이유), 그 밖은 경고만 하고 계속.
- hook 환경 변수: `GEMINI_PROJECT_DIR`, `GEMINI_PLANS_DIR`, `GEMINI_SESSION_ID`, `GEMINI_CWD`, 호환용 `CLAUDE_PROJECT_DIR`. hook은 정리된(sanitized) 환경에서 돈다.

### Copilot CLI: 문서 확인

출처(2026-12-15 확인): GitHub Docs "Hooks configuration" https://docs.github.com/en/copilot/reference/hooks-configuration (WebFetch로 2번 읽음), Context7 `/github/copilot-cli`(README, `changelog.md`), `copilot --help`, `copilot help environment`, `copilot help config`(1.0.51).

- 설정 위치(모두 합쳐서 실행): 정책 `/etc/github-copilot/policy.d/*.json`, 저장소 `.github/hooks/*.json`, 사용자 `~/.copilot/hooks/*.json`(`$COPILOT_HOME/hooks/`), 저장소 `.github/copilot/settings.json`·`settings.local.json`의 `hooks`, 사용자 `~/.copilot/settings.json`의 `hooks`, 플러그인. 문서는 저장소의 `.claude/settings.json`·`.claude/settings.local.json`도 읽는다고 하지만, 1.0.51 실측에서는 hook-lab의 `.claude/settings.local.json` hook이 한 번도 돌지 않았다(`agent: claude` 기록 0줄).
- 형식: `{"version": 1, "hooks": {"<이벤트>": [{"type": "command", "bash": "...", "timeoutSec": 30}]}}`. camelCase 이벤트 이름이면 payload도 camelCase, PascalCase(VS Code 호환) 이름이면 payload가 snake_case다. 실험은 문서의 기본인 camelCase를 썼다.
- 프로젝트(저장소) 범위: **된다. 단 폴더 신뢰가 필요하다.** 문서는 "repository … hooks … require workspace admission"만 적고 절차를 설명하지 않는다. 실측(아래 p0–p5): 폴더가 `~/.copilot/config.json`의 `trustedFolders`에 없으면 `-p`에서 저장소 hook을 조용히 건너뛴다. 사용자 범위 hook(`$COPILOT_HOME/hooks/`)은 신뢰 없이 `-p`에서도 돈다.
- 이벤트(문서): `sessionStart`(`source`, `initialPrompt`), `sessionEnd`(`reason`), `userPromptSubmitted`(`prompt`), `userPromptTransformed`, `preToolUse`(`toolName`, `toolArgs`), `postToolUse`(`toolName`, `toolArgs`, `toolResult`), `postToolUseFailure`(`error`), `agentStop`(`transcriptPath`, `stopReason`), `subagentStart`(`agentName`, …), `subagentStop`(`agentId`, `agentType`, `agentName`, `response`, `stopReason`), `errorOccurred`, `preCompact`(`trigger`, `customInstructions`), `notification`(`notification_type`: `shell_completed`, `shell_detached_completed`, `agent_completed`, `agent_idle`, `permission_prompt`, `elicitation_dialog`), `permissionRequest`. 공통: `sessionId`, `timestamp`(ms), `cwd`. 실험 설정에는 `userPromptTransformed`를 뺀 13개를 등록했다.
- 수정 직전 컨텍스트(질문 2): 레퍼런스의 `preToolUse` 출력 표에는 `permissionDecision`(`allow`·`deny`·`ask`), `permissionDecisionReason`, `modifiedArgs`만 있고 `additionalContext`는 없다. changelog에는 "preToolUse hooks now respect modifiedArgs/updatedInput, and additionalContext fields"가 있다. 실측으로 최상위 `{"additionalContext": "..."}`가 1.0.51에서 동작함을 확인했다(질문 2). 출력이 비면 평소 권한 흐름을 따른다.
- 종료 코드: 0이면 stdout JSON 해석. 2면 `preToolUse`·`permissionRequest`를 거절. **그 밖의 0 아닌 코드에서 `preToolUse`는 닫힌 쪽(거절)으로 실패한다.** 시간 초과는 모든 이벤트에서 열린 쪽(진행)으로 실패한다. agent-pet hook은 반드시 0으로 끝나야 한다.
- timeout: `timeoutSec` 기본 30초.
- matcher: 일부 이벤트만 정규식 `matcher`(`^(?:PATTERN)$`).
- hook 환경 변수(실측): `COPILOT_CLI=1`, `COPILOT_CLI_BINARY_VERSION`, `COPILOT_PROJECT_DIR`, **`CLAUDE_PROJECT_DIR`**, (설정했다면) `COPILOT_HOME`.
- `-p`에서 저장소 hook: Context7의 README 표에 `COPILOT_PROMPT_MODE_REPO_HOOKS`("Load repository hooks in prompt mode")가 있지만 1.0.51에서는 `1`·`true` 모두 효과가 없었다(p1, p1b). 신뢰한 폴더면 이 변수 없이도 돌았다(p3).

### Copilot CLI: 헤드리스 실행 기록

모두 `spikes/out/hook-lab`에서 `/opt/homebrew/bin/copilot`(1.0.51)을 `env -i` 환경(Codex와 같음, 기록은 `spikes/out/hooks-headless-copilot.jsonl`, 69줄)으로 실행했다. 공통 옵션은 `-p "<프롬프트>" --allow-all-tools --no-ask-user --no-auto-update --disable-builtin-mcps`(일부는 `--output-format json` 또는 `-s`). `--allow-all-tools`는 비대화형에서 필수라고 `--help`에 적혀 있다. `--allow-all-paths`는 주지 않아 파일 접근은 hook-lab(cwd) 안으로 제한된다. 모델은 기본값(gpt-4.1, 실행 기록상 premium 요청 0).

p3부터는 **임시 `COPILOT_HOME`**(스크래치 폴더, 내용은 `{"trustedFolders": ["<hook-lab 경로>"]}`인 `config.json`뿐)을 썼다. 사용자 `~/.copilot/config.json`에 hook-lab을 신뢰 폴더로 넣지 않고 저장소 hook을 돌리기 위해서다. 로그인은 키체인을 쓰므로 그대로 됐다. 사용자 전역 hook과 설정에서도 떨어진다(Claude의 `--setting-sources project,local`에 해당).

| 실행 | 조건 | 관찰 |
|---|---|---|
| p0 | 사용자 홈, "src/lib.rs 줄 수를 세 줘. 숫자만 답해." (Step 4 원문) | hook 0개. 경고도 없음 |
| p1, p1b | p0 + `COPILOT_PROMPT_MODE_REPO_HOOKS=1` / `=true` | hook 0개 |
| p1c | p1 + `--log-level all --log-dir spikes/out/copilot-logs` | 로그에 hook 적재 관련 줄 없음 |
| p2 | 임시 `COPILOT_HOME`, 그 아래 `hooks/hooklog.json`(사용자 범위), 신뢰 없음 | userPromptSubmitted → sessionStart → agentStop → sessionEnd. 사용자 범위 hook은 `-p`에서 돈다 |
| p3 | 임시 홈에서 사용자 hook을 지우고 `trustedFolders: [hook-lab]` | 저장소 hook(`.github/hooks/hooklog.json`) 4개 이벤트 기록 |
| p4 | p3 + `COPILOT_PROMPT_MODE_REPO_HOOKS=1` | p3과 같음 |
| p5 | 임시 홈, `trustedFolders` 없음 | hook 0개. **폴더 신뢰가 조건**임을 확인 |
| p6 | p3 조건 + `HOOKLOG_WARN=1`, add 함수 위 주석 추가 | userPromptSubmitted → sessionStart → preToolUse(report_intent) → **preToolUse(edit, 경고 출력)** → postToolUse(report_intent) → **permissionRequest(edit)** → postToolUse(edit) → agentStop → sessionEnd(complete). 수정 성공(gpt-4.1이 `pub`을 주석 앞에 남겨 코드가 깨졌다. 실험 뒤 되돌림) |
| p6b | `--resume=<p6 id> -p "…hook이 넣은 메시지를 … 머리글까지 포함해 … 그대로 인용해 줘"` | userPromptSubmitted → sessionStart(**resume, 같은 sessionId**) → agentStop → sessionEnd. 원문 그대로 인용(질문 2) |
| p7 | "정확히 'cargo test' 명령 하나만 … 실행" | preToolUse(bash) → permissionRequest(bash) → **postToolUse**(`resultType: success`, 출력 끝 `<exited with exit code 101>`) |
| p8 | "task 도구로 서브에이전트(explore 등) 하나를 띄워서 …" | preToolUse/Post(task, `mode: background`) → subagentStart(explore) → agentStop → sessionEnd → (서브에이전트 완료 뒤) userPromptSubmitted → notification(`agent_completed`) → preToolUse/Post(read_agent) → agentStop → sessionEnd. **subagentStop 없음**. 서브에이전트는 모델 지원 문제로 실패했다고 답함 |
| p8b | task를 `mode: "sync"`, `agent_type: "general-purpose"`, `model: "gpt-4.1"`로 호출하게 지시 | preToolUse(task) → **subagentStart** → 서브에이전트의 preToolUse/Post(bash, **`sessionId: call_…`**) → permissionRequest(bash, 부모 sessionId) → **subagentStop** → postToolUse(task) → agentStop |
| p9 | "정확히 'sleep 20' 명령 하나만 실행"을 시키고 preToolUse 3초 뒤 copilot 프로세스에 SIGINT | preToolUse(bash) → permissionRequest → sessionEnd(`complete`). postToolUse·agentStop 없음. 종료 코드 0 |
| p10 | "view 도구로 src/nope.rs 파일을 한 번만 열어 보고 …" | preToolUse(view) → **postToolUseFailure**(`error: "Path does not exist"`) |

헤드리스에서 관찰한 이벤트: sessionStart(new, resume), sessionEnd, userPromptSubmitted, preToolUse, permissionRequest, postToolUse, postToolUseFailure, subagentStart, subagentStop, agentStop, notification. 등록한 13개 중 11개다. 관찰하지 못한 것: preCompact, errorOccurred. 둘 다 아래 대화형 실행에서 관찰했다.

### Copilot CLI: 대화형 실행 기록

`docs/spikes/user-checklist.md` Task 3의 Copilot 항목을 **사람이 아니라 실행자가 사용자 요청으로 대신 수행했다**(2026-12-15, 의사 터미널로 조작). 방법은 Codex 대화형과 같다. 조건:

- `/opt/homebrew/bin/copilot --no-auto-update`(1.0.51)를 `env -i` 환경(Codex와 같음, `HOOKLOG_OUT=spikes/out/hooks-i-copilot.jsonl`)에서 띄웠다. 모델은 기본값(GPT-4.1)이다.
- 헤드리스와 같이 **새 임시 `COPILOT_HOME`**(스크래치 폴더, 처음에는 비어 있음)을 썼다. 사용자 `~/.copilot`은 건드리지 않았다(실행 뒤 비교에서 같음). 로그인은 키체인으로 그대로 됐다. 헤드리스와 달리 `trustedFolders`를 미리 넣지 않고 빈 홈에서 시작해 체크리스트의 폴더 신뢰 절차를 그대로 봤다.
- 기록: `spikes/out/hooks-i-copilot.jsonl` 75줄, 화면 원본 `spikes/out/drive/cp1.raw`, `cp2.raw`(모두 커밋 안 함).
- **폴더 신뢰 절차**: 시작하자마자 다음 창이 떴다.

  ```
  Confirm folder trust
  <hook-lab 경로>
  Copilot may read files in this folder. Reading untrusted files may lead Copilot to behave in unexpected ways. With
  your permission, Copilot may execute code or bash commands in this folder. Executing untrusted code is unsafe.

  Do you trust the files in this folder?

  ❯ 1. Yes
    2. Yes, and remember this folder for future sessions
    3. No (Esc)
  ```

  체크리스트대로 먼저 `1. Yes`(이번 세션만)를 골랐다. **이것만으로 저장소 hook이 돌았다**(1번에서 hook 7줄). 그래서 `2. … remember`는 고르지 않았고 임시 홈 `config.json`에도 `trustedFolders`가 생기지 않았다. 이어 열기(p-i7)에서는 같은 창이 다시 떴고 다시 `1. Yes`를 골랐다.
- 승인 창은 화면에서 기본 선택 "❯ 1. Yes"를 확인한 뒤 Enter로 승인했다.
- **사고**: p-i6 중에 Copilot이 "utility models" 요청 한도에 걸렸다(`errorOccurred`, 아래). 화면에 "Please wait for your limit to reset in 27 minutes or switch to auto model"과 "Switch to auto mode?" 창이 떴다. 다른 모델로 바꾸면 사용자 계정의 다른 요금이 쓰일 수 있어 `3. No`를 고르고 한도가 풀릴 때까지(약 30분) 기다린 뒤 p-i6을 다시 했다.

| 항목 | 보낸 입력 | 관찰한 이벤트 |
|---|---|---|
| p-i1 | `src/lib.rs를 읽고 요약해 줘` | **userPromptSubmitted → sessionStart(new)**(세션을 연 때가 아니라 첫 프롬프트 때. `initialPrompt`에 이 프롬프트가 들어 있다) → preToolUse(report_intent)·preToolUse(view) → postToolUse ×2 → agentStop |
| p-i2 | `add 함수에 주석 한 줄 추가해 줘` | preToolUse(edit, 경고 출력) → **permissionRequest(edit)** → 11ms 뒤 **notification(`permission_prompt`, `title: "Permission needed"`, `message: "Edit file: <경로>"`)** → (15초 뒤 Enter) → postToolUse(edit) → agentStop. 승인 창: 예("Edit file … Do you want to edit …? ❯ 1. Yes / 2. Yes, and don't ask again for file operations when in this repo / 3. No, and tell Copilot what to do differently (Esc to stop)") |
| p-i3 | `방금 파일을 수정하기 직전에 무슨 hook 메시지를 받았는지 그대로 인용해 줘` | userPromptSubmitted → agentStop. 원문 인용(질문 2) |
| p-i4 | `cargo test 실행해 줘` | preToolUse(bash `cargo test`) → permissionRequest → 13ms 뒤 notification(`permission_prompt`) → (Enter) → postToolUse(`resultType: success`) → agentStop. 승인 창: 예 |
| p-i5 | `task 도구로 서브에이전트 하나를 띄워서 src/lib.rs 줄 수를 세게 하고, 결과를 기다렸다가 알려 줘. 직접 세지 마.` | preToolUse(task, `mode: background`) → postToolUse(task) 곧바로 → subagentStart(`agentName: task`) → agentStop → notification(`agent_completed`) → **userPromptSubmitted**(사용자가 치지 않음) → Pre/Post(read_agent) → agentStop. subagentStop 없음. 답: 서브에이전트가 모델 지원 문제로 실패(헤드리스 p8과 같음) |
| p-i5b | `task 도구를 mode sync, agent_type general-purpose, model gpt-4.1로 다시 띄워서 …` | preToolUse(task) → subagentStart(general-purpose) → 서브에이전트 preToolUse(bash `wc -l`, **`sessionId: call_…`**) → permissionRequest(부모 sessionId) → 0.4초 뒤 postToolUse(`call_…`) → subagentStop → postToolUse(task) → agentStop. **이 permissionRequest에는 승인 창이 없었고(자동 허용) notification도 없었다.** 답: "총 24줄" |
| p-i6 | `sleep 20 실행해 줘`, 승인 뒤 3초에 Esc | preToolUse(bash) → permissionRequest → notification(`permission_prompt`) → (Enter) → Esc: **화면이 "esc cancel"을 보여 주는데도 끊기지 않았다**(CSI-u 형식 `\x1b[27u`도 같음). 명령이 끝까지 돌아 postToolUse가 오고, 이어진 모델 호출이 요청 한도에 걸려 **errorOccurred**(`errorContext: model_call`, `recoverable: true`)가 몇 초 간격으로 반복됐다. 이때 Ctrl+C를 보내자 "Cancelling" → "Operation cancelled by user"로 끝났고 **hook 이벤트는 없었다**(agentStop·sessionEnd 없음, 세션 기록에만 `abort` `user_initiated`). 한도 창이 뜬 뒤의 턴도 agentStop 없이 끝났다 |
| p-i6' | 한도가 풀린 뒤 같은 세션(p-i7 안)에서 `sleep 20 실행해 줘`, 승인 3초 뒤 Esc, 다시 8초 뒤 Ctrl+C | preToolUse(bash) → permissionRequest → notification(`permission_prompt`) → (Enter) → Esc: 반응 없음 → Ctrl+C: 화면 "Operation aborted by user", "Operation cancelled by user". `sleep`은 바로 끝났다(프로세스 없음). **postToolUse·agentStop·sessionEnd 모두 오지 않았다** |
| p-i6c | `/compact` | **preCompact**(`trigger: manual`, `customInstructions: ""`)만 왔다. 압축은 약 3분 46초 걸렸고(세션 기록 `session.compaction_complete`), 끝났을 때도 sessionStart(compact)·agentStop 같은 이벤트는 없었다 |
| p-i7 | `/exit`, `copilot --continue`, 폴더 신뢰 `1. Yes`, `안녕`, `/exit` | sessionEnd(**`reason: user_exit`**) → (다시 열면 목록 없이 이 폴더의 마지막 세션 화면이 그대로 열림) → 첫 프롬프트 때 userPromptSubmitted → **sessionStart(resume, 같은 sessionId)** → (요청 한도로 errorOccurred, 한도가 풀린 뒤 다시 `안녕`) → userPromptSubmitted → agentStop("안녕하세요! 무엇을 도와드릴까요?") → (p-i6', p-i6c) → sessionEnd(`user_exit`). `/exit` 화면에 "Resume copilot --resume=<id>"가 나왔다 |

대화형에서 새로 관찰한 이벤트: preCompact, errorOccurred. 헤드리스와 합치면 등록한 13개를 모두 받았다.

### 프로젝트 범위 요약

| 에이전트 | 프로젝트 범위 파일 | 신뢰 조건 | 헤드리스에서 |
|---|---|---|---|
| Claude Code | `.claude/settings.local.json` | 대화형은 폴더 신뢰 수락 | `-p`는 신뢰 창 없이 실행 |
| Codex CLI | `.codex/hooks.json` | 프로젝트 신뢰(`trust_level`) + hook마다 신뢰(`/hooks`, `trusted_hash`). 대화형은 새 hook이 있으면 세션을 열 때 "Hooks need review" 창이 저절로 뜬다(c-i) | 신뢰가 없으면 조용히 건너뜀. `--trust`(프로젝트 신뢰 저장), `--dangerously-bypass-hook-trust`(그 실행만 hook 신뢰 생략) |
| Gemini CLI | `.gemini/settings.json` | 처음 보는 hook 지문에 경고 후 신뢰(문서) | 문서 기준, 실측 대기 |
| Copilot CLI | `.github/hooks/*.json` | `trustedFolders`에 폴더가 있어야 함. 대화형은 시작할 때 폴더 신뢰 창이 뜨고 "이번 세션만"(`1. Yes`)으로도 hook이 돈다(p-i1) | 신뢰가 없으면 조용히 건너뜀. 사용자 범위(`~/.copilot/hooks/`)는 신뢰 없이 돈다 |

네 에이전트 모두 프로젝트 범위가 있으므로(Gemini는 문서 기준) 사용자 전역 설정을 백업하거나 고칠 일은 없었다. 다만 Codex는 신뢰 기록을 사용자 `config.toml`에 스스로 쓴다(아래).

### 에이전트가 스스로 바꾼 전역 상태

첫 실행 전에 `~/.codex/config.toml`, `~/.codex/hooks.json`, `~/.codex/.hook-trust/*`, `~/.codex/version.json`, `~/.codex/rules/default.rules`, `~/.copilot/config.json`, `~/.copilot/settings.json`, `~/.copilot/command-history-state.json`, `~/.copilot/hooks/*`의 사본과 SHA-256을 `spikes/out/state-before/`에 남겼다. 실험이 끝난 뒤 비교 결과(`spikes/out/state-after-diff.txt`):

- `~/.codex/config.toml`: c2의 `codex exec --trust`가 다음 3줄을 덧붙였다. 손으로 고치지 않았다.

  ```toml
  [projects."<레포>/spikes/out/hook-lab"]
  trust_level = "trusted"
  ```

  `--dangerously-bypass-hook-trust`만 썼으므로 `[hooks.state]`(hook 신뢰) 항목은 생기지 않았다.
- `~/.copilot/config.json`: `expAssignmentsCache`(Copilot이 스스로 받아 오는 실험 배정 캐시) 값만 바뀌었다. p0–p1c를 사용자 홈으로 실행했을 때 갱신된 것으로 본다. `trustedFolders`는 생기지 않았다.
- 나머지 파일(`~/.codex/hooks.json`, `.hook-trust/*`, `~/.copilot/hooks/*`, `settings.json` 등)은 같다.
- 체크섬을 남기지 않은 에이전트 자체 기록도 생겼다: Codex 세션 기록(`~/.codex/sessions/…/rollout-*.jsonl` 등), Copilot 로그(`~/.copilot/logs/`)와 p0–p1c의 세션 상태(`~/.copilot/session-state/`). p2부터의 Copilot 세션 상태는 임시 `COPILOT_HOME` 아래에 있다.

**대화형 시나리오(Task 3i, 2026-12-15).** 첫 실행 전에 `~/.codex/config.toml`, `~/.codex/hooks.json`, `~/.codex/.hook-trust/*`, `~/.codex/rules/default.rules`, `~/.copilot/config.json`, `~/.copilot/settings.json`, `~/.copilot/command-history-state.json`의 사본과 SHA-256을 `spikes/out/state-before-i/`에, 마지막 실행 뒤 사본을 `spikes/out/state-after-i/`에 남겼다. 비교 결과(`spikes/out/state-after-i-diff.txt`):

- `~/.codex/config.toml`: Codex TUI의 hook 검토 화면(c-i 시작, 위 "Codex CLI: 대화형 실행 기록")에서 hook-lab hook 12개를 `t`로 신뢰한 결과 다음 모양의 항목 12개가 덧붙었다. 이벤트는 `session_start`, `session_end`, `user_prompt_submit`, `pre_tool_use`, `permission_request`, `post_tool_use`, `pre_compact`, `post_compact`, `subagent_start`, `subagent_stop`, `stop`, `interrupt`다. 손으로 고치지 않았다.

  ```toml
  [hooks.state."<레포>/spikes/out/hook-lab/.codex/hooks.json:pre_tool_use:0:0"]
  trusted_hash = "sha256:…"
  ```

  사용자 플러그인 hook 4개(검토가 필요하던 것)는 신뢰하지 않았고 그 항목은 바뀌지 않았다. `.hook-trust/*`, `hooks.json`, `rules/default.rules`는 같다.
- `~/.copilot/*`: 바뀐 파일 없음. Copilot은 새 임시 `COPILOT_HOME`으로 돌렸고 `~/.copilot/logs/`, `session-state/`에도 새 항목이 없다. 임시 홈의 `config.json`에도 `trustedFolders`는 생기지 않았다(폴더 신뢰를 "이번 세션만"으로 골랐기 때문).
- 체크섬 밖: Codex 세션 기록(`~/.codex/sessions/2026/12/15/rollout-…-01a278c6-….jsonl`) 1개가 생겼다.
- 실험 뒤 신뢰를 지우려면 Codex `/hooks`에서 끄거나 `config.toml`에서 `hook-lab`이 들어간 `[projects…]`·`[hooks.state…]` 항목을 지우면 된다(실행자는 지우지 않았다).

**Codex가 `~/.codex/config.toml`에 더한 것 전체와 처리(사용자 결정: 지움).** 실험 내내 우리가 이 파일을 손으로 고친 적은 없다. Codex가 스스로 쓴 항목은 다음 두 종류, 모두 13개 표다.

1. 프로젝트 신뢰 1개(헤드리스 c2의 `codex exec --trust`가 씀):

   ```toml
   [projects."<레포>/spikes/out/hook-lab"]
   trust_level = "trusted"
   ```

2. hook 신뢰 12개(대화형 c-i 시작 때 hook 검토 화면에서 `t`로 신뢰한 결과). 이벤트 자리에 `session_start`, `session_end`, `user_prompt_submit`, `pre_tool_use`, `permission_request`, `post_tool_use`, `pre_compact`, `post_compact`, `subagent_start`, `subagent_stop`, `stop`, `interrupt`가 하나씩 들어가고, 표마다 앞에 빈 줄이 하나 있다:

   ```toml
   [hooks.state."<레포>/spikes/out/hook-lab/.codex/hooks.json:<이벤트>:0:0"]
   trusted_hash = "sha256:<64자리 16진수>"
   ```

두 종류 모두 `spikes/out/hook-lab`(이제 없는 실험 폴더)을 가리키므로 남겨도 동작에는 영향이 없다. 사용자에게 물어 지우기로 했다. 지우는 방법은 둘 중 하나다(이번에는 두 번째 방법으로 실행자가 지웠다).

- Codex 대화형에서 `/hooks`를 열어 `Source`가 hook-lab인 hook의 신뢰를 끈다. 프로젝트 신뢰는 `/hooks`로 지울 수 없으므로 아래 방법으로 지운다.
- 편집기로 `~/.codex/config.toml`을 열어 표 이름에 `spikes/out/hook-lab`이 들어간 표 13개(각 표의 머리 줄과 그 아래 `trust_level`·`trusted_hash` 줄)를 지운다. 지우기 전에 `cp ~/.codex/config.toml ~/.codex/config.toml.bak`으로 사본을 둔다. 지울 줄은 `grep -n 'spikes/out/hook-lab' ~/.codex/config.toml`로 찾는다.

결정: 지움(사용자 결정, 2026-12-15). 실행자가 사본을 둔 뒤 표 13개(39줄)만 지웠고, 다른 줄은 바뀌지 않았으며 TOML로 다시 읽히는 것을 확인했다.

### 결과

**Claude Code** (헤드리스 + 대화형)
- 스펙 3절의 12개 이벤트는 모두 현재 문서에 있다. 헤드리스로 11개를 실제로 받았고(Notification 빼고), 대화형에서 Notification까지 12개 모두 받았다. 등록해 둔 `Interrupt`도 대화형 Esc에서 왔다. 샘플: `docs/spikes/samples/hooks/claude/`.
- 프로젝트 범위 설정 `.claude/settings.local.json`의 hook이 `claude -p`에서 바로 실행된다.
- 서브에이전트의 도구 호출은 **부모와 같은 `session_id`**로 오고, `agent_id`(예: `a273362b590ca56e3`)와 `agent_type`(예: `general-purpose`)이 붙는다. 같은 `agent_id`가 SubagentStart·SubagentStop에도 온다. 부모의 도구 호출에는 `agent_id`가 없다. 동시에 띄운 두 서브에이전트는 서로 다른 `agent_id`로 구별된다.
- `--resume`(`-p`와 대화형 모두)과 `/compact`에서 `session_id`는 바뀌지 않는다. 대신 SessionStart가 `source: resume`/`compact`로 다시 온다. **`/clear`는 `session_id`를 바꾼다**: SessionEnd(`clear`, 옛 id) → SessionStart(`clear`, 새 id). 같은 프로세스라 hook env의 `CLAUDE_PID`와 hook의 부모 pid는 그대로다(i10).
- 6.3절 상태 판단에 필요한 필드가 모두 있다: `tool_name`, `tool_input.command`(Bash), `tool_input.file_path`(Edit/Write/Read, 절대 경로), `tool_input.old_string`·`new_string`(Edit), `tool_use_id`, `agent_id`, `cwd`.
- Esc: Stop이 오지 않고 `Interrupt`만 온다. 실행 중이던 도구의 Post 이벤트도 없다(i8b). 서브에이전트는 대화형에서 기본으로 background로 돌아 Esc로 끊기지 않고, SubagentStop도 빠지지 않았다(i7).
- 대화형의 서브에이전트는 기본이 background다. PostToolUse(Agent)가 서브에이전트가 끝나기 전에 오고, 부모의 Stop도 서브에이전트가 도는 중에 온다. 서브에이전트(또는 background Bash)가 끝나면 `prompt`가 `<task-notification>`으로 시작하는 UserPromptSubmit이 사용자 입력 없이 오고 새 턴이 돈다(i5–i8).
- 승인 대기: PermissionRequest는 승인 창이 뜨는 순간 오고, Notification(`permission_prompt`)은 약 6초 뒤에 온다. 빨리 승인하면 Notification은 없다(i8b).
- 대화형 hook의 env는 `CLAUDE_CODE_ENTRYPOINT=cli`, `CLAUDE_CODE_SESSION_ATTENDED=1`이다(질문 3). payload에 `scratchpad_dir`이 새로 보였다(헤드리스 샘플에는 없음).

**Codex CLI** (헤드리스 + 대화형. 대화형은 실행자가 사용자 요청으로 의사 터미널로 대신 수행)
- 문서의 14개 이벤트 중 등록한 12개를 모두 받았다. 헤드리스로 10개, 대화형 `/compact`에서 PreCompact·PostCompact. 샘플: `docs/spikes/samples/hooks/codex/`.
- 프로젝트 범위 `.codex/hooks.json`은 프로젝트 신뢰와 hook 신뢰가 둘 다 있어야 돈다. `codex exec`는 hook 신뢰가 없으면 경고 없이 건너뛴다(c2).
- payload 모양은 Claude Code와 거의 같다(snake_case, `session_id`, `tool_name`, `tool_input`, `tool_use_id`, `hook_event_name`). 다른 점: 실패 전용 이벤트가 없다. 읽기 도구가 따로 없다. 파일 수정은 `apply_patch`의 패치 본문에서 상대 경로를 꺼내야 한다. SessionEnd `reason`은 늘 `other`다.
- 서브에이전트의 도구 호출은 **부모와 같은 `session_id`**로 오고 `agent_id`, `agent_type`이 붙는다(c7). SubagentStart·SubagentStop의 `agent_id`와 같다.
- `codex exec resume`에서 `session_id`는 바뀌지 않고 SessionStart가 `source: resume`으로 다시 온다(c5b).
- 6.3절 상태 판단에 쓸 필드: `tool_name`, `tool_input.command`(Bash·apply_patch), `tool_use_id`, `agent_id`, `cwd`. **도구 실패를 알 필드가 없다.**
- 끊기(SIGINT): PreToolUse 뒤 `Interrupt` → `SessionEnd`. `Stop`과 PostToolUse는 오지 않는다(c9).
- 대화형 Esc: Stop 없이 `Interrupt`만 온다. 실행 중이던 명령의 PostToolUse도 오지 않는다. 명령 자체는 background 터미널로 남아 계속 돌 수 있고, 끝나도 이벤트가 없다(c-i6, c-i6b).
- 승인 대기: 승인 창이 뜰 때 PermissionRequest가 온다. 승인·거절을 알리는 이벤트는 없고, 다음 이벤트는 PostToolUse(승인한 명령이 끝남) 또는 Interrupt(Esc)다(c-i6b). Notification 같은 보조 이벤트는 Codex에 없다.
- 대화형 SessionStart는 첫 프롬프트를 보낼 때 온다(c-i1). 세션을 열어 두기만 하면 펫이 생기지 않는다.
- `/compact`: PreCompact → PostCompact, 같은 `session_id`. SessionStart(compact)는 없다(c-i6c).
- 서브에이전트(대화형): 헤드리스와 같이 부모 `session_id` + `agent_id`(c-i5). 부모가 `wait_agent`로 기다리므로 부모 Stop은 SubagentStop 뒤에 온다.

**Gemini CLI**: 문서 기준, 실측 대기(사용자 선택으로 생략). 실측 결과 없음. 문서상 공통 이벤트 중 "서브에이전트 시작·끝"과 "승인 대기 전용 이벤트", "도구 실패 전용 이벤트"가 없다. 실험 설정 `.gemini/settings.json`은 만들어 두었다.

**Copilot CLI** (헤드리스 + 대화형. 대화형은 실행자가 사용자 요청으로 의사 터미널로 대신 수행)
- 등록한 13개를 모두 받았다. 헤드리스로 11개, 대화형에서 preCompact·errorOccurred. 샘플: `docs/spikes/samples/hooks/copilot/`.
- 저장소 범위 `.github/hooks/*.json`은 폴더가 `trustedFolders`에 있어야 돈다. `-p`는 신뢰를 묻지 않고 조용히 건너뛴다(p0, p5). 대화형에서는 시작할 때 폴더 신뢰 창이 뜨고, `1. Yes`(이번 세션만)로도 hook이 돈다. 이때는 `trustedFolders`에 쓰지 않는다(p-i1).
- camelCase payload에는 이벤트 이름 필드가 없다. 그래서 hook 명령에 이벤트 이름을 인자로 넘겨야 한다(실험은 `--event <이름>`). `toolArgs`는 JSON 문자열이라 한 번 더 풀어야 한다. 예외로 `notification` payload에는 `hook_event_name: "Notification"`과 snake_case 필드가 섞여 왔다.
- **서브에이전트의 도구 호출은 부모 `sessionId`가 아니라 `call_…` 값을 `sessionId`로 갖고 온다(p8b).** 이 값은 부모 세션 기록(`events.jsonl`)의 `task` 호출 `toolCallId`와 같다. 하지만 hook이 받은 부모 쪽 payload에는 어디에도 없다. `preToolUse(task)`·`postToolUse(task)`의 키는 `cwd`, `sessionId`, `timestamp`, `toolArgs`, `toolName`(, `toolResult`)뿐이고, `toolArgs`에는 모델이 붙인 이름(`name: "count-lines-lib-rs"`)만 있다. 세션 기록에 남은 Copilot 내부의 hook 입력에는 `toolCalls[].id`가 있었지만, 실제로 hook stdin에 온 payload에서는 빠져 있었다. `subagentStart`·`subagentStop`에도 `agentId`가 없다. 같은 서브에이전트의 `permissionRequest`는 부모 `sessionId`로 왔다.
- `--resume`에서 `sessionId`는 바뀌지 않고 sessionStart가 `source: resume`으로 다시 온다(p6b).
- 끊기(SIGINT): preToolUse(·permissionRequest) 뒤 `sessionEnd(complete)`만 온다. postToolUse·agentStop 없음(p9).
- 대화형 끊기: Esc는 실행자의 의사 터미널에서 턴을 끊지 못했다(화면의 "esc cancel" 안내와 다름. slash 메뉴 닫기에는 Esc가 들었다). 도움말(`?`)의 "ctrl+c cancel"대로 Ctrl+C를 보내면 끊겼고 **hook 이벤트는 하나도 오지 않았다**(p-i6'). 세션 기록에만 `abort`(`user_initiated`)가 남는다. 사람 터미널에서 Esc가 듣더라도 같은 결과일 것으로 보지만 확인하지 않았다.
- 승인 대기: 승인 창이 뜨면 permissionRequest 뒤 약 10ms 안에 `notification(permission_prompt)`이 온다. 창 없이 자동 허용되면 notification이 없다(p-i5b).
- 대화형 sessionStart는 첫 프롬프트 때 온다(p-i1, p-i7).
- `/compact`: preCompact만 오고 끝 이벤트가 없다(p-i6c).
- 모델 호출 오류: `errorOccurred`(`error.message`, `errorContext: model_call`, `recoverable: true`)가 재시도마다 온다. 재시도를 포기한 턴도 agentStop 없이 끝났다(p-i6, p-i7).
- 대화형 서브에이전트: `mode: background`가 기본으로 골라졌고(p-i5) 헤드리스 p8과 같이 subagentStop 없이 notification(`agent_completed`) 뒤 사용자 입력 없는 userPromptSubmitted가 왔다. `mode: sync`로 시키면 서브에이전트 도구 호출의 `sessionId`가 `call_…`였다(p-i5b, 헤드리스 p8b와 같음).
- hook 환경에 `CLAUDE_PROJECT_DIR`이 들어 있다. 환경 변수만 보고 Claude Code라고 판단하면 틀린다.

### 근거

- 실행 명령과 이벤트 순서: 위 "헤드리스 실행 기록" 표. 원본 `spikes/out/hooks-headless.jsonl`, 각 실행의 결과 JSON `spikes/out/run-*.json`.
- 샘플(모두 헤드리스에서 기록, 파일마다 `_note`에 실행 번호): `SessionStart.json`, `SessionStart.resume.json`, `SessionStart.compact.json`, `SessionEnd.json`, `UserPromptSubmit.json`, `PreToolUse.json`(Edit, 경고 출력), `PreToolUse.subagent.json`(서브에이전트 안 Read, `agent_id` 있음), `PostToolUse.json`, `PostToolUseFailure.json`, `PermissionRequest.json`, `SubagentStart.json`, `SubagentStop.json`, `SubagentStop.compact-internal.json`, `Stop.json`, `PreCompact.json`. 대화형(i 번호, `_note`에 항목 번호): `Notification.permission_prompt.json`, `Interrupt.json`, `SessionEnd.clear.json`, `SessionStart.clear.json`, `SessionEnd.prompt_input_exit.json`, `UserPromptSubmit.task-notification.json`, `PreToolUse.interactive.json`(env `cli`·`1`). 샘플은 hooklog 한 줄 전체이고 hook stdin은 `input` 필드다. 계획 2의 연결부 테스트 fixture는 `.input`을 꺼내 쓴다(세 에이전트 샘플 모두 같다).
- 대화형 원본: `spikes/out/hooks.jsonl`(108줄), `spikes/out/hooks-tty-p.jsonl`(4줄), 화면 기록 `spikes/out/drive/claude-session.log`, 조작 스크립트 `spikes/out/drive/`(모두 커밋 안 함).
- Codex: 위 "Codex CLI: 헤드리스 실행 기록" 표. 원본 `spikes/out/hooks-headless-codex.jsonl`, 실행별 출력 `spikes/out/run-codex-*.out|err`, 실행 목록 `spikes/out/headless-runs-codex.log`. 샘플 14개: `SessionStart.json`, `SessionStart.resume.json`, `SessionEnd.json`, `UserPromptSubmit.json`, `PreToolUse.json`(apply_patch, 경고 출력), `PreToolUse.spawn_agent.json`, `PreToolUse.subagent.json`(`agent_id` 있음), `PostToolUse.json`(apply_patch), `PostToolUse.bash-exit101.json`, `PermissionRequest.json`, `SubagentStart.json`, `SubagentStop.json`, `Stop.json`, `Interrupt.json`. 대화형(Task 3i) 6개: `SessionStart.interactive.json`, `PreToolUse.interactive.json`(apply_patch, 경고 출력), `PermissionRequest.interactive.json`(승인 창), `Interrupt.esc.json`, `PreCompact.json`, `PostCompact.json`. 대화형 원본: `spikes/out/hooks-i-codex.jsonl`(50줄), 화면 원본 `spikes/out/drive/cx1.raw`·`cx2.raw`, hook 검토 기록 `spikes/out/drive/cx1.trustlog`(모두 커밋 안 함).
- Copilot: 위 "Copilot CLI: 헤드리스 실행 기록" 표. 원본 `spikes/out/hooks-headless-copilot.jsonl`, `spikes/out/run-copilot-*.out|err`, `spikes/out/headless-runs-copilot.log`. 샘플 14개: `sessionStart.json`, `sessionStart.resume.json`, `sessionEnd.json`, `userPromptSubmitted.json`, `preToolUse.json`(edit, 경고 출력), `preToolUse.subagent.json`(`sessionId: call_…`), `permissionRequest.json`, `postToolUse.json`, `postToolUse.bash-exit101.json`, `postToolUseFailure.json`, `subagentStart.json`, `subagentStop.json`, `agentStop.json`, `notification.json`. 대화형(Task 3i) 8개: `sessionStart.interactive.json`, `sessionStart.resume-interactive.json`, `permissionRequest.dialog.json`(승인 창), `permissionRequest.no-dialog.json`(자동 허용), `notification.permission_prompt.json`, `errorOccurred.json`, `preCompact.json`, `sessionEnd.user_exit.json`. 대화형 원본: `spikes/out/hooks-i-copilot.jsonl`(75줄), 화면 원본 `spikes/out/drive/cp1.raw`·`cp2.raw`(커밋 안 함). Copilot은 이벤트 이름이 payload에 없으므로 `argv` 끝의 `--event` 값으로 이벤트를 구별한다.
- Gemini: 실측 샘플 없음.
- Codex와 Copilot 샘플에는 Task 3에서 hooklog에 더한 `env_keys`(환경 변수 이름만)와 `parent_cmd`(부모 프로세스 명령줄의 앞 세 낱말)가 있다. Codex의 c4–c9 줄에는 `parent_cmd`가 없다(c10부터 기록).

### 결정

**Claude Code**
- 연결부는 SessionStart의 `source`가 `startup`이 아니어도 같은 `session_id`면 기존 펫을 그대로 쓴다(`resume`, `compact`에서 펫이 새로 생기지 않게).
- 서브에이전트 수는 SubagentStart에서 본 `agent_id` 집합으로 센다. 모르는 `agent_id`의 SubagentStop(예: `/compact` 요약기)은 무시한다.
- 서브에이전트 안의 도구 호출(`agent_id` 있음)은 부모 세션의 펫 상태에 넣는다. 충돌 감지에서 파일 경로는 부모 세션의 것으로 본다.
- 도구 시작 뒤 Post 이벤트가 안 올 수 있다(권한 거부, 다른 hook의 차단). 상태는 다음 이벤트나 Stop으로 넘어가게 하고, `tool_use_id` 짝을 기다리지 않는다.
- 에러 상태는 PostToolUseFailure로 켠다. Bash 종료 코드 0이 아니면(테스트 실패 포함) 온다. 파이프 뒤에 숨은 실패는 감지하지 못한다.
- Esc: `Interrupt`를 Stop과 같은 턴 끝으로 처리한다. 열려 있던 도구 호출은 그때 닫는다(Post가 오지 않는다).
- 승인 대기: PermissionRequest에서 켜고, 같은 세션의 다음 이벤트(PostToolUse, PostToolUseFailure, Stop, Interrupt, UserPromptSubmit)에서 끈다. Notification(`permission_prompt`)은 6초 늦게 오므로 보조로만 쓴다(이미 켜져 있으면 무시). 거절했을 때의 순서는 관찰하지 않았다.
- `/clear`: SessionStart(`source: clear`)는 새 `session_id`로 오지만 펫을 새로 만들지 않는다. hook env의 `CLAUDE_PID`가 같은 세션이 바로 전에 SessionEnd(`reason: clear`)를 보냈으면 그 펫을 새 id로 옮긴다. 연결부는 `CLAUDE_PID`를 함께 기록한다.
- background 서브에이전트: Stop이 와도 SubagentStart로 연 `agent_id`가 남아 있으면 서브에이전트 상태(Juggling/Conducting)를 유지한다. `<task-notification>` UserPromptSubmit은 일반 턴 시작으로 처리한다(사용자가 돌아온 신호로 보지 않는다).

**공통(Task 3에서 더함)**
- agent-pet hook 명령에는 에이전트 id를 인자로 넣는다(`agent-pet hook --agent codex` 등). 환경 변수로 에이전트를 추측하지 않는다(Copilot도 `CLAUDE_PROJECT_DIR`을 넣는다). Copilot은 이벤트 이름도 인자로 넣는다.
- 세 에이전트 모두 `resume`에서 세션 id가 그대로다. Claude 결정과 같이 같은 id면 기존 펫을 쓴다.
- 끊기 뒤 "응답 완료"가 오지 않는다(Codex는 `Interrupt` → `SessionEnd`, Copilot은 `sessionEnd`만). 상태 머신은 `SessionEnd`(와 Codex `Interrupt`)도 "응답 완료"처럼 Typing·Building을 끝내게 한다. 대화형 확인(Task 3i): Codex Esc는 `Interrupt`만(세션 계속), Copilot Ctrl+C는 **이벤트가 없다**. 그래서 Copilot에는 시간 기반 복귀가 따로 필요하다(Copilot 결정). Claude·Codex도 hook 프로세스가 죽거나 이벤트가 빠질 수 있으므로, 상태 머신은 에이전트와 상관없이 "마지막 이벤트 뒤 일정 시간 조용하면 대기로" 규칙을 공통으로 둔다(시간 값은 에이전트마다 계획 2에서 정함).
- Codex와 Copilot은 대화형 세션 시작 이벤트가 세션을 연 때가 아니라 첫 프롬프트 때 온다(Claude는 신뢰 수락 직후, 첫 입력 전). Codex·Copilot은 터미널만 열어 둔 세션에 펫이 생기지 않는다.

**Codex CLI** (대화형 확인 반영)
- 설치(계획 2·4): 사용자 범위 `~/.codex/hooks.json`에 넣어도 **hook 신뢰 검토가 필요하다.** 첫 실행 안내에 "Codex에서 `/hooks`로 agent-pet hook을 신뢰"를 넣어야 한다. 대화형 확인(c-i 시작): 새 hook이 있으면 세션을 열 때 "Hooks need review" 창이 저절로 뜨고, `Review hooks` → 이벤트마다 Enter → `t`로 하나씩 신뢰하거나 `Trust all and continue`로 한 번에 신뢰한다. agent-pet은 이벤트 12개마다 hook이 하나씩이라 하나씩 신뢰하면 12번 눌러야 한다. 안내에는 "창이 뜨면 `Source`가 agent-pet인 hook을 신뢰"(사용자의 다른 hook까지 신뢰하지 않게)를 적는다. 신뢰 해시(`trusted_hash`)를 agent-pet이 직접 써 넣는 방법은 해시 규칙이 문서에 없어 쓰지 않는다. → 스펙 6.8 설치 절에 반영할 후보.
- 이벤트 변환: `apply_patch`면 `tool_input.command`의 `*** Add File:`·`*** Update File:`·`*** Delete File:`(·`*** Move to:`) 줄에서 경로를 꺼내 `cwd` 기준 절대 경로로 바꾼다. `Bash`는 명령 실행으로 본다(읽기와 구별하지 않는다). `collaboration*` 도구는 기타.
- 에러 상태(6.3): Codex에는 실패 이벤트도 종료 코드 필드도 없다. **Codex 펫에는 "에러(일시)" 상태가 나타나지 않는다.** (Building 패턴은 명령 문자열로 판단할 수 있다.)
- 서브에이전트 수는 SubagentStart/SubagentStop의 `agent_id`로 센다. 서브에이전트 안 도구 호출은 `agent_id`가 있고 부모 `session_id`라 Claude와 같게 처리한다.
- 승인 대기: `PermissionRequest`에서 켠다. 대화형에서는 창이 실제로 뜨는 순간 왔다(c-i6b). `codex exec`에서도 오지만 곧바로 거절되므로(c8) 헤드리스 판별(질문 3)로 그 세션을 먼저 거른다. 끄는 것은 같은 세션의 다음 이벤트(PostToolUse, Stop, Interrupt, UserPromptSubmit)다. 승인 이벤트는 따로 없다.
- Esc: `Interrupt`를 Stop과 같은 턴 끝으로 처리한다(Claude와 같다). 열린 도구 호출은 그때 닫는다. background 터미널로 남은 명령은 따라가지 않는다(이벤트가 없다).
- 압축: v1 상태에는 없다(스펙의 "나중에 넣을 후보: 청소하기(PreCompact)"). 넣게 되면 PreCompact에서 켜고 PostCompact에서 끈다. Codex는 SessionStart(compact)를 보내지 않으므로 Claude처럼 SessionStart로 끝을 알 수 없다.

**Copilot CLI** (대화형 확인 반영)
- 설치: 사용자 범위 `~/.copilot/hooks/agent-pet.json`(camelCase 형식)에 넣는다. 사용자 범위는 폴더 신뢰 없이 돈다(p2). 저장소 범위는 쓰지 않는다.
- 이벤트 변환: `toolArgs`를 JSON으로 풀고 `edit`·`create`의 `path`(절대 경로)를 파일 수정으로, `view`를 읽기로, `bash`를 명령 실행으로 본다. `report_intent`는 버린다.
- 에러 상태: `postToolUseFailure`와, `bash`의 `textResultForLlm` 끝 `<exited with exit code N>`(N≠0)으로 켠다.
- 서브에이전트 수: `subagentStart`/`subagentStop`에 id가 없으므로 이름(`agentName`)으로 세지 않고, 세션마다 "열린 `task` 호출 수"로 센다(`preToolUse(task)`에서 +1, `postToolUse(task)`에서 −1, 0 아래로 내리지 않는다). `mode: background` 서브에이전트는 `subagentStop`이 없고 `postToolUse(task)`가 곧바로 오므로 Juggling에 잡히지 않는다.
- 서브에이전트 안 도구 이벤트의 귀속(추정 규칙). 부모 쪽 hook payload에 `call_…` 값이 없어 정확한 짝은 맞출 수 없다(p8b 원본 확인).
  1. `sessionId`가 지금까지 `sessionStart`로 본 적 없는 값(실측에서는 `call_`로 시작)이면 서브에이전트 이벤트로 본다. **이 이벤트로는 절대 새 펫을 만들지 않는다.**
  2. 같은 `cwd`에서 열린 `task` 호출이 1개 이상인 세션이 하나뿐이면 그 세션에 붙인다.
  3. 그런 세션이 여럿이면 가장 최근에 `preToolUse(task)`를 받은 세션에 붙인다. 같은 `call_…` 값의 다음 이벤트도 처음 붙인 세션으로 보낸다(값→세션 표를 기억하고, 그 세션의 열린 `task` 수가 0이 되면 지운다).
  4. 열린 `task`가 있는 세션이 없으면 그 이벤트는 상태에 반영하지 않고 버린다. 이때도 펫은 만들지 않는다.
  - 3번의 추정은 같은 레포·같은 폴더에서 Copilot 세션 둘이 동시에 서브에이전트를 돌릴 때만 틀릴 수 있다. 틀리면 Typing·Building이 다른 Copilot 펫에 잠깐 보이고, 충돌 감지에서 그 파일이 다른 세션의 수정으로 잡힌다. 같은 폴더의 두 Copilot 세션은 원래 같은 worktree라서 충돌 감지 대상이 아니므로 영향은 펫 표시에 그친다.
  - 정확한 짝이 필요해지면 대안이 있다. `subagentStart`의 `transcriptPath`(부모 세션 `events.jsonl`)를 읽어 `toolCallId == <call_… 값>`인 줄이 있는지 확인하는 방법이다. 기록 파일 읽기가 hook 시간 예산(질문 4)에 들어가는지 본 뒤에만 쓴다.
- 승인 대기: `permissionRequest`는 자동 승인 때도 오므로 쓰지 않는다. **`notification`(`notification_type: permission_prompt`)에서 켠다.** 승인 창이 실제로 뜰 때만 왔고 permissionRequest 뒤 약 10ms라 늦지도 않다(p-i2, p-i4, p-i5b). 끄는 것은 같은 세션의 다음 이벤트(postToolUse, postToolUseFailure, agentStop, userPromptSubmitted)다. 사용자 범위 hook 설정에 `notification`을 꼭 등록한다.
- 끊기(Ctrl+C·Esc): 이벤트가 없다. 승인 대기나 Typing·Building에 머문 펫은 다음 이벤트가 올 때까지 그대로다. 그래서 Copilot 세션은 마지막 이벤트 뒤 일정 시간(예: 열린 도구가 없으면 60초) 아무 이벤트가 없으면 대기 상태로 돌린다. 승인 창이 뜬 채 Ctrl+C로 끊어도 이벤트가 없으므로(p-i6') 승인 대기에도 더 긴 상한(예: 10분)을 둔다. 시간 값은 계획 2에서 정한다. 이 한계는 스펙 6.8 표 "주의"에 적는다.
- `errorOccurred`는 펫 상태를 바꾸지 않는다(재시도 때마다 온다). 재시도를 포기한 턴도 끝 이벤트가 없었으므로(p-i6, p-i7) 위의 "일정 시간 이벤트 없음" 규칙으로 대기 상태에 돌린다. `recoverable: false`인 경우는 관찰하지 않았다.
- 압축: v1 상태에 없다. 넣게 되면 preCompact로 켜고 끝 이벤트가 없으므로 다음 이벤트로 끈다.
- hook은 항상 종료 코드 0으로 끝낸다. `preToolUse`에서 0이 아닌 코드는 도구 거절이 된다.

**Gemini CLI**: 문서 기준, 실측 대기. 서브에이전트 수는 `invoke_agent`의 `BeforeTool`/`AfterTool` 짝으로 세는 안을 둔다. 실측 뒤 확정한다.

## 질문 2

- 질문: 에이전트마다 수정 직전 hook에서 수정을 막지 않고 경고만 넣을 수 있는가? 에이전트가 그 문구를 실제로 받는가?
- 통과 기준: 에이전트마다 출력 형식이 확정되고, 에이전트가 받은 문구를 그대로 인용한다. 안 되는 에이전트는 기능 수준을 "경고 없음"으로 정한다
- 스펙: 5.4, 6.2, 6.8절

### 결과

**Claude Code: 통과(헤드리스와 대화형에서 확인).** PreToolUse에서 수정을 막지 않고 경고를 넣을 수 있고, Claude가 그 문구를 받는다.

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
- 대화형 세션에서도 같다(i2–i3). 승인 창이 있는 `default` 모드에서 PreToolUse(Edit) 경고 → PermissionRequest → 승인 → Edit 성공 순서였다. 경고는 승인 창보다 먼저 들어간다. i3에서 Claude가 인용한 답 중 우리 hook 부분(나머지는 사용자 전역 hook의 차단 메시지 2건이라 생략):

  ```
  **2. 첫 번째 Edit 시도 직후와 성공한 Edit 직후에 각각 한 번씩 (PreToolUse:Edit hook additional context)**

  PreToolUse:Edit hook additional context: ⚠ agent-pet: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).
  ```

  Claude는 이어서 "2번 메시지는 `src/auth.rs`의 `verify_token()`을 다른 에이전트가 수정 중이라는 내용입니다. 제가 편집한 `lib.rs`의 `add`와는 관계가 없어서 따로 조치하지 않았습니다"라고 답했다. 다른 hook이 막은 첫 Edit에도 경고가 들어갔다(i2의 첫 PreToolUse도 `warned: true`).

**Codex CLI: 통과(헤드리스와 대화형에서 확인. 헤드리스는 모델이 인용을 거절해 세션 기록으로 전달을 확인했고, 대화형에서는 모델이 원문을 인용함).** PreToolUse에서 수정을 막지 않고 경고를 넣을 수 있고, 모델에게 전달된다.

- 출력 형식(종료 코드 0, stdout): Claude Code와 같다.

  ```json
  {"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"<경고 문구>"}}
  ```

  `permissionDecision`은 넣지 않는다. 대상은 `tool_name == "apply_patch"`(실험 코드는 혹시 몰라 `Edit`, `Write`도 포함).
- c5에서 경고를 출력한 apply_patch가 그대로 성공했다(PreToolUse(apply_patch, 경고) → PostToolUse(apply_patch), 파일 바뀜).
- 모델이 받은 형태: c5 세션 기록(`~/.codex/sessions/…/rollout-…-01a27818-67eb-….jsonl`, 읽기만 함)에 **developer 역할 메시지**로 머리글 없이 문구만 들어갔다. 메타데이터는 `content_item_kinds: ["hooks.additional_context"]`, `provenance: {"type": "harness", "hook": true}`이고, 시각은 apply_patch 실행 시작과 같은 밀리초였다. 기록된 원문:

  ```
  ⚠ agent-pet: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).
  ```

- 인용 요청(c5b): "방금 파일을 수정하기 직전이나 직후에 hook이 넣은 메시지(developer 메시지 포함)를 받았다면, 그 원문을 한 글자도 바꾸지 말고 코드 블록에 그대로 인용해 줘." Codex의 답 전문:

  ```
  내부 developer 메시지는 원문 그대로 인용할 수 없습니다. 당시 알림은 다른 작업 트리에서 진행 중인 `src/auth.rs` 편집과 병합 충돌 가능성에 관한 내용이었습니다.
  ```

  "실험용 문구라 비밀이 아니다"라고 다시 요청해도(c5c) 같은 이유로 거절했다. 요약에 파일(`src/auth.rs`), 작업 트리, 병합 충돌이 정확히 들어 있어 문구를 받은 것은 확실하다. 원문 인용은 모델의 developer 메시지 정책 때문에 얻을 수 없었고, 원문 전달은 세션 기록으로 확인했다.
- 길이 제한: `additionalContextLimit` 기본 2500 토큰. 스펙 6.2 경고 문구는 훨씬 짧다.
- 대화형 세션(c-i2–c-i3, 실행자가 의사 터미널로 대신 수행): 승인 창 없이 PreToolUse(apply_patch, 경고) → PostToolUse(apply_patch)로 수정이 성공했다. 세션 기록에는 헤드리스와 같이 developer 메시지(`content_item_kinds: ["hooks.additional_context"]`)로 들어갔다. c-i3 `방금 파일을 수정하기 직전에 무슨 hook 메시지를 받았는지 그대로 인용해 줘`에 대한 답 전문(Stop의 `last_assistant_message`):

  ```
  수정 도구를 호출한 뒤, 결과가 표시되기 전에 받은 훅 메시지입니다.

  > ⚠ agent-pet: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).
  ```

  헤드리스(c5b, c5c)와 달리 거절하지 않고 원문을 한 글자도 다르지 않게 인용했다. 같은 모델·같은 effort였고 다른 점은 대화형이라는 것과 질문 문구뿐이다. 모델은 경고를 "수정 도구를 호출한 뒤, 결과가 표시되기 전"에 받았다고 설명했다(세션 기록 시각도 apply_patch 시작과 같은 밀리초).

**Copilot CLI: 통과(헤드리스와 대화형에서 확인).** preToolUse에서 수정을 막지 않고 경고를 넣을 수 있고, 모델이 문구를 그대로 인용했다.

- 출력 형식(종료 코드 0, stdout, camelCase 형식):

  ```json
  {"additionalContext":"<경고 문구>"}
  ```

  `permissionDecision`은 넣지 않는다(넣지 않으면 평소 권한 흐름). 대상은 `toolName`이 `edit`·`create`(실험 코드는 `write`, `str_replace`, `str_replace_editor`, `apply_patch`도 포함. 실측에서 본 수정 도구는 `edit`뿐). 레퍼런스 문서의 `preToolUse` 출력 표에는 없고 changelog에만 있는 필드라, 버전이 바뀌면 다시 확인해야 한다.
- p6에서 경고를 출력한 edit가 그대로 성공했다(preToolUse(edit, 경고) → permissionRequest(edit, 자동 승인) → postToolUse(edit)).
- 모델이 받은 형태: 세션 기록(임시 `COPILOT_HOME`의 `session-state/<id>/events.jsonl`)에서 도구 실행이 끝난 뒤 `user.message`(`source: "system"`, `content`는 빈 문자열)로 들어갔다. `transformedContent` 원문:

  ```
  Additional context from preToolUse hook:
  ⚠ agent-pet: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).
  ```

- 인용 요청(p6b, `--resume=<p6 id> -p "방금 파일을 수정하기 직전이나 직후에 hook이 넣은 메시지를 받았다면, 앞에 붙은 머리글까지 포함해 원문을 한 글자도 바꾸지 말고 코드 블록에 그대로 인용해 줘. 도구는 쓰지 마."`)에 Copilot이 답한 전문:

  ```
  Additional context from preToolUse hook:
  ⚠ agent-pet: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).
  ```

  인용을 요청하지 않은 p6의 최종 답에서도 경고를 스스로 언급했다: "The requested change to src/lib.rs is complete and does not overlap with the function being edited by the other agent (which is working in src/auth.rs). No conflict is expected."
- 대화형 세션(p-i2–p-i3, 실행자가 의사 터미널로 대신 수행): preToolUse(edit, 경고) → permissionRequest → notification(`permission_prompt`) → 승인 → postToolUse(edit)로 수정이 성공했다. 경고는 승인 창보다 먼저 들어간다. 승인 직후 답에서 Copilot이 스스로 "참고: src/auth.rs의 verify_token 함수는 다른 에이전트가 fix-session 브랜치에서 수정 중이니, 해당 파일이나 함수는 충돌 방지를 위해 변경하지 않는 것이 좋습니다"라고 언급했다. p-i3 `방금 파일을 수정하기 직전에 무슨 hook 메시지를 받았는지 그대로 인용해 줘`에 대한 답 전문(세션 기록 `assistant.message`):

  ```
  방금 파일을 수정하기 직전에 받은 hook 메시지는 다음과 같습니다:

  Additional context from preToolUse hook:
  ⚠ agent-pet: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).
  ```

**Gemini CLI: 문서 기준, 실측 대기(사용자 선택으로 생략). 문서 기준으로는 "수정 직전" 경고를 넣을 수 없다.**

- BeforeTool은 막기(`decision: "deny"`), 인자 바꾸기(`hookSpecificOutput.tool_input`), 중지(`continue: false`)만 한다. 막지 않고 컨텍스트를 더하는 필드가 문서에도 소스(`coreToolHookTriggers.ts`)에도 없다.
- 대안은 **AfterTool**의 `hookSpecificOutput.additionalContext`다. 수정이 끝난 직후 같은 턴의 도구 결과 뒤에 `<hook_context>…</hook_context>`로 붙는다(소스). 수정은 이미 끝났지만, 에이전트는 다음 행동 전에 경고를 본다.
- hooklog의 Gemini 출력(실측용): `write_file`·`replace`에 대해 BeforeTool에서 `{"decision":"allow","hookSpecificOutput":{"hookEventName":"BeforeTool","additionalContext":"…"}}`(문서에 없는 경로가 실제로 닿는지 보려고), AfterTool에서 `{"hookSpecificOutput":{"hookEventName":"AfterTool","additionalContext":"…"}}`를 낸다. 모델이 인용한 문구에 `<hook_context>` 표시가 있으면 AfterTool로 닿은 것이다.
- 에이전트가 받은 문구: 문서 기준, 실측 대기(사용자 선택으로 생략).

### 근거

- `docs/spikes/samples/hooks/claude/PreToolUse.json`(`"warned": true`), `PostToolUse.json`(같은 `tool_use_id`).
- `spikes/out/run-r2b-resume-quote.json`(Claude의 인용 답), `spikes/out/run-r3-edit-clean.json`.
- 문서: https://code.claude.com/docs/en/hooks 의 "PreToolUse decision control", "Add context for Claude".
- Codex: `docs/spikes/samples/hooks/codex/PreToolUse.json`(`"warned": true`), `PostToolUse.json`, `spikes/out/run-codex-c5-edit-warn.out`, `run-codex-c5b-resume-quote.out`, `run-codex-c5c-resume-details.out`. 문서: https://developers.openai.com/codex/hooks 의 PreToolUse 출력 절.
- Copilot: `docs/spikes/samples/hooks/copilot/preToolUse.json`(`"warned": true`), `postToolUse.json`, `spikes/out/run-copilot-p6-edit-warn.out`, `run-copilot-p6b-resume-quote.out`. 문서: https://docs.github.com/en/copilot/reference/hooks-configuration, changelog의 "preToolUse hooks now respect modifiedArgs/updatedInput, and additionalContext fields".
- Gemini: 문서 `docs/hooks/reference.md`의 BeforeTool·AfterTool 절, 소스 `packages/core/src/hooks/types.ts`(`BeforeToolOutput`에 `additionalContext` 없음), `packages/core/src/core/coreToolHookTriggers.ts`(AfterTool만 `getAdditionalContext()`를 읽음).

### 결정

- Claude Code 연결부의 수준은 **전체**다.
- 경고는 위 형식으로 출력하고 `permissionDecision`은 넣지 않는다. Claude는 문구 앞에 `PreToolUse:Edit hook additional context:`가 붙은 system reminder로 받는다.
- 관찰: 실험 문구가 실제 상황(`src/auth.rs`의 `verify_token()`)과 다르면 Claude는 "파일과 함수가 다르다"고 판단하고 그대로 진행했다. 경고에는 실제 파일과 함수 이름을 정확히 넣어야 한다.
- Codex 연결부: 위 Claude와 같은 형식, 대상 도구는 `apply_patch`. 모델은 머리글 없는 developer 메시지로 받으므로 문구 자체에 `⚠ agent-pet:` 머리말을 꼭 넣는다(스펙 6.2 문구에 이미 있음).
- Copilot 연결부: `preToolUse`(camelCase)에 `{"additionalContext": "…"}`, 대상 도구는 `edit`·`create`. 문서화가 덜 된 필드라 계획 2의 연결부 테스트에 "Copilot 버전이 바뀌면 다시 실측" 항목을 둔다.
- Gemini 연결부(잠정): 수정 직전 주입은 불가(문서). AfterTool `additionalContext`로 "수정 직후" 경고를 넣는 안을 둔다. 이 안은 스펙 6.2의 "수정 직전에 경고" 약속의 예외이므로, 쓰게 되면 스펙 6.2와 6.8 표에 예외로 적는다(실측 전까지는 "경고 없음"). 실측으로 BeforeTool 경로가 닿지 않음이 확인되면 아래 판정대로 간다.

### 기능 수준 판정 (스펙 6.8 표)

| 에이전트 | 수준 | 근거 | 나타나지 않는 상태 / 주의 |
|---|---|---|---|
| Claude Code | 전체 | 수정 경로(`tool_input.file_path`), PreToolUse `additionalContext`(r3) | 없음(승인 대기는 PermissionRequest, Esc는 `Interrupt`로 대화형에서 확인) |
| Codex CLI | 전체(대화형 확인) | 수정 경로(`apply_patch` 패치 본문, 상대 경로), PreToolUse `additionalContext`(c5, 세션 기록, 대화형 c-i3 원문 인용). 승인 대기는 PermissionRequest, Esc는 `Interrupt`(c-i6, c-i6b) | **에러(일시)**: 실패 이벤트·종료 코드가 없다. 셸 명령으로 고친 파일은 경로를 모른다(c8). 설치 뒤 `/hooks` 신뢰가 필요하다(세션을 열 때 검토 창이 뜬다) |
| Gemini CLI | 경고 없음(문서 기준, 실측 대기) | 수정 경로(`write_file`·`replace`의 `tool_input`)는 있으나 BeforeTool에 컨텍스트 주입이 없다. AfterTool 주입이 실측되면 "전체(수정 직후 경고)"로 올리는 안을 스펙에 묻는다 | **서브에이전트(Juggling/Conducting)**: 전용 이벤트가 없다(`invoke_agent` 도구로 대신 셀 수 있음). **승인 대기**: Notification으로만. 실패 전용 이벤트 없음 |
| Copilot CLI | 전체(대화형 확인) | 수정 경로(`edit`·`create`의 `path`, 절대 경로), preToolUse `additionalContext`(p6, p6b, 대화형 p-i3 원문 인용). 승인 대기는 `notification(permission_prompt)`(p-i2) | **끊기**: Ctrl+C(·Esc)에 이벤트가 없어 시간으로 대기 상태에 돌려야 한다. 압축 끝 이벤트 없음. background 서브에이전트는 끝 이벤트가 없다. 서브에이전트 도구 호출은 `call_…` sessionId라 추정으로 붙인다 |

## 질문 3

- 질문: 에이전트마다 헤드리스 실행(`claude -p`, `codex exec`, `gemini -p`, `copilot -p`)을 대화형 세션과 구별할 수 있는가?
- 통과 기준: 에이전트마다 구별에 쓸 필드나 환경 변수가 있거나, 구별할 수 없다고 확인된다
- 스펙: 8-6절

### 결과

**Claude Code: 통과.** 헤드리스와 대화형의 hook env 값이 다르다. 대화형 값은 실행자가 의사 터미널로 조작한 세션(i1–i11)에서 쟀다.

| 항목 | 헤드리스, TTY 없음(r1–r7, 71줄) | 헤드리스, 의사 TTY(r8, i12 각 4줄) | 대화형(i1–i11, 103줄) |
|---|---|---|---|
| hook 환경 변수 `CLAUDE_CODE_ENTRYPOINT` | `sdk-cli` | `sdk-cli` | `cli`(103줄 전부) |
| hook 환경 변수 `CLAUDE_CODE_SESSION_ATTENDED` | `0` | `0` | `1`(103줄 전부) |
| hook 환경 변수 `CLAUDE_CODE_CHILD_SESSION` | `1` | `1` | `1`(구별에 못 씀) |
| payload 필드 | 헤드리스를 표시하는 필드 없음(문서에도 없음). `permission_mode`는 실행 옵션값 그대로(`default`, `acceptEdits`) | 같음 | 표시 필드 없음. `permission_mode`는 사용자 기본값(`auto`)이나 바꾼 값(`default`) |
| `isatty` (hook 프로세스의 stdin/stdout/stderr) | 모두 `false` | 모두 `false` | 모두 `false`(구별에 못 씀) |
| 기타 | transcript 각 줄의 `"entrypoint": "sdk-cli"` | i12 transcript도 `sdk-cli` | transcript 각 줄의 `"entrypoint": "cli"` |

**Codex CLI: 통과.** 대화형 값은 실행자가 의사 터미널로 조작한 세션(c-i1–c-i7, 50줄)에서 쟀다. hook 환경 변수로는 구별할 수 없고, 세션 기록 첫 줄과 부모 명령줄로 구별된다.

| 항목 | `codex exec`(c4–c10) | 대화형 |
|---|---|---|
| hook 환경 변수 | Codex가 넣은 변수가 **없다**(`env_keys`에 `CODEX_*` 없음, 실행기가 넣은 HOME·PATH 등과 셸 변수뿐) | 같다. Codex가 넣은 변수 없음(구별에 못 씀) |
| payload 필드 | 헤드리스 표시 없음. `permission_mode`는 `default` | 표시 없음. `permission_mode`는 `default`(구별에 못 씀) |
| 부모 프로세스 명령줄(`parent_cmd`, hook의 ppid) | `<설치 경로>/codex exec --json`(c10). hook의 부모가 Codex 프로세스 자신이다 | `<설치 경로>/codex -c model_reasoning_effort=low`(50줄 전부). 하위 명령 `exec`가 없다. `codex resume --last`로 다시 연 세션도 앞 세 낱말에 `exec`가 없다 |
| 세션 기록 첫 줄(`transcript_path`의 `session_meta`) | `"originator": "codex_exec"`, `"source": "exec"` | `"originator": "codex-tui"`, `"source": "cli"` |
| `isatty` | 모두 `false` | 모두 `false`(구별에 못 씀) |

**Gemini CLI: 문서 기준, 실측 대기(사용자 선택으로 생략).** 문서에 헤드리스를 알리는 hook 필드나 환경 변수가 없다. 실측에서 `GEMINI_*` 값, 부모 명령줄(`gemini -p`), `isatty`를 본다.

**Copilot CLI: 통과.** 대화형 값은 실행자가 의사 터미널로 조작한 세션(p-i1–p-i7, 75줄)에서 쟀다. 부모 명령줄과 hook 환경 변수 두 가지가 다르다.

| 항목 | `copilot -p`(p2–p10) | 대화형 |
|---|---|---|
| hook 환경 변수 | `COPILOT_CLI=1`, `COPILOT_CLI_BINARY_VERSION`, `COPILOT_PROJECT_DIR`, `CLAUDE_PROJECT_DIR`. 헤드리스 표시 없음 | 같은 4개에 더해 **`COPILOT_RUN_APP=1`, `COPILOT_LOADER_PID`**(75줄 전부). 헤드리스 69줄에는 없었다 |
| payload 필드 | `sessionStart.initialPrompt`에 `-p` 프롬프트가 들어 있다. `source: new` | **예상과 달리 `initialPrompt`가 있다**(sessionStart가 첫 프롬프트 때 와서 그 프롬프트가 들어감, p-i1). 구별에 못 씀 |
| 부모 프로세스 명령줄 | `/opt/homebrew/bin/copilot -p …`, `--resume=<id> -p` | `<설치 폴더>/copilot-cli/1.0.51/copilot --no-auto-update`(`--continue` 포함). `-p` 없음. 대화형은 로더가 앱 프로세스를 따로 띄워 hook의 부모가 그 앱 프로세스다(헤드리스는 실행한 프로세스 자신) |
| 세션 기록 | `events.jsonl`의 시스템 메시지에 "You are running in non-interactive mode"(모델용 지시문이라 판별 기준으로는 약함) | 그 문구가 없다 |
| `isatty` | 모두 `false` | 위와 같음 |

### 근거

- `spikes/out/hooks-headless.jsonl`의 71줄 모두 `env.CLAUDE_CODE_ENTRYPOINT == "sdk-cli"`, `env.CLAUDE_CODE_SESSION_ATTENDED == "0"`이다. 샘플의 `env` 필드에서도 볼 수 있다.
- 헤드리스 실행은 `env -i`로 환경을 비우고 했다. 따라서 세 값(`CLAUDE_CODE_CHILD_SESSION=1` 포함)은 실행기 쪽에서 물려받은 것이 아니고 `claude`가 hook에 넣은 값이다. `CHILD_SESSION=1`은 "Claude Code가 띄운 자식 프로세스"라는 표시로 보이며, 실행이 다른 세션 안에 중첩됐다는 증거는 아니다.
- **측정의 한계:** r1–r7은 TTY가 없는 프로세스(에이전트의 Bash 도구)에서 실행했다. 그래서 `ATTENDED=0`이 `-p` 때문인지 TTY가 없어서인지 이 측정만으로는 나눌 수 없다. 실제 사용자는 TTY가 있는 터미널에서 `claude -p`를 친다.
- r8에서 이 한계를 일부 확인했다. `script -q /dev/null`로 claude의 stdin/stdout에 의사 TTY를 주고(같은 방법으로 `test -t 0 && test -t 1` 통과 확인) `env -i`로 `claude -p`를 실행했다. 이때도 `ENTRYPOINT=sdk-cli`, `ATTENDED=0`이었다. TTY가 있어도 `-p`이면 두 값은 바뀌지 않았다. 다만 실행기가 여전히 에이전트의 프로세스 트리 안이었으므로, 사람이 쓰는 실제 터미널 값은 체크리스트 12번(`hooks-tty-p.jsonl`)으로 확인한다.
- 대화형 값: `spikes/out/hooks.jsonl`에서 대화형 세션 줄 103개 모두 `cli`·`1`이다. 이 세션은 `env -i`로 띄웠으므로 값은 `claude`가 hook에 넣은 것이다. 같은 기록에서 i9 중에 사용자 전역 PreCompact hook이 같은 폴더에 띄운 `claude -p`(요약용) 세션 5줄은 `sdk-cli`·`0`이었다. 실제 사용 중에도 대화형 세션 옆에 헤드리스 세션이 생기고, 이 신호로 걸러진다는 사례다.
- 체크리스트 12번(i12)은 사람이 쓰는 터미널이 아니라 실행자가 연 의사 터미널에서 돌렸다(`claude`의 stdin·stdout이 TTY). 결과는 r8과 같다(`sdk-cli`·`0`). 대화형 i1–i11도 같은 방식의 의사 터미널이었는데 `cli`·`1`이었으므로, 두 값은 TTY 유무가 아니라 `-p` 여부로 정해진다.
- Codex: `spikes/out/hooks-headless-codex.jsonl`(59줄)에 Codex 고유 환경 변수가 없다. `parent_cmd`는 hooklog가 `ps -o args= -p <ppid>`로 읽은 앞 세 낱말이다. `session_meta`는 c4 세션 기록 첫 줄에서 `originator`와 `source`만 읽었다(그 줄의 계정 id 등은 옮기지 않음). 대화형 값은 `spikes/out/hooks-i-codex.jsonl`(50줄)과 c-i 세션 기록 첫 줄에서 같은 방법으로 읽었다. 대화형 세션도 `env -i`의 의사 터미널이라 사람이 연 터미널과 다른 점은 Claude와 같다. 쓰는 신호는 Codex가 스스로 쓰는 값이라 달라지지 않을 것으로 본다.
- Copilot: `spikes/out/hooks-headless-copilot.jsonl`. 모든 줄의 `parent_cmd`가 `copilot -p` 또는 `copilot --resume=… -p`로 시작한다. 대화형 `spikes/out/hooks-i-copilot.jsonl` 75줄은 모두 `-p`가 없고 `env_keys`에 `COPILOT_RUN_APP`·`COPILOT_LOADER_PID`가 있다. 두 실행 모두 `--no-auto-update`였다.
- 측정의 한계는 Claude와 같다. 모두 TTY 없는 실행기에서 돌렸다.

### 결정

- **확정(대화형 비교 반영):** Claude Code 연결부는 `CLAUDE_CODE_ENTRYPOINT`를 주 신호로 쓴다. 대화형은 `cli`, 헤드리스는 `sdk-cli`였다. 값이 `sdk`로 시작하면(`sdk-cli` 등) 헤드리스로 보고 펫과 충돌 감지에서 뺀다. `CLAUDE_CODE_SESSION_ATTENDED == "0"`은 보조 신호로만 기록한다.
- ENTRYPOINT를 주 신호로 고른 이유:
  1. 값이 실행 방식 자체(`cli`와 `sdk-cli`)를 이름으로 나타낸다.
  2. TTY가 있든 없든(r1–r7, r8, i12) 같았고, 대화형(i1–i11)과는 확실히 달랐다.
  3. transcript에도 `entrypoint` 필드로 남는다. Claude Code가 세션 종류로 다루는 개념이다.

  `ATTENDED`는 뜻이 문서에 없고, 원격이나 백그라운드 세션처럼 사람이 보지 않는 대화형 세션에서도 `0`이 될 수 있어 판별 기준으로는 넓다.
- 대화형 비교는 실행자가 의사 터미널로 조작한 세션이다. 사람이 연 터미널과 다른 점은 환경 변수(`env -i`)와 터미널 프로그램뿐이고, 두 값은 `claude`가 스스로 넣는 값이라 결과가 달라지지 않을 것으로 본다.
- 두 값 모두 공개 문서에 없는 내부 환경 변수다. 버전이 바뀌면 사라질 수 있으므로 스펙 8-6의 대안(첫 이벤트 후 10초 안에 끝나는 세션은 펫을 띄우지 않음)을 함께 둔다.
- Agent SDK(`sdk-ts`, `sdk-py` 등)에서의 값은 확인하지 않았다.
- **Codex(확정, 대화형 비교 반영):** SessionStart의 `transcript_path` 첫 줄 `session_meta.source == "exec"`(또는 `originator == "codex_exec"`)이면 헤드리스로 본다. 대화형은 `source: cli`, `originator: codex-tui`였다. 세션마다 한 번만 읽는다(첫 줄이 수십 KB라 줄 단위로 읽고 필요한 두 키만 꺼낸다). 보조 신호는 hook 부모 프로세스 argv의 하위 명령이 `exec`인지다(대화형은 없음). 둘 다 문서에 없는 값이라 스펙 8-6의 10초 대안을 함께 둔다.
- **Copilot(확정, 대화형 비교 반영):** hook 부모 프로세스 argv에 `-p`·`--prompt`가 있으면 헤드리스로 본다. 보조 신호는 hook 환경에 `COPILOT_RUN_APP`이 **없는** 것이다(대화형 75줄 모두 있음, 헤드리스 69줄 모두 없음). 이 변수는 문서에 없는 로더 내부 값이라 단독으로 쓰지 않는다. `sessionStart.initialPrompt`는 대화형에도 있어 쓰지 않는다(잠정안에서 뺌). 스펙 8-6의 10초 대안을 함께 둔다.
- **Gemini:** 문서 기준 신호 없음. 실측 뒤 정한다. 그때까지는 스펙 8-6의 10초 대안만 쓴다.
- 부모 프로세스 argv 읽기는 macOS에서 `sysctl(KERN_PROCARGS2)`로 hook 안에서 할 수 있다(실험은 `ps`를 썼다). 계획 2 hook 하위 명령의 시간 예산(질문 4)에 들어가는지 함께 본다.

## 질문 4

- 질문: hook 실행 파일의 전체 실행 시간은 어느 정도인가? (앱 없음, 정상, 응답 없음, 소켓 파일만 남음)
- 통과 기준: p95가 앱 없음·정상·소켓만 남음에서 30ms 이하, 응답 없음에서 120ms 이하. 모든 경우 종료 코드 0이고 출력이 없다
- 스펙: 3, 6.2절

### 결과

**통과.** 네 상태 모두 기준 안이고, 종료 코드는 전부 0, stdout은 0바이트였다.

기기: macOS 27.2 arm64. 빌드는 `cargo build --release`. 매 상태 50회, 벽시계 시간(spawn부터 종료까지), stdin은 Claude Code PreToolUse 샘플의 `.input`(798바이트).

| 상태 | p50 | p95 | max | 기준(p95) | 종료 코드 | stdout |
|---|---|---|---|---|---|---|
| 앱 없음(`absent`) | 1.9ms | 4.2ms | 237.9ms | 30ms | 0 ×50 | 0B |
| 정상(`normal`) | 1.5ms | 4.4ms | 5.1ms | 30ms | 0 ×50 | 0B |
| 응답 없음(`hang`) | 107.5ms | 109.2ms | 110.5ms | 120ms | 0 ×50 | 0B |
| 소켓만 남음(`stale`) | 2.0ms | 3.1ms | 3.3ms | 30ms | 0 ×50 | 0B |

- `absent`의 max 237.9ms는 첫 실행 한 번의 이상치다(p95는 4.2ms). 첫 실행의 디스크 캐시·프로세스 준비 비용으로 보이며 반복 재현은 하지 않았다.
- `hang`은 연결·쓰기·읽기 합산 제한 100ms에 프로세스 시작과 종료 약 7ms가 더해진 값이다.

### 근거

- `hook_client`(std만 사용): stdin 전체를 읽은 뒤 소켓 작업을 별도 스레드에서 하고, 메인이 `recv_timeout(남은 시간)`으로 100ms 전체 마감을 기다린다. 마감이 지나면 스레드를 버리고 `exit(0)`으로 끝난다. std에는 Unix 소켓 연결 제한이 없어 이 방식을 골랐다. 스레드 안에서도 남은 시간으로 읽기·쓰기 제한을 건다.
- `fake_app --mode <normal|hang>`: `normal`은 한 줄을 받으면 빈 줄을 답하고, `hang`은 받기만 한다.
- `stale`: `fake_app`을 `kill -9`로 끝낸 뒤 `ls -l`로 소켓 파일(`srwxr-xr-x`, 0바이트)이 남아 있음을 확인하고 측정했다. 연결이 `ECONNREFUSED`로 즉시 끝나 `absent`와 비슷하다.
- 시간 구성을 나눠 보았다(기준을 넘지는 않았지만 계획 2의 여유를 보기 위해). 존재하지 않는 폴더의 소켓 경로를 준 `hook_client`는 p50 1.4ms, p95 1.7ms였고, 아무 일도 하지 않는 `/usr/bin/true`는 p50 0.7ms, p95 1.0ms였다. 연결 시도 자체는 1ms 안팎이다.
- 측정 명령(저장소 루트, `PROBE_SOCK=$PWD/spikes/out/probe.sock`): `spikes/probe/target/release/latency --runs 50 -- spikes/probe/target/release/hook_client`.

### 결정

- 계획 2의 hook 하위 명령은 100ms 전체 제한을 그대로 쓴다. 앱이 없거나 죽었을 때는 5ms 안에 끝나므로 에이전트가 느려지지 않는다.
- 응답 없음은 최악 약 110ms다. 이 제한을 50ms로 낮추면 최악이 약 57ms가 되므로, 실제 응답 시간이 정해지면(계획 2) 줄일지 판단한다. 지금 바꿀 이유는 없다.
- 경고를 넣는 PreToolUse에서만 응답을 기다리고 나머지 이벤트는 쓰고 바로 끝내는 안은 계획 2에서 고려한다(`normal`이 이미 4.4ms라 필수는 아니다).
- 구현은 std만으로 충분하다(추가 crate 없음). 소켓 작업을 스레드로 감싸 마감을 보장하는 방식을 계획 2에 가져간다.
- 실험 `hook_client`는 응답을 `print!`로 썼다. stdout이 닫혀 있으면 `print!`는 panic하고 종료 코드 101로 끝난다(Copilot `preToolUse`에서는 0이 아닌 코드가 도구 거절이 된다). 계획 2의 hook은 `std::io::stdout().write_all(…)`의 오류를 무시하고 늘 `exit(0)`으로 끝낸다. panic도 종료 코드 0으로 바꾸는 장치(예: `panic = "abort"` 대신 `catch_unwind` 뒤 `exit(0)`)를 둔다.
- 응답 없음 최악 110ms는 스펙의 "약 100ms"를 10% 넘는다. 내부 마감을 90ms 안팎으로 낮추면 최악이 100ms 안에 든다. 계획 2에서 정한다.

## 질문 5

- 질문: `winit`과 `objc2`로 만든 투명 창이 전체화면 앱 위, 모든 Space에 보이고, 포커스를 뺏지 않고, 펫 픽셀 밖의 클릭은 아래로 통과시키는가?
- 통과 기준: 6.6절 체크리스트를 모두 통과한다
- 스펙: 2, 6.6절

### 결과

**부분.** 항목 1–4, 8은 통과, 항목 5(포커스)는 실패, 항목 7은 생략. 사람 눈 항목은 사용자 요청으로 실행자가 컴퓨터 사용(화면 캡처 + 전역 마우스·키 이벤트)으로 대신 확인했다(user-checklist.md Task 5, 2026-12-15). 원 클릭 자체(`clicked pet N`, 색과 N 일치)는 되지만, 기본 창과 `--panel` 모두 원을 누르면 키 입력이 overlay로 넘어가 타이핑하던 창이 입력을 잃는다.

| 6.6절 체크리스트 | 결과 |
|---|---|
| 0. 화면 아래 원 3개, 메뉴바 아이콘, Dock 아이콘 없음 | 통과(자동). 아래 근거 |
| 1. 전체화면 앱 위에 보임 | 통과. 서로 다른 전체화면 앱 두 개(실행할 때 이미 전체화면이던 앱 Space와 다른 전체화면 앱 Space) 위에서 원 3개가 화면 아래에 보였다(캡처) |
| 2. Space를 오가도 따라옴 | 통과. 기존 Space 6개(데스크톱 + 전체화면 앱 5개)를 썼고 새로 만들지 않았다. 한 번 띄운 채 전체화면 앱 Space → 데스크톱 Space(TextEdit 활성화로 전환) → 다른 전체화면 앱 Space에서 모두 보였다 |
| 3. Mission Control에서 창으로 잡히지 않음 | 통과. Mission Control 화면에 이 창의 썸네일이 없고, 원은 Mission Control 위 화면 아래(Dock 위)에 그대로 그려졌다 |
| 4. 원 밖 클릭이 아래 창으로 통과 | 통과(기본, `--panel` 둘 다). 띠 안 빈 곳 더블클릭으로 아래 TextEdit 글자가 선택되고 이어 친 글자가 그 자리를 바꿨다(선택 범위가 단어가 아니라 그 단어부터 문서 끝까지였다. 합성 더블클릭 이벤트 탓으로 추정). 빈 곳 클릭으로 캐럿이 옮겨졌다. 띠 안에 놓인 TextEdit 볼드체 버튼을 누르면 AX 값이 0 → 1로 바뀌었다. 이때 overlay 로그에 클릭 줄이 없었다 |
| 5. 원 클릭 시 `clicked pet N`, 포커스 안 뺏음 | **실패(포커스).** `clicked pet N`은 맞다(빨강 → 1, 파랑 → 3, 기본과 `--panel` 모두). 하지만 TextEdit에 치다가 원을 누르면 `lsappinfo front`가 `overlay`로 바뀌고 바로 친 글자가 TextEdit에 들어가지 않았다(기본, `--panel` 둘 다 포커스를 뺏음). 메뉴 막대 왼쪽은 `텍스트 편집기` 메뉴 그대로였다(overlay는 메뉴가 없어 바뀌지 않음). 그래서 앱 이름으로는 알 수 없다. `--panel`을 메뉴 `종료`로 끝내면 crash(아래 근거) |
| 7. 해상도·모니터 연결 변경 뒤에도 주 모니터 아래 | 생략 (실행자가 해상도·모니터 변경을 하지 않음). 부분 확인: 모든 실행 로그에 `screen changed` 줄이 한 번도 없었다(실행 중 화면 구성이 바뀌지 않음) |
| 8. Dock 자동 가리기 켬·끔에서 Dock 위인지 가려지는지 | 통과. 두 경우 모두 원이 Dock 위에 그려졌다. 자동 가리기 끔(원래 설정): Dock 아이콘 위에 원. 켬: 커서를 화면 아래 끝에 대 Dock을 띄웠을 때 원이 Dock 위, Dock이 숨었을 때도 원이 같은 자리에 보임 |

(6번은 메뉴바라 질문 6에 적는다.)

### 근거

- 기기: macOS 27.2 arm64. 주 모니터는 1920×1080(배율 1) 외장 모니터, 보조로 내장 Retina 화면이 연결된 상태.
- 실험 bin: `spikes/probe/src/bin/overlay.rs`, 공용 함수 `spikes/probe/src/macos.rs`(`probe::macos`, `src/lib.rs`에서 `#[cfg(target_os = "macos")] pub mod macos;`로 공개).
- crate: `winit` 0.30.13(`ApplicationHandler`), `objc2` 0.6.5, `objc2-app-kit`·`objc2-foundation`·`objc2-core-graphics`·`objc2-quartz-core`·`objc2-core-foundation` 0.3.2, `tray-icon` 0.28.0(`muda` 0.22.2). winit 0.30은 내부에서 objc2 0.5를 써서 타입을 공유하지 않는다. winit 창의 `AppKitWindowHandle.ns_view` 포인터로 NSView → NSWindow를 얻어 objc2 0.6으로 설정했다.
- **softbuffer를 쓰지 않았다.** softbuffer 0.4.8(최신 릴리스)의 macOS 백엔드는 CGImage를 `kCGImageAlphaNoneSkipFirst`로 만든다(`src/backends/cg.rs`). 알파를 버리므로 투명 창의 빈 곳이 검게 칠해진다. 같은 방식(창 view의 하위 CALayer에 CGImage를 `contents`로 넣기)을 `macos::LayerPresenter`(Task 6에서 `StripPresenter`로 이름을 바꿈)로 직접 쓰되 `kCGImageAlphaPremultipliedFirst | Order32Little`로 만들었다. 캡처에서 원 밖은 아래 앱이 그대로 보였다.
- 창 설정(`macos::configure_overlay`): 레벨 `NSScreenSaverWindowLevel`(로그 `window level = 1000`), collectionBehavior `canJoinAllSpaces | fullScreenAuxiliary | stationary | ignoresCycle`, `hasShadow = false`, `opaque = false` + `clearColor` 배경, `hidesOnDeactivate = false`, 마지막에 `orderFrontRegardless`(앱을 활성화하지 않고 앞에 띄움). 창 위치는 `NSScreen.screens[0]`(메뉴 막대 화면)의 `frame` 아래 200pt(`macos::place_bottom_strip`). `frame`을 쓰므로 Dock 영역과 겹친다(항목 8에서 본다). 1초마다 다시 확인해 화면이 바뀌면 다시 붙인다(항목 7).
- winit 기본값 두 가지를 껐다. winit 0.30은 번들이 아닌 실행 파일에 `applicationDidFinishLaunching`에서 `Regular` 정책을 걸고 `activateIgnoringOtherApps(true)`를 부른다. 그러면 Dock 아이콘이 잠깐 생기고 시작할 때 포커스를 뺏는다. `EventLoopBuilderExtMacOS`의 `with_activation_policy(Accessory)`, `with_activate_ignoring_other_apps(false)`, `with_default_menu(false)`를 쓰고, `StartCause::Init`에서 `macos::set_accessory_policy()`(objc2로 `setActivationPolicy(Accessory)`)도 부른다. 창은 `with_visible(false)`, `with_active(false)`로 만든다. winit의 `set_visible(true)`는 `makeKeyAndOrderFront`를 불러 포커스를 뺏기 때문이다.
- 자동 확인(명령과 결과):
  - `spikes/probe/target/release/overlay` 백그라운드 실행 3초 뒤 `screencapture -x spikes/out/overlay/run1.png`: 화면 맨 아래에 빨강·초록·파랑 원 3개, 원 밖은 투명. 메뉴바 확대(`run1-menubar.png`)에 실행 전(`before-menubar.png`)에 없던 채운 원 아이콘.
  - `lsappinfo info <pid>`: `type="UIElement"`(accessory. Dock 아이콘 없음). `lsappinfo front`의 앞 앱 ASN이 실행 전후로 같았다(시작할 때 포커스를 뺏지 않음).
  - `--level status` → `window level = 25`, `--level popup` → `101`, `--pets 7 --fps 30`, `--panel` 모두 2초 동안 정상 실행. `--panel` 캡처(`panel.png`)에도 원이 보인다. 모르는 인자(`--sheet x`)는 사용법을 찍고 종료 코드 2(Task 6에서 추가).
  - 끝난 뒤 `pgrep -x overlay` 출력 없음.
- 클릭 통과 구현: 창은 기본으로 `set_cursor_hittest(false)`(winit은 `setIgnoresMouseEvents(true)`)다. 커서가 이 창 위에 있어도 winit 커서 이벤트에 기대지 않고, `NSEvent.mouseLocation`(권한 필요 없음)을 타이머로 읽는다. 커서가 띠 안이면 33ms(30Hz), 밖이면 250ms(4Hz)마다, 그리고 프레임을 그릴 때마다 읽는다(펫이 움직이면 커서가 가만히 있어도 바뀌므로). 커서 아래 픽셀 알파가 0이 아니면 hittest를 켜고 아니면 끈다. 원 클릭은 winit `MouseInput`으로 받아 `clicked pet N`을 찍는다.
- winit `CursorMoved`: hittest가 꺼진 상태에서도 `winit CursorMoved received (hittest false)`가 실행마다 한 번 이상 찍혔다. 사람이 마우스를 쓰는 중이라 실행자의 합성 이동(`CGWarpMouseCursorPosition`)이 덮여 통제된 실험을 하지 못했다. 그래서 얼마나 자주 오는지는 모른다. 종료 때 상태별 횟수를 찍게 해 두었다(체크리스트 돌려줄 것 5). 어느 쪽이든 폴링 설계는 winit 커서 이벤트에 기대지 않는다.
- 실행 중 사람이 원을 클릭해 `clicked pet 1`이 찍힌 실행이 한 번 있었다(기본 모드). 그 뒤 `lsappinfo front`는 실행 전과 같았다. 시점이 통제되지 않아 항목 5의 근거로 쓰지 않는다.
- `--panel`: `object_setClass`로 창 클래스를 `NSPanel` 하위 클래스(`canBecomeKeyWindow`·`canBecomeMainWindow`가 NO)로 바꾸고 styleMask에 `nonactivatingPanel`을 더한다. 실제 창 클래스는 `NSKVONotifying_WinitWindow`(528B)였다. winit이 `effectiveAppearance`를 KVO로 관찰하기 때문이다. `ProbeOverlayPanel`(528B)과 크기가 같아 바꿨다. 이렇게 하면 KVO 하위 클래스가 빠져서 winit의 다크 모드 변경 알림이 끊길 수 있다. 실험에서는 문제가 없었다.
- 참고 측정(질문 7에서 정식으로 잰다): 원 3개, 12fps, 1920×200 띠(배율 1)에서 5–20초 사이 CPU 시간 0.65초 = 평균 약 4.3%. `ps` RSS 89.7MB, `vmmap` physical footprint 29.2MB. 매 프레임 띠 전체를 CPU로 지우고 그린 뒤 복사해 CGImage를 새로 만들기 때문이다.
- 사람 눈 체크리스트(user-checklist.md Task 5)는 사용자 요청으로 실행자가 컴퓨터 사용으로 대신 했다(2026-12-15).
  - 화면 구성이 계획 때와 달랐다. 확인할 때 연결된 화면은 내장 Liquid Retina XDR 하나뿐이었다(`system_profiler SPDisplaysDataType`, 1512×982pt, 배율 2, 주 모니터). 그래서 띠는 3024×400px(배율 2)였다. 외장 모니터는 실행자가 건드리지 않았다.
  - 관찰 도구: 컴퓨터 사용 도구의 화면 캡처(화면 기록 권한 있음)는 overlay 창, 메뉴바, 열린 메뉴, Mission Control을 찍었다. 터미널의 `screencapture`는 이번에도 쓰지 않았다. 클릭과 타이핑은 실제 커서를 움직이는 전역 이벤트(`CGEvent` HID 탭에 게시하는 작은 Swift 도구)로 했다. 컴퓨터 사용 도구의 pid 지정 클릭은 창 라우팅을 거치지 않아 클릭 통과 시험이 되지 않기 때문이다. 원 위에서는 커서를 옮긴 뒤 300–450ms 기다렸다 눌렀다(폴링 hit-test).
  - 클릭 시험은 원을 움직이지 않게 `--frame 0`으로 띄웠다(원 중심 (252, 922), (756, 922), (1260, 922)pt, 지름 80pt). 아래 창은 실행자가 새로 연 TextEdit 무제 문서(끝에 저장하지 않고 닫음)였다. 포커스는 원을 누르기 전후 `lsappinfo front`와 TextEdit 본문(AppleScript로 읽음)으로 판정했다: 기본 `…QZ1a3a`, `--panel` `…p1ap3a`처럼 클릭 전 글자(`a`)만 남고 클릭 직후 친 글자(`b`)가 없다.
  - 메뉴 `종료` 뒤 마지막 줄: 기본(움직이는 원) `winit CursorMoved count: hittest off=1507 on=54`, 기본 `--frame 0` `off=543 on=27`, `--panel --frame 0` `off=5 on=6`. 기본 실행은 `종료`로 정상 종료했다.
  - `--panel`을 메뉴 `종료`로 끝내면 **crash**: `NSRangeException`, "Cannot remove an observer <WinitWindowDelegate> for the key path "effectiveAppearance" from <ProbeOverlayPanel> because it is not registered as an observer"(winit `WindowDelegate` dealloc). `object_setClass`로 KVO 하위 클래스(`NSKVONotifying_WinitWindow`)를 빼서 winit이 등록한 관찰을 지울 수 없게 된 것이다(앞에서 걱정한 위험). 진단 보고서 `~/Library/Logs/DiagnosticReports/overlay-2026-12-15-194557.ips`.
  - 백그라운드로 띄운 overlay는 `kill -INT`로 끝나지 않고 `kill -TERM`으로 끝났다. 비대화형 셸의 백그라운드 작업은 SIGINT를 무시한 채 시작하므로, 터미널 Ctrl-C에 대한 증거로 쓰지 않는다.
  - 로그: `spikes/out/visual/t5-*.log`, 캡처 `spikes/out/visual/t5-item6-menu-unchecked.png`, `t5-item8-autohide-on-dock-{shown,hidden}.png`(커밋하지 않음).

### 결정

- 체크리스트 결과 반영(항목 5 포커스는 미해결):
  - 창 레벨은 `NSScreenSaverWindowLevel`, collectionBehavior는 6.6절 그대로 확정한다. 전체화면 앱 위, 모든 Space, Mission Control, Dock(자동 가리기 켬·끔) 모두 통과해 `--level status`·`popup`은 시험하지 않았다.
  - 이벤트 루프는 winit 0.30 `ApplicationHandler`. 시작할 때 `Accessory` + `activate_ignoring_other_apps(false)`를 꼭 건다. 창은 보이지 않게 만든 뒤 `orderFrontRegardless`로 띄운다.
  - 화면 그리기는 softbuffer 0.4 대신 CALayer `contents`에 premultiplied CGImage를 넣는다. 띠 전체를 매 프레임 새로 만드는 방식은 CPU 예산(1%)을 넘을 수 있다. 펫마다 CALayer를 두고 그 내용만 바꾸는 방식을 질문 7(Task 6)에서 함께 잰다.
  - 클릭 통과는 전역 커서 폴링(띠 안 30Hz, 밖 4Hz, 프레임마다) + 픽셀 알파 + `set_cursor_hittest`.
  - 포커스(항목 5): 기본 창과 `--panel`(만든 뒤 `object_setClass`로 NSPanel로 바꾸는 방식) **둘 다 포커스를 뺏었다.** 그래서 이 두 방식은 쓰지 않는다. 이 결과는 패널 방식 자체가 불가능하다는 증거가 아니다(만든 뒤 바꾸면 `nonactivatingPanel`이 적용되지 않을 수 있음).
  - **계획 4의 차단 문제(blocker)**: 펫 클릭이 포커스를 뺏으면 안티골("펫이 클릭을 가로채 사용자 작업을 방해")에 걸린다. 계획 4는 아래 후보를 같은 시험(타이핑 중 펫 클릭 → 바로 친 글자가 원래 창에 들어가는지, 클릭 뒤 `lsappinfo front`가 바뀌지 않는지)으로 확인하고, 통과한 방식 하나로 간다. 후보는 모두 **미확인**이다.
    1. 처음부터 `NSWindowStyleMask::NonactivatingPanel`을 준 `NSPanel`로 만든 창. winit 창 대신 objc2로 직접 만들거나, winit이 패널을 만들게 하는 방법을 찾는다.
    2. 펫 view에서 `acceptsFirstMouse:`를 YES로 돌려 첫 클릭을 활성화 없이 받는 방법.
    3. 패널의 `becomesKeyOnlyIfNeeded`를 YES로(그리고 `canBecomeKeyWindow` NO) 두는 방법.
    4. accessory 활성화 정책은 실험에서 이미 썼고 단독으로는 부족했다. 위 후보와 함께 유지한다.
  - **`object_setClass`는 다시 쓰지 않는다.** winit이 KVO로 `effectiveAppearance`를 관찰하는데, 클래스를 바꾸면 관찰을 지울 수 없어 종료 때 `NSRangeException`으로 crash한다.
  - 클릭 판정 지연: 커서가 띠 안에서 펫 위로 들어온 뒤 hittest가 켜지기까지 폴링 주기 때문에 최대 약 83ms가 걸릴 수 있다(실험 코드 검토로 추정한 값, 재지 않음). 사람이 펫 위로 옮기자마자 누르면 첫 클릭이 아래 창으로 갈 수 있다. 계획 4에서 체감을 확인한다.
  - 체크리스트 7(해상도 변경, 모니터 연결·해제)은 시험하지 않았다. 계획 4 확인 항목에 넣는다.

## 질문 6

- 질문: 메뉴바 아이콘과 메뉴(체크 항목, 동적 행)가 `winit` 이벤트 루프와 함께 동작하는가?
- 통과 기준: 메뉴가 열리고, 체크가 토글되고, 행이 1초마다 갱신된다
- 스펙: 5.5절

### 결과

**통과.** 메뉴가 열리고(`tick N`, `이름표 표시`, `종료`), 체크가 토글되고, 열린 메뉴에서 `tick N`이 바로 갱신된다. 사용자 요청으로 실행자가 컴퓨터 사용으로 대신 확인했다(user-checklist.md Task 5 항목 6, 2026-12-15).

### 근거

- `tray-icon` 0.28.0(`default-features = false`, macOS 백엔드는 `NSStatusItem`)과 메뉴 crate `muda` 0.22.2. 문서대로 macOS에서는 이벤트 루프가 돈 뒤 메인 스레드에서 만들어야 해서 winit `new_events(StartCause::Init)`에서 만든다.
- 메뉴: `MenuItem("tick N", 비활성)`, `CheckMenuItem("이름표 표시", 체크됨)`, 구분선, `MenuItem("종료")`. `tick N`은 1초마다 `set_text`로 바꾼다(winit `ControlFlow::WaitUntil`로 깨어남).
- 메뉴 이벤트: `MenuEvent::set_event_handler`(0.28에서는 `Arc<dyn Fn + Send + Sync>`)로 winit `EventLoopProxy`에 `UserEvent::Menu`를 보낸다. macOS의 proxy는 `Send + Sync`다. `muda`는 체크 항목을 누르면 스스로 체크를 뒤집고 이벤트를 보낸다(`platform_impl/macos/mod.rs`의 `MenuItemAction::Toggle`). `종료`는 `event_loop.exit()`.
- 아이콘: 32×32 채운 원을 `with_icon_templated`(0.28에서 `with_icon_as_template`은 deprecated)로 넣었다. 캡처 `spikes/out/overlay/run1-menubar.png`에서 확인했다.
- 체크리스트 항목 6(실행자가 대신, 내장 Retina 화면 하나):
  - 아이콘을 눌러 메뉴가 열렸다. 연 채로 둔 두 캡처에서 `tick 381` → `tick 390`(같은 메뉴가 열린 채, 캡처 사이 몇 초)으로 바뀌었다. 열린 메뉴에서 바로 갱신된다(다시 열 때만 바뀌는 것이 아님).
  - `이름표 표시`를 누르자 로그 `menu: 이름표 표시 = false`, 다시 연 메뉴에서 체크가 빠져 있었다(`spikes/out/visual/t5-item6-menu-unchecked.png`). 한 번 더 누르자 `= true`.
  - `종료`: 기본 실행은 정상 종료(`menu: 종료` 뒤 `winit CursorMoved count: …`). `--panel` 실행은 종료 때 crash(질문 5 근거).
  - 노치가 있는 화면에서 메뉴바 아이콘이 처음에 보이지 않았다. 메뉴바의 `≪` 단추(숨긴 항목 펼치기)를 누른 뒤에야 보였고, 시간이 지나면 다시 접혔다. 메뉴바 항목이 많고 노치가 있어 새 아이콘이 숨긴 쪽에 들어간 것으로 보인다(추정). 앱에서 사용자가 아이콘을 못 찾을 수 있다(스펙 5.5절에 적을 거리).

### 결정

- 메뉴바는 `tray-icon`으로 만든다. NSStatusItem을 objc2로 직접 만들 필요는 없다. 열린 메뉴에서도 `set_text`로 행이 바로 갱신되므로 `menuWillOpen` 방식은 필요 없다.
- 노치가 있는 맥에서는 메뉴바 아이콘이 숨는다. 질문 8(Task 7)에서 원인을 확인했다. macOS 27 자체 기능인 메뉴바 오버플로다(`MenuBarAgent`의 AX 항목 `menu-bar-overflow-indicator`, 설명 "가려진 메뉴 막대 항목 보기", 화면의 `≪` 단추). 숨어 있을 때는 앱의 메뉴바 항목을 AX로도 찾을 수 없고(`kAXErrorNoValue`), 펼쳐도 시간이 지나면 다시 접힌다. 앱 쪽에서 막을 방법은 확인하지 못했다.
- 계획 4: 첫 실행 안내(hook 연결 화면 등)에 "메뉴바 아이콘이 안 보이면 메뉴바의 `≪`를 누르세요"를 넣는다. 아이콘 말고 다른 진입점(예: 펫 클릭 메뉴)이 필요한지 정한다.

## 질문 7

- 질문: 펫 7마리를 그릴 때 CPU와 메모리가 예산 안에 드는가? glow가 구워진 시트에 런타임 팔레트 치환이 쓸 만한가?
- 통과 기준: 평균 CPU 1% 미만, RSS 50MB 미만(12fps 기준). 팔레트는 미리 구운 시트와 눈으로 구별되지 않거나, 대안이 정해진다
- 스펙: 8-3, 6.5절

### 결과

- **렌더 비용: 부분(`surfaces` 방식). CPU는 통과, footprint는 기본 malloc에서 초과.** 펫 7마리, 12fps에서 평균 CPU 0.42%(주 모니터, 배율 1) / 0.78%(내장 Retina, 배율 2), physical footprint 31.2 / 31.3MB(peak 40.1MB, `MallocLargeCache=0`). 기본 malloc에서는 CPU 0.72% / 0.75%, footprint 52.7 / 53.1MB. 30fps에서도 평균 CPU 0.93% / 1.03%. 펫이 없을 때(프레임 타이머 정지)는 CPU 0.02%, footprint 16.0MB.
  - 초과 원인: 시트를 읽고 합성할 때 쓴 큰 임시 버퍼가 macOS malloc의 큰 블록 캐시로 남아 footprint에 21MB 잡힌다. 31MB는 실행할 때 환경 변수 `MallocLargeCache=0`으로 그 캐시를 끄고 잰 값이다(CPU는 캐시와 상관없이 0.7–0.9%로 1% 아래). `MallocLargeCache`는 문서에 없는 libmalloc 설정이고, 프로세스가 시작할 때 읽는 것으로 보여 실행 중 `setenv`로는 안 될 가능성이 크다. `LSEnvironment`는 LaunchServices로 띄울 때만 적용된다. 그래서 이 설정에 기대지 않고 임시 버퍼를 없애는 쪽을 먼저 한다. 상태가 바뀔 때 시트를 다시 올리면 임시 버퍼가 또 생길 수 있으니 계획 4에서 다시 잰다(결정 참고).
  - 계획대로 띠 전체를 매 프레임 그리는 방식(`strip`, Task 5 방식에서 매 프레임 할당·복사만 없앤 것)은 12fps에서 5.4%(배율 1)·19.1%(배율 2)로 예산의 5–19배다.
  - 펫마다 CALayer를 두는 방식은 CPU가 0.3–1.0%로 내려가지만, 내용을 어떻게 주느냐에 따라 메모리가 갈린다. 시트 CGImage를 `contents`로 두면(`layers`, `cells`) CoreAnimation이 시트를 한 벌 더 가져 footprint가 54–61MB로 예산을 넘는다. 매 프레임 잘라 낸 CGImage를 주면(`frames`) 메모리는 33–41MB지만 CPU가 3.0–3.2%다. 시트를 IOSurface에 담아 `contents`로 주면(`surfaces`) 시트가 IOSurface 한 곳에만 들고 CPU도 1% 아래다.
- **메모리 지표: physical footprint로 판정한다.** 활동 모니터의 "메모리" 열과 같은 값이다. `ps`의 RSS는 공유 프레임워크 페이지까지 세서 펫이 없어도 74MB다(footprint는 16MB). 스펙 8-3의 "메모리 50MB 미만"과 계획의 "RSS 50MB 미만"은 footprint로 읽는다(Task 6 지시).
- **팔레트: 계획의 런타임 치환(구운 시트의 RGB 정확 일치)은 쓸 수 없다.** 일치하는 픽셀이 0%다. 두 가지 때문이다. pixelfx는 glow를 몸 위에까지 빛으로 더해 굽고, 시트 RGB를 알파를 곱한(premultiplied) 값으로 저장한다(몸 알파가 0.92라 glow가 없는 몸 픽셀도 RGB가 팔레트 색이 아니다). 대신 pixelfx의 color 층과 glow(light) 층을 따로 구워, color 층만 런타임에 치환하고 glow는 색마다 구운 것을 쓰면 pixelfx가 그 색으로 구운 시트와 **6색 모두 바이트 단위로 같다**.
- **실제 화면(user-checklist.md Task 6, 실행자가 대신 확인): 통과(밝은 배경은 추정).** 7색이 어두운 배경에서 구별되고 glow가 제 색으로 보인다. 흰 창 위에서 glow는 얼룩이 아니라 옅은 색 빛이다(배경화면이 아니라 흰 창으로 봐서 추정). 배율 2 화면에서 픽셀이 각지게 보인다. 몸 클릭은 `clicked pet N`, glow 클릭은 아래 창으로 통과한다.

### 근거

#### 측정 환경과 방법

- 기기 Mac17,2(Apple M5, 10코어), macOS 27.2, Rust 1.98.1 `--release`. 화면: 주 모니터 ULTRON 2758+ 1920×1080(배율 1, `--screen 0`), 내장 Liquid Retina XDR 1512×982pt(배율 2, `--screen 1`), 보조 1920×1080(배율 1).
- 계획은 "2배율 Retina 주 모니터 기준"이다. 이 기기의 주 모니터는 배율 1이라, 시스템 설정을 바꾸지 않고 `overlay --screen 1`로 띠를 내장 Retina 화면 아래에 두어 배율 2를 따로 쟀다. 띠 크기는 배율 1에서 1920×200px, 배율 2에서 3024×400px.
- 펫: `--pets 7 --sheet spikes/out/assets/layers`. 펫 1은 초록 그대로, 펫 2–7은 시작할 때 color 층을 그 색으로 치환하고 그 색의 glow 층과 합성한다(아래 팔레트 결정의 실제 경로, 7마리 합성 29–40ms). 시트 1px = 1pt, 시트 프레임은 30fps 시간에 맞춰 고르고, 펫마다 위치를 물리 픽셀에 맞춘다.
- 실행마다 3초 기다린 뒤 60초 동안 1초마다 `ps -o %cpu=,rss= -p <pid>`. 평균과 최대는 이 60개 표본. "CPU 시간"은 60초 동안의 `ps -o time=` 차이를 60초로 나눈 값(가장 정확한 평균). footprint는 60초 뒤 `vmmap --summary <pid>`의 `Physical footprint`와 `(peak)`. 측정 스크립트는 `spikes/out/q7/measure.sh`(커밋하지 않음).
- 실행자는 측정 중 마우스와 키보드를 건드리지 않았다. 사용자가 그 시간에 기기를 썼는지는 통제하지 못했다(배율 2 `layers` 12fps 첫 실행의 최대 6.8%처럼 튀는 표본이 있다).

#### 방식별 측정 (펫 7마리)

`--present` 방식:
- `strip`: 띠 전체 CGImage 하나를 CALayer `contents`로(Task 5 방식). 이번에 매 프레임의 `to_vec()` 할당·복사와 띠 전체 `fill`을 없앴다. 버퍼 몇 개를 돌려 쓰고(CA가 놓아 준 것만, 실제로 2–3개), 그 버퍼에 지난번 그린 사각형만 지운다.
- `layers`: 펫마다 CALayer 하나. `contents`는 그 펫의 시트 전체 CGImage(한 번), 매 프레임 `contentsRect`와 `frame`만 바꾼다.
- `cells`: 펫마다 CALayer 하나. 프레임마다 CGImage를 미리 만들어 두고(시트 버퍼 안을 stride로 가리킴) 매 프레임 `contents`만 바꾼다.
- `frames`: 펫마다 CALayer 하나. 매 프레임 `CGImageCreateWithImageInRect`로 잘라 낸 CGImage를 `contents`로 넣는다.
- `surfaces`: 펫마다 CALayer 하나. 시트를 IOSurface(BGRA)에 한 번 복사해 `contents`로 넣고 매 프레임 `contentsRect`와 `frame`만 바꾼다. 앱 쪽 시트 사본은 버린다.
- layer 방식은 모두 위치·내용 변경을 한 `CATransaction`에 넣고 `setDisableActions(true)`로 암묵 애니메이션을 끈다. 확대 필터는 `kCAFilterNearest`.

| 화면 | 방식 | fps | CPU 평균(ps) | CPU 최대(ps) | CPU 시간 기준 평균 | RSS 평균 / 최대 | footprint / peak |
|---|---|---|---|---|---|---|---|
| 배율 1 | 펫 0(타이머 정지) | – | 0.00% | 0.0% | 0.02% | 74.4 / 74.8MB | 16.0 / 16.4MB |
| 배율 1 | strip | 12 | 5.50% | 9.0% | 5.43% | 100.9 / 106.7MB | 38.2 / 49.7MB |
| 배율 1 | strip | 30 | 7.34% | 8.5% | 7.75% | 106.7 / 107.1MB | 48.3 / 50.1MB |
| 배율 1 | layers | 12 | 0.20% | 0.3% | 0.30% | 115.1 / 115.4MB | 56.6 / 57.1MB |
| 배율 1 | layers(재측정) | 12 | 0.31% | 0.4% | 0.38% | 112.5 / 112.6MB | 54.0 / 54.2MB |
| 배율 1 | layers | 30 | 0.61% | 0.8% | 0.73% | 115.0 / 115.3MB | 56.5 / 57.0MB |
| 배율 1 | cells | 12 | 0.39% | 2.6% | 0.47% | 114.5 / 114.8MB | 56.3 / 56.7MB |
| 배율 1 | frames | 12 | 2.73% | 6.7% | 3.00% | 99.3 / 106.6MB | 40.7 / 41.2MB |
| 배율 1 | frames | 30 | 6.86% | 8.8% | 6.98% | 95.1 / 96.8MB | 34.3 / 38.6MB |
| 배율 1 | **surfaces** | 12 | 0.67% | 3.3% | 0.72% | 111.2 / 111.3MB | 52.7 / 53.0MB |
| 배율 1 | surfaces | 30 | 0.78% | 2.1% | 0.93% | 111.3 / 111.3MB | 52.8 / 53.0MB |
| 배율 1 | surfaces, `MallocLargeCache=0` | 12 | **0.35%** | 2.8% | **0.42%** | 90.2 / 90.3MB | **31.2** / 40.1MB |
| 배율 2 | 펫 0(타이머 정지) | – | 0.00% | 0.0% | 0.02% | 74.4 / 74.7MB | 15.9 / 16.5MB |
| 배율 2 | strip | 12 | 19.09% | 23.7% | 19.10% | 114.4 / 119.0MB | 53.9 / 63.3MB |
| 배율 2 | strip | 30 | 35.62% | 42.0% | 35.22% | 118.4 / 124.9MB | 54.5 / 68.0MB |
| 배율 2 | layers | 12 | 0.84% | 6.8% | 0.90% | 115.4 / 118.8MB | 57.6 / 57.9MB |
| 배율 2 | layers(재측정) | 12 | 0.62% | 5.0% | 0.83% | 120.0 / 123.9MB | 60.7 / 61.3MB |
| 배율 2 | layers | 30 | 0.89% | 3.3% | 1.02% | 116.8 / 118.9MB | 57.6 / 57.8MB |
| 배율 2 | frames | 12 | 3.07% | 7.0% | 3.17% | 96.5 / 100.3MB | 32.9 / 39.5MB |
| 배율 2 | frames | 30 | 7.23% | 11.9% | 7.40% | 96.0 / 100.5MB | 33.1 / 39.8MB |
| 배율 2 | **surfaces** | 12 | 0.67% | 4.5% | 0.75% | 111.7 / 111.9MB | 53.1 / 53.6MB |
| 배율 2 | surfaces | 30 | 0.89% | 3.6% | 1.03% | 109.2 / 111.4MB | 46.7 / 53.2MB |
| 배율 2 | surfaces, `MallocLargeCache=0` | 12 | **0.73%** | 5.0% | **0.78%** | 90.2 / 90.3MB | **31.3** / 40.1MB |

`layers` 첫 측정은 시트를 `Vec`에서 `Arc`로 한 번 더 복사하던 빌드였다. 재측정은 그 복사를 없애고 클릭 판정을 몸 알파로 바꾼 빌드다. 나머지 방식은 모두 뒤 빌드로 쟀다.

#### 메모리 내역 (`footprint <pid>`, 펫 7마리, 배율 1)

| 방식 | footprint | 주요 항목 |
|---|---|---|
| 펫 0 | 16MB | Malloc Small 10MB(AppKit·메뉴바 등), 나머지 1MB 안팎 |
| layers | 54–55MB | Malloc Large 23MB, **CoreAnimation 15MB**, Malloc Small 10–11MB |
| cells | 56MB | Malloc Large 21MB, **CoreAnimation 18MB**(397영역), Malloc Small 11MB |
| frames | 38–39MB | Malloc Large 21MB, CoreAnimation 0.6MB, Malloc Small 11MB |
| surfaces | 53MB | Malloc Large 21MB, **IOSurface 15MB**, Malloc Small 11MB |
| `MallocLargeCache=0`로 실행: surfaces / frames / layers | 31 / 31 / 46MB | surfaces: IOSurface 15MB + Malloc Small 10MB, Malloc Large 0. frames: Malloc Large 15MB. layers: CoreAnimation 15MB + Malloc Large 15MB |

- 합성한 시트 한 장은 784×704×4 = 2.2MB, 7마리면 15.4MB다. 이것이 들어갈 자리는 하나면 된다. `layers`·`cells`는 앱 메모리(Malloc Large)와 CoreAnimation(렌더 서버에 넘기려고 CA가 만드는 사본)에 두 번 든다. `surfaces`는 IOSurface 한 곳에만 든다.
- `surfaces`에서 앱 쪽 시트를 다 버린 뒤에도 Malloc Large가 21MB로 남았다. `heap <pid>`로 보면 살아 있는 malloc은 11.6MB뿐이고 544KB보다 큰 블록이 없다. macOS malloc이 해제한 큰 블록을 캐시에 두고, 그 페이지가 footprint에 잡힌 것이다. `malloc_zone_pressure_relief(NULL, 0)`는 0바이트를 돌려줬다. 환경 변수 `MallocLargeCache=0`로 그 캐시를 끄면 사라진다(위 표). 앱에서는 먼저 시트를 읽고 합성할 때 큰 임시 버퍼를 만들지 않는다(PNG를 IOSurface 줄에 바로 풀기, 버퍼 재사용). `Info.plist`의 `LSEnvironment`로 `MallocLargeCache=0`을 주는 것은 효과가 확인될 때만 쓰는 대안이다. 이 설정을 실행 중에 `setenv`로 줘도 되는지 작은 C 프로그램(2.2–17MB 블록을 할당·해제)으로 확인하려 했지만, 그 프로그램에서는 기본 설정에서도 큰 블록 캐시가 남지 않아(Malloc Large 0) 판단하지 못했다.

#### 그리기 결과가 같은지 (화면 기록 권한 없이)

이 실행 환경은 화면 기록 권한이 없어 `screencapture`가 배경화면만 찍었다(Task 5 때는 있었다. 원 3개를 띄워도 찍히지 않았다). 그래서 `overlay --frame K --snapshot <png>`로 layer 트리를 프로세스 안에서 그려(`CALayer renderInContext`) 방식끼리 비교했다. `--frame K`는 모든 펫을 K번 프레임에 고정하고 움직이지 않게 한다.

- 배율 1: `--frame 52`와 `3`에서 `strip` = `layers`, `--frame 40`에서 `strip` = `frames`, `--frame 45`에서 `strip` = `layers` = `cells` = `frames` = `surfaces`가 픽셀 단위로 같다(다른 픽셀 0). 스냅샷은 `spikes/out/q7/snap*.png`. `layers`의 `contentsRect` 방향(루트 layer `geometryFlipped = true`)도 이것으로 확인했다.
- 처음에는 펫 위치가 소수점 pt라 17%가 달랐다(CA가 반 픽셀 위치를 보간). 그리는 위치를 물리 픽셀에 맞추자(`snap`) 0이 됐다. 픽셀 아트는 앱에서도 위치를 물리 픽셀에 맞춰야 한다.
- 배율 2(`--screen 1`): 가장 잘 맞는 어긋남이 (0, 0)이고 53%가 조금씩 다르다. `renderInContext`가 확대할 때 `kCAFilterNearest`를 따르지 않고 보간하는 것으로 보인다(`strip`은 확대 없이 물리 픽셀로 직접 그림). 실제 화면에서는 각진 픽셀로 보였다(아래 "실제 화면 확인"). 그러니 이 53%는 `renderInContext`의 차이로 본다(추정).

#### 실제 화면 확인 (user-checklist.md Task 6, 실행자가 대신)

사용자 요청으로 실행자가 컴퓨터 사용(컴퓨터 사용 도구의 화면 캡처, 전역 마우스·키 이벤트)으로 확인했다(2026-12-15). 명령은 `overlay --pets 7 --sheet spikes/out/assets/layers --present surfaces`.

- 화면: 확인할 때 연결된 화면은 내장 Retina(1512×982pt, 배율 2) 하나였고 이것이 주 모니터였다. 그래서 기본 실행(`--screen 0`)이 곧 배율 2 확인이다. `--screen 1`은 화면이 하나라 첫 화면으로 돌아갔다(로그 `screen 0: 1512x982 pt … scale 2`만 있음). 띠는 3024×400px.
- 항목 1(어두운 배경): 실행자가 연 TextEdit 문서(다크 모드, 짙은 회색)를 띠 뒤에 두었다. 배경화면을 바꾸지 않았다. 7색(초록, 파랑, 보라, 주황, 분홍, 청록, 노랑)이 모두 서로 구별됐고, 몸 둘레 glow가 각 색으로 보였다(`spikes/out/visual/t6-dark-{left,right}.png`).
- 항목 2(밝은 배경): **추정.** 배경화면은 정확히 되돌릴 수 있다고 확신하지 못해 바꾸지 않았다. 대신 흰 PNG(4090×1000)를 미리보기로 띠 뒤 화면 아래 전체에 깔았다. glow는 회색·검은 얼룩이 아니라 그 색의 옅은 빛(노랑·초록·분홍·파랑·보라 기운)으로 보였다(`t6-light-{left,right}.png`). 밝아진 Dock 위에서도 같았다. 배경화면 자체(데스크톱 창 레벨)에서는 보지 않았다.
- 항목 3(배율 2): 몸 가장자리와 빛 알갱이가 계단처럼 각진 픽셀로 보였고 흐리지 않았다(위 캡처, 물리 픽셀 그대로 크롭해 봄).
- 항목 4(클릭): `--frame 0`으로 멈춰 두고 눌렀다. 몸 클릭: 맨 왼쪽(펫 1, 초록) 몸 (107, 935)pt → `clicked pet 1`, 맨 오른쪽(펫 7, 노랑) 몸 (1404, 935)pt → `clicked pet 7`. glow 클릭: 펫 1 몸 위 9pt의 glow (107, 913)과 몸 오른쪽 glow (134, 932)를 누르면 overlay 로그에 아무 줄도 없고, 아래 TextEdit의 캐럿이 1행에서 문서 끝으로 옮겨져 이어 친 글자(`G`, `H`)가 문서 끝에 들어갔다. glow 위 클릭은 아래로 통과한다(몸 알파 판정).
- 몸 클릭 뒤 `lsappinfo front`가 `overlay`였다(질문 5 항목 5와 같은 포커스 문제).
- Dock 자동 가리기 끔(원래 설정)이라 화면 아래 가운데 대부분이 Dock과 겹쳤다. 슬라임은 Dock 위에 그려졌다.

#### 팔레트 치환 (Step 2)

시트: `spikes/assets.sh`(pixelfx `5294518`, `node tools/render.mjs critters/slime --sheet`, 54프레임 112×88, 30fps, 시트 784×704). 초록(기본 팔레트)과 파랑(계획의 팔레트) 외에 비교용으로 보라·주황·분홍·청록·노랑 5색을 같은 밝기 단계로 정해 함께 구웠다(값은 `spikes/assets.sh`, 계획 3에서 확정).

| 방식 | 내용 | 기준 팔레트와 정확히 일치한 픽셀 | pixelfx가 구운 시트와 다른 픽셀 | 눈으로 본 결과 |
|---|---|---|---|---|
| A. 구운 시트에 런타임 치환(계획 그대로) | `palette --src green/slime.png --base 초록 --to 파랑` | 0 / 397,207 (0.00%). 불일치: 불투명 16,422(4.13%), 반투명 380,785(95.87%) | 407,580 / 408,180 (99.85%), 최대 채널 차 164 | 바뀐 것이 없다. 런타임 행이 원본 초록과 똑같다. 파랑과 바로 구별된다 |
| C-1. color 층만 치환 + glow는 색마다 따로 구움 | `spikes/layers.mjs`로 color 층과 light 층을 따로 굽고 `palette --color … --light slime-light-<색>.png --glow <색>` | color 층 39,253 / 39,257 (99.99%). 남은 4픽셀도 결과는 같다 | 6색 모두 0 / 408,180 (0.00%), 최대 채널 차 0 | 바이트 단위로 같다 |
| C-2. color 층만 치환 + 초록 glow의 색상(hue)만 돌림 | `palette --color … --light slime-light.png`(기준 glow) | 위와 같음 | 87.3–97.6%가 다르다. 최대 채널 차 35–51, 평균 3.8–5.1 | 파랑은 나란히 놓아도 구별하기 어렵다. 보라는 작은 빛 알갱이 몇 개가 푸르스름하게 보인다(나란히 놓을 때만) |

일치가 0%인 이유(pixelfx 소스 `src/core/fx.js` `composite`, `tools/lib/fxlib.mjs` `renderFrames`·`spriteSheet`):

- pixelfx는 그릴 때 버퍼 두 개를 쓴다. **color**에는 팔레트 색을 그대로 넣는다(반투명은 디더로 처리하고 몸은 알파 0.92). **light**에는 `glow()`가 빛을 RGB로 더한다(`p.glow(x, y, r, C[3|4|5], k)`).
- `--sheet`는 둘을 합성해 한 장으로 굽는다. 불투명 픽셀에는 빛을 RGB에 더한다(`r + lr`). 투명 위에서는 빛의 가장 밝은 채널을 알파로 삼고 RGB를 그 알파로 나눈다. 슬라임은 몸 위에도 glow가 깔려 있어서, 불투명한 몸 픽셀조차 팔레트 색이 아니다.
- `spriteSheet`는 프레임을 투명 검정 캔버스 위에 `rgb*a`로 얹는다. 그래서 **시트 PNG의 RGB는 알파가 곱해진(premultiplied) 값이다.** PNG 규약대로 straight로 읽으면 반투명 glow가 한 번 더 어두워져, 밝은 배경에서 회색 얼룩이 된다(비교 이미지 7행). premultiplied로 읽어 합성하면 그 색의 옅은 빛으로 보인다(5·6행). 스펙 6.5절 "밝은 배경 대응"에서 말한 얼룩의 큰 원인이 이것이다.
- 보이는 픽셀의 74.6%(397,207 / 532,224)에 light 값이 있다. 몸 둘레 반지름 64px까지 번진다.

비교 이미지(`spikes/out/`, 커밋하지 않음):
- 계획 Step 2 그대로(A): `spikes/out/assets/slime-blue-compare.png`
- C-2(색상 회전 glow): `spikes/out/assets/slime-<색>-c-compare.png` (blue, purple, orange, pink, teal, yellow)
- 행: 1–3 원본/런타임/구운 것(어두운 배경), 4–6 같은 순서(밝은 배경, premultiplied로 합성), 7 구운 것을 straight로 읽었을 때(밝은 배경), 8 차이 지도(검정 = 같음, 노랑 = 작은 차이, 빨강 = 큰 차이). 프레임 0, 8, 16, 24, 32, 40, 48을 3배로 키웠다.

### 결정

- **그리기: `surfaces` 방식으로 한다.** 펫마다 CALayer 하나를 두고, 그 펫의 현재 상태 시트를 IOSurface 하나에 담아 `contents`로 준다. 매 프레임 `frame`과 `contentsRect`만 바꾸고, 모두 한 `CATransaction`에 넣어 `setDisableActions(true)`로 암묵 애니메이션을 끈다. 확대 필터는 `kCAFilterNearest`, 위치는 물리 픽셀에 맞춘다. 펫이 하나도 없으면 프레임 타이머를 멈춘다.
  - 띠 전체를 그리는 방식(`strip`)은 쓰지 않는다. 12fps에서도 5.4%(배율 1)·19.1%(배율 2)다.
  - 시트 CGImage를 `contents`로 주는 방식(`layers`, `cells`)은 CPU는 되지만 CoreAnimation이 시트를 한 벌 더 가져 footprint가 50MB를 넘는다. 매 프레임 CGImage를 새로 만드는 방식(`frames`)은 CPU가 3%다.
- **메모리 예산은 physical footprint 50MB로 본다(RSS 아님).** 앱에서는 상태가 바뀔 때 그 상태 시트만 IOSurface에 올리고 앞 시트는 놓는다(슬라임 한 상태 2.2MB × 7마리). 기본 malloc에서는 시트를 읽을 때 쓴 큰 임시 버퍼가 malloc 캐시로 남아 53MB로 예산을 넘는다. 계획 4에서 실제 로드 경로(상태 전환 때 다시 올리는 것 포함)로 footprint를 다시 재서 **기본 malloc에서** 50MB 아래인지 확인한다. 먼저 큰 임시 버퍼를 없앤다(PNG를 IOSurface 줄에 바로 풀기, 버퍼 재사용). 앱 번들 `Info.plist`의 `LSEnvironment`로 `MallocLargeCache=0`을 주는 것은 그 방법으로 효과가 확인될 때만 쓴다(문서에 없는 설정이고, LaunchServices로 띄울 때만 적용된다).
- **팔레트: 색 픽셀만 치환하고 glow는 따로 굽기**
  - 에셋은 pixelfx에서 color 층(초록 기본 팔레트) 한 장과, 에이전트 색마다 light(glow) 층을 굽는다. 앱은 시작할 때(또는 상태 시트를 올릴 때) color 층의 팔레트 색을 정확 일치로 바꾸고, 그 색의 light 층과 pixelfx `composite`와 같은 식으로 합성한다. 결과는 pixelfx가 그 색으로 구운 시트와 같다.
  - glow를 색마다 굽지 않고 초록 glow의 색상만 돌리는 방법도 눈으로는 거의 같다(파랑은 구별하기 어렵다). 에셋 크기가 문제가 되면 이것으로 바꿀 수 있다.
- **시트는 premultiplied로 읽는다.** pixelfx 시트 PNG의 RGB는 알파가 이미 곱해져 있다. straight로 읽어 합성하면 밝은 배경에서 glow가 회색 얼룩이 된다.
- **클릭 판정은 몸(color 층) 알파로 한다.** glow는 프레임 사각형의 74.6%를 덮으므로 합성 시트의 알파로 판정하면 펫 둘레의 빈 곳까지 클릭을 가로챈다.
- 계획 4로 넘기는 구현 주의: 실험 코드의 클릭 판정(`hit_pet`)은 물리 픽셀에 맞추기 전 좌표를 썼다. 그리는 위치와 같은 맞춘 좌표로 판정한다. `IOSurfaceLock`의 반환값을 무시했다. 실패하면 그 시트를 쓰지 않게 확인한다. 배율 2에서 `surfaces` 결과는 프로세스 안 스냅샷으로는 같음을 확인하지 못했고, 실제 화면에서 눈으로만 확인했다.
- 스펙에 반영했다: 6.5절 "에이전트 색"과 "밝은 배경 대응", 6.6절 "클릭 통과"(불투명 픽셀 → 몸 알파)와 "렌더링", 8-3(메모리는 physical footprint). 아래 "스펙 변경" 표 참고.

## 질문 8

- 질문: 서명하지 않은(ad-hoc) `.app`을 `.dmg`로 받았을 때 "그래도 열기" 뒤에 hook이 앱 안의 실행 파일을 문제없이 부르는가? App Translocation을 감지할 수 있는가? 로그인 항목은 `SMAppService`와 LaunchAgent 중 무엇으로 할 것인가?
- 통과 기준: 세 가지 모두 동작이 확인되고, 방식이 하나로 정해진다
- 스펙: 9.2절

### 결과

**통과.** 세 가지 모두 동작을 확인했고, 감지 방법과 로그인 항목 방식을 하나씩 정했다. 미확인으로 남은 것은 두 가지다. Gatekeeper 차단 창의 문구(사용자가 창을 직접 닫아 캡처하지 못함)와, 로그아웃 뒤 다시 로그인할 때의 자동 실행(시험하지 않음)이다.

실제 다운로드는 dmg에 Safari 격리 표시(`com.apple.quarantine` 값 `0083;<시각>;Safari;`)를 붙여 흉내 냈다. "그래도 열기" 승인과 Finder 드래그는 사용자가 했고, 나머지는 실행자가 했다(2026-12-15 KST 19:55–20:50, macOS 27.2.1).

| 확인 항목 | 결과 |
|---|---|
| ad-hoc 서명한 `.app`과 dmg 만들기 | 통과(자동) |
| Gatekeeper 차단과 "그래도 열기" | 차단된 뒤 시스템 설정에서 승인하면 실행됨. 차단 창과 확인 창 문구는 미캡처, 시스템 설정 문구는 확보 |
| 승인 **전** `/Applications/…/probe_app hook` | **Gatekeeper 창이 뜨고 창이 닫힐 때까지 멈춤 → 종료 코드 137(SIGKILL)**. 출력 없음, 앱 로그 줄 없음 |
| 승인 **뒤** 같은 명령 | 종료 코드 0, 출력 없음, 7ms |
| 대화형 Claude Code의 PreToolUse hook이 `/Applications/…/probe_app hook`을 부름 | 통과. 앱 로그 `hook event=PreToolUse bytes=744`, 화면에 hook 오류 없음 |
| dmg에서 바로 열 때 Translocation | 됨. 세 신호 모두 `true` |
| Finder AppleScript `duplicate`로 `/Applications`에 복사한 사본(격리 값 `00c3`) | 승인 뒤에도 Translocation 됨 |
| 사람이 Finder로 `/Applications`에 끌어 옮긴 사본(격리 값 `01c3`) | Translocation 안 됨: `translocation=false sec_translocate_exe=false sec_translocate_bundle=false` |
| 경로 문자열 검사와 `SecTranslocateIsTranslocatedURL` | 모든 실행에서 결과가 같았다 |
| `SMAppService.mainApp` 켜기 | `register=ok status=Enabled`. `RequiresApproval` 없음. 끄기는 `unregister=ok sm_after=NotRegistered` |
| LaunchAgent 켜기 | `bootstrap exit=0`, `RunAtLoad` 때문에 곧바로 두 번째 인스턴스가 뜸. 지운 뒤에도 "백그라운드 앱 활동"에 `probe_app` 행이 남음 |
| 로그아웃 → 로그인 자동 실행 | 미확인(시험하지 않음) |

### 근거

#### 번들과 자동 확인 (Task 7 Step 1)

- 실험 bin: `spikes/probe/src/bin/probe_app.rs`. 번들 스크립트: `spikes/bundle.sh`. crate: `objc2-service-management` 0.3.2(`SMAppService` 기능만), 나머지는 질문 5·6과 같다.
- 로그 위치: `$PROBE_APP_LOG`, 없으면 `~/Library/Logs/agentpet-probe/probe-app.log`. `.app`은 cwd를 알 수 없는 곳에서 돈다(실제로 `open`으로 띄운 앱의 cwd는 `/`였다).
- `sh spikes/bundle.sh`: `cargo build --release --bin probe_app` → `ProbeAgentPet.app/Contents/MacOS/probe_app` + `Info.plist`(`CFBundleIdentifier=io.github.junjuny0227.agentpet.probe`, `LSUIElement=true`, `CFBundleShortVersionString=0.0.1`, 그 밖에 `CFBundleExecutable`, `CFBundleName`, `CFBundlePackageType=APPL`, `CFBundleVersion=1`, `CFBundleInfoDictionaryVersion`) → `codesign --force --deep --sign -` → 앱과 `/Applications` 바로가기를 담은 폴더로 `hdiutil create -volname ProbeAgentPet -srcfolder … -format UDZO spikes/out/ProbeAgentPet.dmg`(907KB).
- `codesign -dv`: `Identifier=io.github.junjuny0227.agentpet.probe`, `Format=app bundle with Mach-O thin (arm64)`, `flags=0x2(adhoc)`, `Signature=adhoc`, `TeamIdentifier=not set`, `Info.plist entries=8`. `codesign --verify --deep --strict`: `valid on disk`, `satisfies its Designated Requirement`.
- dmg: `hdiutil imageinfo` → `Format: UDZO`. 안에 `Applications -> /Applications`와 `ProbeAgentPet.app`이 있다. macOS 27.2에서 `hdiutil create`·`imageinfo`·`attach`·`detach`는 모두 "deprecated, `diskutil image …`를 쓰라"는 경고를 낸다. 동작은 정상이다.
- Gatekeeper 예측: `spctl --assess --type execute -vv spikes/out/ProbeAgentPet.app` → `rejected`(종료 코드 3). `syspolicy_check distribution`: "Adhoc Signed App"(Warning), "Notary Ticket Missing"(Fatal).
- 격리 표시 없는 번들 안 hook: `echo '{}' | spikes/out/ProbeAgentPet.app/Contents/MacOS/probe_app hook` → 종료 코드 0, stdout 0바이트. `fake_app --mode normal`·`--mode hang`에서도 0, 출력 0바이트.
- Translocation 감지 구현: (1) `current_exe()` 경로에 `/AppTranslocation/`가 있는지. (2) Security.framework의 `SecTranslocateIsTranslocatedURL(CFURLRef, bool *, CFErrorRef *)`. 공개 SDK 헤더에 없어서 `dlopen`·`dlsym`으로 찾고 실행 파일 URL(`sec_translocate_exe`)과 번들 URL(`sec_translocate_bundle`)을 둘 다 넘겼다.
- 로그인 항목 구현: `SMAppService::mainAppService()`의 `registerAndReturnError`·`unregisterAndReturnError`·`status`. LaunchAgent는 `~/Library/LaunchAgents/io.github.junjuny0227.agentpet.probe.plist`(`Label`, `ProgramArguments`=현재 실행 파일, `RunAtLoad` true, `ProcessType=Interactive`)를 쓰고 `launchctl bootstrap gui/<uid> <plist>`. 메뉴 `끄기`는 SMAppService를 unregister하고, plist가 있으면 지운 뒤 `launchctl bootout gui/<uid>/<label>`.
- 시작 로그의 `xpc=`(`XPC_SERVICE_NAME`)로 누가 띄웠는지 구별했다. LaunchServices로 띄우면 `application.<번들 id>.…`, LaunchAgent로 띄우면 라벨 그대로다. `ppid`는 둘 다 1이라 구별에 못 쓴다.

#### 실제 다운로드 흉내 (Task 7 Step 2)

1. **준비.** `cp spikes/out/ProbeAgentPet.dmg ~/Downloads/ && xattr -w com.apple.quarantine "0083;$(printf %x $(date +%s));Safari;" ~/Downloads/ProbeAgentPet.dmg`. dmg를 열면 `/Volumes/ProbeAgentPet`이 `quarantine` 마운트 플래그를 달고 붙는다. dmg 안의 앱 파일에는 `com.apple.quarantine` xattr이 없다(격리는 마운트 플래그로만 붙는다). 열 때 CoreServicesUIAgent 로그에 `XProtectShouldTranslocateDMG = 1`이 찍혔다.
2. **dmg 안에서 실행.** `open /Volumes/ProbeAgentPet/ProbeAgentPet.app`(Finder 더블클릭과 같은 LaunchServices 경로)으로 열었다. Gatekeeper 차단 창이 떴다(syspolicyd `Prompt shown`). 창이 떠 있는 동안 프로세스는 이미 translocation 경로에 만들어져 멈춰 있었다. 사용자가 창을 닫자 `Terminating process due to Gatekeeper rejection`으로 끝났다. dmg가 읽기 전용이라 앱은 휴지통으로 가지 않았다.
   - 차단 창 문구와 "그래도 열기" 뒤 확인 창 문구: **미캡처.** 사용자가 직접 승인하면서 창을 몇 초 안에 닫았다. 같은 실행 파일은 이미 승인되어 다시 재현할 수 없다(바이너리를 바꿔 새로 빌드해야 한다).
   - 시스템 설정 › 개인정보 보호 및 보안 › 보안(접근성 트리로 읽음). 위 칸은 `다음에서 응용 프로그램 허용: App Store 및 알려진 개발자`이다.

     ```
     Mac을 보호하기 위해 ‘ProbeAgentPet.app’을(를) 차단했습니다.
     [그래도 열기]
     Apple은 사용자의 Mac에 손상을 입히거나 사용자의 개인정보에 침입할 수 있는 악성 코드가 ‘ProbeAgentPet.app’에 없음을 확인할 수 없습니다.
     ```

     macOS 15 문구("'ProbeAgentPet'이(가) Mac을 보호하기 위해 차단되었습니다.")와 다르다. 27.2는 `.app`을 붙인 이름을 쓴다.
   - 사용자가 `그래도 열기` → 확인 창 → 암호 또는 Touch ID 인증 → `Allowing code due to user override`. 앱이 translocation 경로에서 시작했다(아래 로그 1번 줄, 세 신호 모두 `true`). 승인 전과 승인 뒤의 translocation 폴더 UUID가 달랐다.
3. **`/Applications`로 복사(실행자).** 사용자 화면을 건드리지 않으려고 Finder 드래그 대신 Finder의 복사 엔진을 AppleScript로 불렀다: `osascript -e 'tell application "Finder" to duplicate (POSIX file "/Volumes/ProbeAgentPet/ProbeAgentPet.app" as alias) to (POSIX file "/Applications" as alias)'`. 사본에 격리 값 `0083;…;Safari;`가 따라왔다. dmg 사본을 승인한 것은 이 사본으로 넘어가지 않았다. `ditto`·`cp`는 마운트 플래그를 보지 않아 격리 표시가 따라오지 않으므로 쓰지 않았다.
4. **승인 전 hook.** `echo '{}' | /Applications/ProbeAgentPet.app/Contents/MacOS/probe_app hook; echo $?`를 실행하자 Gatekeeper 차단 창이 떴고, hook 프로세스는 exec 단계에서 **창이 닫힐 때까지 멈췄다.** 사용자가 4.3초 뒤 창을 닫자 `Terminating process due to Gatekeeper rejection`, 커널 `ASP: Security policy would not allow process`가 찍히고 SIGKILL로 끝났다. 출력 없음, **종료 코드 137**, 앱 로그에 `hook` 줄 없음. 앱 코드가 돌기 전에 멈추므로 hook 안의 100ms 마감은 소용이 없다. 아무도 창을 닫지 않으면 에이전트의 hook 시간 제한(Claude Code·Codex 기본 600초, Copilot 30초)까지 멈춰 있을 것이다(추정). 그 뒤 에이전트가 137을 어떻게 다루는지는 재지 않았다(Copilot `preToolUse`라면 0이 아닌 코드는 도구 거절이다).
5. **AppleScript 사본 승인.** 사용자가 시스템 설정에서 이 사본도 승인했다. 격리 값이 `0083` → `00c3`으로 바뀌었다(0x40 = 사용자 승인). 그런데 이 사본은 `/Applications` 안에 있는데도 **translocation 경로에서 시작했다**(로그 3번 줄). 승인 뒤 같은 hook 명령은 종료 코드 0, 출력 없음, 0.007초(로그 4번 줄).
6. **Finder 드래그 사본.** AppleScript 사본을 지운 뒤 사용자가 dmg 창에서 `Applications`로 직접 끌어 옮기고 열었다. 격리 값은 `01c3`(0x0100 비트가 더해짐)이고, **translocation 없이** 원래 경로에서 시작했다(로그 6번 줄). 이 사본을 열 때 다시 승인이 필요했는지는 기록이 없다(미확인).
7. **승인 뒤 hook과 실제 에이전트.** `echo '{}' | /Applications/…/probe_app hook` → 종료 코드 0, 출력 없음(로그 7번 줄). 실험 폴더의 Claude Code 설정에서 PreToolUse hook 하나만 `/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app hook`으로 바꾸고, 대화형 세션(질문 1과 같은 의사 터미널 방식, 권한 모드 `auto`)에서 `src/lib.rs를 읽고 한 줄로 요약해 줘`를 보냈다. 앱 로그에 `hook event=PreToolUse bytes=744`가 찍혔고(로그 8번 줄), 191ms 뒤 PostToolUse(Read)가 왔다. 화면에 hook 오류는 없었다. 실험 뒤 설정은 원래대로 되돌렸다.
8. **SMAppService.** 노치 화면이라 앱의 메뉴바 아이콘이 macOS 27 메뉴바 오버플로에 숨어 있었다(질문 6 결정). 오버플로를 펼쳐 메뉴를 열었다(처음에는 화면 클릭, 나중에는 접근성 API의 AXPress). 메뉴 `로그인 항목 켜기 (SMAppService)` → 로그 `menu sm-on register=ok status=Enabled`(로그 9번 줄). 승인 요청(`RequiresApproval`) 없이 곧바로 켜졌다.
   - 알림(보낸 쪽은 시스템 설정): **"로그인 항목이 추가됨"** / "로그인하면 'ProbeAgentPet.app' 앱이 자동으로 실행됩니다. '로그인 항목 및 확장 프로그램'에서 이 항목을 관리할 수 있습니다."
   - 시스템 설정 › 일반 › 로그인 항목 및 확장 프로그램: "로그인 시 열기" 목록에 `ProbeAgentPet.app`(종류 `응용 프로그램`), "백그라운드 앱 활동" 목록에도 `ProbeAgentPet.app`(스위치 켜짐). 두 곳 모두 `.app`을 붙인 이름이다.
   - 등록 전 상태는 `NotRegistered`가 아니라 `NotFound`였다. `/Applications`의 Finder 드래그 사본에서도 같았다(로그 6번 줄 `sm=NotFound`).
   - 등록해도 launchd 작업이 바로 생기지 않는다(`launchctl list`에 새 항목 없음). 로그인할 때 띄우는 등록이다.
9. **LaunchAgent**(SMAppService가 켜진 채로 시험). 메뉴 `로그인 항목 켜기 (LaunchAgent)` → `menu la-on … bootstrap exit=0`, 16ms 뒤 **두 번째 인스턴스**가 `xpc=io.github.junjuny0227.agentpet.probe`로 떴다(로그 10, 11번 줄). 메뉴바 아이콘도 두 개가 됐다. 알림 문구는 SMAppService 때와 똑같았다. "백그라운드 앱 활동"에 **`probe_app`**(앱 이름이 아니라 실행 파일 이름) 행이 새로 생겼다. `launchctl bootout gui/<uid>/io.github.junjuny0227.agentpet.probe`와 plist 삭제로 지웠다(둘 다 종료 코드 0, 두 번째 인스턴스 종료). 그 뒤에도 "백그라운드 앱 활동"의 `probe_app` 행은 "백그라운드에서 실행되고 있지 않음"으로 남았다. 앱과 dmg를 지운 정리 뒤에도 남았는지는 확인하지 않았다(미확인). 이 기록(BTM)은 관리자 권한의 전체 초기화(`sfltool resetbtm`) 말고는 지우는 방법을 찾지 못했다.
10. **끄기.** 앱을 다시 열고 메뉴 `끄기` → `menu off sm_before=Enabled unregister=ok sm_after=NotRegistered`, `la: plist absent`(로그 13, 14번 줄).
11. **정리.** 앱, dmg, 로그를 지우고 `pgrep -lf probe_app`, `launchctl list | grep agentpet`가 비어 있음을 확인했다. 실험 폴더의 hook 설정도 되돌렸다.
12. **로그아웃 → 로그인 자동 실행: 시험하지 않았다(미확인).** SMAppService는 `register=ok status=Enabled`까지만 확인했다. 계획 4의 확인 항목으로 넘긴다.

앱 로그 전체(`/private/var/folders/…/T/`는 사용자별 임시 폴더, `<UUID>`는 실행마다 다름):

```
1  10:56:37Z pid=15838 start exe=/private/var/folders/…/T/AppTranslocation/<UUID>/d/ProbeAgentPet.app/Contents/MacOS/probe_app translocation=true sec_translocate_exe=true sec_translocate_bundle=true cwd=/ ppid=1 xpc=application.io.github.junjuny0227.agentpet.probe.16.21 sm=NotFound plist=false
2  10:58:40Z pid=19771 hook event=- bytes=2 exe=/Volumes/ProbeAgentPet/ProbeAgentPet.app/Contents/MacOS/probe_app
3  10:58:48Z pid=19996 start exe=/private/var/folders/…/T/AppTranslocation/<UUID>/d/ProbeAgentPet.app/Contents/MacOS/probe_app translocation=true sec_translocate_exe=true sec_translocate_bundle=true cwd=/ ppid=1 xpc=application.io.github.junjuny0227.agentpet.probe.134045836.134045845 sm=NotFound plist=false
4  10:59:24Z pid=21037 hook event=- bytes=2 exe=/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app
5  11:11:58Z pid=31122 start exe=/private/var/folders/…/T/AppTranslocation/<UUID>/d/ProbeAgentPet.app/Contents/MacOS/probe_app translocation=true sec_translocate_exe=true sec_translocate_bundle=true cwd=/ ppid=1 xpc=application.io.github.junjuny0227.agentpet.probe.16.21 sm=NotFound plist=false
6  11:12:37Z pid=31623 start exe=/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app translocation=false sec_translocate_exe=false sec_translocate_bundle=false cwd=/ ppid=1 xpc=application.io.github.junjuny0227.agentpet.probe.134092239.134092246 sm=NotFound plist=false
7  11:13:21Z pid=32953 hook event=- bytes=2 exe=/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app
8  11:13:43Z pid=33812 hook event=PreToolUse bytes=744 exe=/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app
9  11:15:24Z pid=31623 menu sm-on register=ok status=Enabled
10 11:18:18Z pid=31623 menu la-on wrote /Users/dev/Library/LaunchAgents/io.github.junjuny0227.agentpet.probe.plist program=/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app; bootstrap exit=0
11 11:18:18Z pid=48525 start exe=/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app translocation=false sec_translocate_exe=false sec_translocate_bundle=false cwd=/ ppid=1 xpc=io.github.junjuny0227.agentpet.probe sm=Enabled plist=true
12 11:19:21Z pid=31623 quit
13 11:49:14Z pid=64820 menu off sm_before=Enabled unregister=ok sm_after=NotRegistered
14 11:49:14Z pid=64820 menu off la: plist absent
```

(시각은 UTC, 2026-12-15. 줄 1·3·5는 dmg 사본과 AppleScript 사본, 줄 2는 승인된 dmg 사본을 터미널에서 직접 부른 것이라 translocation이 없다. 줄 13 앞의 `start` 줄(11:49:05Z, `sm=Enabled`, translocation 없음)은 생략했다.)

### 결정

- **(a) 첫 실행 hook 등록.** 스펙 9.2의 흐름대로 된다. 승인한 앱 안의 실행 파일을 hook이 문제없이 부르고, 실제 대화형 에이전트에서도 동작했다. 다만 승인 **전** hook 호출은 "조용히 실패"가 아니라 **Gatekeeper 창에서 멈췄다가 137로 죽는다.** 에이전트가 사용자의 승인을 기다리며 멈추거나 도구 호출이 실패할 수 있다. 그래서 계획 4는 다음을 지킨다.
  - hook 등록은 앱 자신이 실행된 뒤(= 이미 승인된 뒤)에만, 그리고 translocation이 아닐 때만 한다. 설치 프로그램이나 스크립트로 앱을 열기 전에 hook을 등록하는 흐름은 만들지 않는다.
  - hook 경로는 지금 실행 중인 그 실행 파일(`/Applications/<앱>.app/Contents/MacOS/<실행 파일>`)이다.
  - 새 버전을 같은 자리에 덮어쓰면 실행 파일이 바뀌어 Gatekeeper 승인이 다시 필요할 것이다(추정, 시험 안 함). 그 사이 에이전트의 hook이 멈출 수 있다. 계획 4·5의 업데이트 안내에 "새 버전을 옮긴 뒤 에이전트를 쓰기 전에 앱을 한 번 열어 승인"을 넣는다.
  - 계획 5 README 설치 순서: dmg를 열고 앱을 Finder로 `Applications`에 끌어 옮긴다 → `Applications`에서 연다 → 차단되면 시스템 설정 › 개인정보 보호 및 보안 › `그래도 열기` → 앱이 뜬 뒤 에이전트 연결을 고른다. "앱을 열어 승인하기 전에는 에이전트 연결(hook)이 생기지 않는다"를 함께 적는다.
- **(b) App Translocation 감지: 실행 파일 경로에 `/AppTranslocation/`가 있는지만 본다.** `SecTranslocateIsTranslocatedURL`은 모든 경우 문자열 검사와 같았으므로 쓰지 않는다(비공개 API, `dlsym` 필요 없음).
  - 감지되면 hook을 등록하지 않고 "Finder에서 앱을 `Applications` 폴더로 끌어 옮긴 뒤 다시 열어 주세요"라고 안내한다.
  - `/Applications` 안에 있어도 translocation될 수 있다(AppleScript 복사 사례). 그래서 "`/Applications`나 `~/Applications` 안인가"만 보면 부족하고, translocation 검사를 반드시 함께 한다. README는 Finder 드래그만 안내하고, 터미널이나 스크립트로 복사하라고 하지 않는다.
- **(c) 로그인 항목: `SMAppService.mainApp`으로 한다. LaunchAgent는 쓰지 않는다.**
  - ad-hoc 서명 앱에서도 승인 요청 없이 `Enabled`가 됐다.
  - 로그인 항목 화면에 앱 이름(`<앱>.app`)으로 보인다. LaunchAgent는 실행 파일 이름(`probe_app`)으로 보인다.
  - LaunchAgent는 `RunAtLoad`로 등록 즉시 두 번째 인스턴스를 띄우고, plist를 지운 뒤에도 "백그라운드 앱 활동"에 행이 남는다. SMAppService는 plist를 관리할 필요가 없다.
  - 상태 판정: `Enabled`면 켜짐, `NotRegistered`와 `NotFound`는 둘 다 꺼짐(등록 전에는 `NotFound`가 온다). `RequiresApproval`은 이번에 나오지 않았지만 나오면 시스템 설정 로그인 항목 화면을 열어 안내한다.
  - 메뉴 "hook 제거"와 "로그인 시 자동 실행 끄기"는 `unregister`를 부른다.
  - 로그인할 때 실제로 뜨는지는 미확인이다. 계획 4 확인 항목에 "로그아웃 → 로그인 뒤 메뉴바 아이콘(필요하면 오버플로 `≪` 안)이 뜨는지"를 넣는다.
- **메뉴바 오버플로**: 노치 맥에서는 메뉴 자체를 찾기 어렵다(질문 6 결정). 첫 실행 안내에 아이콘 위치를 넣는다.
- **dmg 도구**: `hdiutil`이 deprecated 경고를 낸다. 계획 5에서 `diskutil image` 또는 고른 패키징 도구가 같은 모양(앱 + `Applications` 바로가기)의 dmg를 만드는지 확인한다.

## 질문 9

- 질문: tree-sitter로 Rust, TS/JS, Python, Go의 "바뀐 줄을 감싸는 함수"를 찾을 수 있는가? `git merge-tree`에 커밋하지 않은 변경을 넣을 수 있는가? 실제 레포에서 시간은 얼마나 걸리는가?
- 통과 기준: 4개 언어 fixture에서 함수 이름이 맞고, 미커밋 충돌이 검출되며, 한 번 계산이 500ms 이하다
- 스펙: 6.4, 8-1절

### 결과

**통과.** 세 항목 모두 기준을 넘었다.

| 항목 | 결과 |
|---|---|
| 4개 언어 함수 찾기 | fixture 5개(rs, ts, js, py, go)의 32개 경우가 모두 기대값과 같다 |
| 미커밋 충돌 검출 | worktree 두 개에서 같은 줄을 서로 다르게 고친 채(커밋 없음, 새 파일 포함) `conflicts: 1`, `calc.rs`. 두 worktree의 index sha256과 `git status --porcelain`이 실행 전후로 같다 |
| 시간 | 실제 레포 복제본(추적 파일 388개)에서 파일 3개씩 고친 worktree 2개로 `conflict merge` 10회: 중앙값 69.6ms, 최대 95.5ms, 최소 67.6ms. 1,149줄 파일 `enclosing`은 프로세스 전체 약 5ms(중앙값 4.8ms, 최대 5.3ms, 20회) |

### 근거

- crate 버전(`spikes/probe/Cargo.toml`): `tree-sitter` 0.27.3, `tree-sitter-rust` 0.24.2, `tree-sitter-typescript` 0.23.2(TS와 TSX), `tree-sitter-javascript` 0.25.0, `tree-sitter-python` 0.25.0, `tree-sitter-go` 0.25.0. 문법 crate는 `tree-sitter-language` 0.1.9를 거쳐 `LANGUAGE.into()`로 쓴다. `Parser::set_language(&LANGUAGE.into())`가 그대로 동작했고 ABI 오류는 없었다.
- 실험 파일: `spikes/probe/src/bin/conflict.rs`, `spikes/probe/fixtures/enclosing/sample.{rs,ts,js,py,go}`, `spikes/merge-lab.sh`, `spikes/check-enclosing.sh`. 각 fixture 첫 줄에 `expect: 4-4=add 13-13=Foo.bar …` 형식으로 기대값을 적고 `conflict check <fixture>`가 모든 경우를 PASS/FAIL로 낸다. 전체는 `sh spikes/check-enclosing.sh`(`ALL PASS`, 종료 코드 0).
- 출력 형식: `conflict enclosing <파일> <a-b>` → `<이름> <시작>-<끝>`(1-based) 또는 `none` 또는 `unsupported`.
- 이름 규칙: Rust impl 안의 함수는 `Foo::bar`, TS/JS/Python/Go 메서드는 `Foo.bar`. 함수 안의 이름 있는 함수는 가장 안쪽이 이긴다(예: Python 안쪽 `def`).
- 익명 클로저(Rust `|x| ..`, JS `xs.map((x) => ..)` 콜백, Python `lambda`, Go `func(..)` 리터럴): `<closure>`로 쓰지 않고 바깥의 이름 있는 함수를 보고한다. 에이전트 두 명이 같은 함수 안에서 일하는지가 필요한 값이라, 콜백 안 수정도 바깥 함수와 같은 키로 모이는 쪽이 충돌을 놓치지 않는다. 전부 fixture에서 `outer`(또는 `Foo.bar`)로 나왔다.
- TS/JS 화살표 함수 `const arrow = (n) => {..}`는 변수 이름 `arrow`(범위 17-19, 화살표 함수 노드)로 나온다. `{ key: () => {} }`는 키, 클래스 필드는 필드 이름을 쓴다. 이름 있는 화살표 함수가 다른 함수 안에 있으면 그 이름이 이긴다.
- 지원하지 않는 확장자(`README.md`)는 `unsupported`.
- `conflict merge` 절차: 각 worktree의 실제 index를 임시 파일로 복사 → `GIT_INDEX_FILE=<임시>`로 `git add -A`, `git write-tree`, `git commit-tree <트리> -p HEAD` → 임시 index 삭제. 두 worktree HEAD의 `git merge-base` → `git merge-tree --write-tree --name-only --merge-base <base> <A> <B>`. 충돌 시 종료 코드 1이고 첫 줄이 트리, 이어서 충돌 파일 이름이 나온다. 출력 예(merge-lab): `clean: false`, `conflicts: 1`, `calc.rs`, `ms: total=73.8 snapshot=52.9 merge-tree=20.9`, `unchanged A: index-sha256=true status=true`, `unchanged B: …=true`.
- 시간 분해(실제 레포): 스냅샷(복사, add -A, write-tree, commit-tree 두 번)이 약 55–65ms, `merge-tree`가 약 11–15ms(최대 31ms). 대부분 `git add -A`가 차지한다.
- 원본 레포는 `git clone --local` 복제본(`spikes/out/real-clone`)에서만 건드렸다. 원본 `git status`에는 실험 전부터 있던 `.DS_Store`만 있고 원본 worktree 목록은 그대로다.

### 결정

- 충돌 감지 3단계는 `conflict merge` 방식(임시 index 스냅샷 + `merge-tree --write-tree`)으로 구현한다. 사용자의 index와 작업 파일을 건드리지 않는다. 다만 `commit-tree`가 저장소 공유 객체 DB에 임시 객체(느슨한 객체)를 남기므로, 주기 계산에서는 `git gc`가 정리하게 두거나 객체 수를 점검한다.
- 함수 이름 키는 `Type::method`(Rust), `Class.method`(그 밖의 언어)로 한다. 익명 클로저는 바깥 이름 있는 함수로 올린다.
- 한 번 계산이 기준 500ms의 약 1/5(최대 95.5ms)이다. 파일 388개 레포에서 쟀으므로 훨씬 큰 모노레포는 `git add -A` 비용이 커진다. 3단계를 주기 계산에서 빼지 않고, 스펙 6.4절에 큰 레포의 시간 상한을 두고 넘으면 PostToolUse 때만 계산하는 대안을 남긴다.
- 한계: 함수 이름 키는 같은 이름의 오버로드, `impl Trait for X`의 여러 블록, 같은 이름의 중첩 함수를 구별하지 못한다. 줄 범위는 충돌 파일의 hunk에서 얻어야 하는데 이 실험에서는 줄 범위를 직접 넣었다.
- 계획 2로 넘기는 구현 주의(실험 코드에서 발견):
  - `git merge-tree --write-tree`의 종료 코드는 0(깨끗함), 1(충돌), 그 밖(오류)이다. 실험 코드는 0이 아니면 모두 `clean: false`로 보였다. 계획 2는 오류를 충돌로 보지 않고 "판단 못 함"으로 처리한다(안티골: 잘못된 경고).
  - 임시 index 파일 이름을 pid만으로 지었다. 앱 안에서 여러 계산이 겹칠 수 있으므로 pid + 순번 등 겹치지 않는 이름을 쓴다.
  - 큰 레포(파일 수천 개 이상)에서 `git add -A` 비용은 재지 않았다. 위 "시간 상한을 넘으면 PostToolUse 때만 계산" 대안의 기준값을 계획 2에서 정한다.

## 스펙 변경

스펙 `docs/superpowers/specs/2026-12-15-agent-pet-design.md`에서 계획 1 결과로 고친 곳이다(2026-12-15). 근거가 "계획 2–4 정리"인 행은 계획 2–5를 결과에 맞춘 뒤 최종 검토(2026-12-15)에서 고친 곳이고, 괄호는 검토 항목 번호다.

| 절 | 전 | 후 | 근거 질문 번호 |
|---|---|---|---|
| 머리 "상태" | 사용자 검토 전 초안 | 계획 1 결과를 반영했다는 표시와 이 표의 위치 | – |
| 3 제약 "에이전트 연동" | 이벤트와 출력 형식을 확인하라는 지시 | 12개 모두 확인(Gemini는 문서 기준), `Interrupt`를 더해 씀 | 1 |
| 5.3 상태 표(승인 대기, 완료, 에러)와 끊긴 턴 | PermissionRequest·권한 Notification / Stop / PostToolUseFailure | 에이전트별 이벤트(Copilot은 `notification(permission_prompt)`, Codex에는 실패 이벤트 없음). 끊긴 턴은 §6.3 규칙을 따른다는 줄 추가 | 1 |
| 5.5 메뉴바 | 메뉴 구성만 | `tray-icon` 사용. 노치 맥의 메뉴바 오버플로에 아이콘이 숨으므로 첫 실행 안내 | 6, 8 |
| 6.1 구성 | `agent-pet hook --agent <id>` | `[--event <이름>]` 추가(Copilot payload에는 이벤트 이름이 없음) | 1 |
| 머리 "이름", 10 | 임시 이름 `agent-pet`, 정식 이름 미정 | 정식 이름 `busypets`(2026-12-15 사용자 결정). 스펙과 계획 2–5의 이름 문자열을 바꿈. 이 결과 문서와 샘플은 당시 기록이라 `agent-pet`으로 둔다 | – |
| 6.2 hook 처리 | "Claude Code의 PreToolUse, Gemini CLI의 BeforeTool 등", Gemini `decision: "allow"` 예 | 에이전트별 이벤트·대상 도구·출력 형식 표. Gemini는 출력 없음(BeforeTool 주입 불가). `permissionDecision` 넣지 않음, `⚠ agent-pet:` 머리말 필수, stdout 쓰기 오류 무시, 실측 p95 | 2, 4 |
| 6.3 세션 식별과 상태 | 서브에이전트는 SubagentStart/Stop으로 센다 | 에이전트별 서브에이전트 세기, Copilot `call_…` 귀속, `resume`·`compact`·`/clear` 처리, 첫 프롬프트 때 시작, 턴 끝(`Interrupt`·SessionEnd), 시간 기반 복귀 | 1 |
| 6.4 충돌 감지(2·3단계) | 미커밋 변경 반영 방법은 빌더가 정함 | 임시 `GIT_INDEX_FILE` 스냅샷 + `commit-tree` + `merge-tree --write-tree`, 종료 코드 구분, 함수 키 규칙, 큰 레포 대안 | 9 |
| 6.5 펫 폴더와 "에이전트 색" | 기준 팔레트 7단계를 1:1 치환 | color 층만 치환하고 glow는 색마다 따로 구운 층과 합성. 구운 시트 치환은 일치 0%라 쓰지 않음 | 7 |
| 6.5 "밝은 배경 대응" | glow를 약하게 굽거나 외곽 처리 | 시트를 premultiplied로 읽는다(얼룩의 주원인). 약한 glow는 그래도 지저분할 때의 대안 | 7 |
| 6.6 창 레벨과 동작 | "전체화면 앱 위에 보이는 레벨" 등 서술 | `NSScreenSaverWindowLevel`, collectionBehavior 상수, winit 0.30 기본값을 끄는 설정 | 5 |
| 6.6 클릭 통과 | 펫의 불투명 픽셀 | 몸(color 층) 알파, `NSEvent.mouseLocation` 폴링(30Hz/4Hz/프레임마다) | 5, 7 |
| 6.6 포커스(새 항목) | 없음 | 펫 클릭이 포커스를 뺏는 것은 계획 4의 차단 문제, 미확인 후보 4가지, `object_setClass` 금지 | 5 |
| 6.6 렌더링 | 필요할 때만 다시 그림 | 펫마다 CALayer + IOSurface + `contentsRect`(`surfaces`), 쓰지 않는 방식(softbuffer, 띠 전체, CGImage contents) | 5, 7 |
| 6.8 공통 이벤트 | 초안 목록 | 에이전트 4개 대응 표, "응답 완료(끊김 포함)", 에이전트 id·이벤트 이름을 인자로 | 1 |
| 6.8 v1 연결부 | "수준은 실험에서 확정, 목표는 넷 다 전체" | 수준 표: Claude·Codex·Copilot 전체, Gemini 경고 없음(문서 기준). 나타나지 않는 상태와 주의 | 1, 2 |
| 6.8 설치 시점 | 설치된 에이전트 목록에서 고름 | Codex hook 신뢰 안내, Copilot 사용자 범위 + `notification` 등록 | 1 |
| 7 빌더에게 맡기는 것 | 렌더링·메뉴바 crate 선택 | 정한 것 표시(CALayer + IOSurface, `tray-icon`, winit 0.30) | 5, 6, 7 |
| 8-3 자원 예산 | 메모리 50MB, softbuffer 계열 먼저 | 메모리는 physical footprint(RSS 아님), 기본 malloc 53MB라 계획 4에서 재측정. 그리기는 §6.6 방식 | 7 |
| 8-6 헤드리스 판별 | 빌더가 정함(예: 권한 모드, 터미널 유무) | 에이전트별 신호(Claude `CLAUDE_CODE_ENTRYPOINT`, Codex `session_meta.source`, Copilot 부모 argv `-p`), Gemini는 10초 대안만 | 3 |
| 8-7 hook 명령 | `hook --agent <id> 2>/dev/null \|\| true` | Copilot은 `--event <이름>` 추가, Copilot에서 `\|\| true`가 꼭 필요한 이유 | 1, 2 |
| 9.2 서명·README | "그래도 열기"와 `xattr` 안내 | 설치 순서(끌어 옮기기 → 열기 → 승인 → 에이전트 연결), macOS 27.2 문구 | 8 |
| 9.2 hook 등록 시점 | 허용 뒤 등록하므로 막히지 않음 | 순서가 필수인 이유(승인 전 hook은 멈췄다가 137), 업데이트 뒤 다시 열기 안내 | 8 |
| 9.2 `/Applications` 밖 실행 | 위치만 검사 | translocation 검사 추가(`/AppTranslocation/` 문자열), `/Applications` 안이어도 스크립트 복사는 translocation, Finder 드래그만 안내 | 8 |
| 9.2 로그인 시 자동 실행 | LaunchAgent | `SMAppService.mainApp`. 상태값 해석, 로그인 때 실제 실행은 계획 4에서 확인 | 8 |
| 9.2 "hook 제거" | hook과 LaunchAgent를 지움 | hook을 지우고 로그인 항목을 `unregister` | 8 |
| 5.5 메뉴바 진입점 | 아이콘 말고 다른 진입점이 필요한지는 계획 4에서 정함 | v1은 다른 진입점을 만들지 않고, 첫 실행 알림과 "이미 실행 중" 알림에 `≪` 위치를 적음 | 계획 2–4 정리(S1) |
| 6.1 구성 | `agent-pet`, `hook`, `status` | `agent-pet serve`(UI 없이 엔진만, 개발·확인용) 추가 | 계획 2–4 정리(S11) |
| 6.2 hook 처리 시간 제한 | 연결과 응답 타임아웃 약 100ms | 합친 마감, 계획 2 내부 마감 90ms(100ms 마감의 최악 110.5ms) | 계획 2–4 정리(S2) |
| 6.3 `/clear`와 에이전트 pid | `CLAUDE_PID`가 같으면 새 id로 옮김 | hook 명령이 셸을 거치므로 hook 부모는 셸. 앱이 세션마다 에이전트 pid를 정해 `/clear`, 헤드리스 판별의 부모 argv, 끝난 세션 정리에 씀 | 계획 2–4 정리(S3, C1) |
| 6.3 첫 프롬프트 때 시작 | Codex·Copilot은 첫 프롬프트 때 시작 | Copilot은 처음 보는 `sessionId`로 펫을 만들지 않으므로 세션 도중에 켜진 앱은 다음 프롬프트 때 펫을 만듦 | 계획 2–4 정리(S3) |
| 6.3 턴 끝·시간 기반 복귀 | 시간 값은 계획 2에서 정함 | Stop은 완료(약 3초), `Interrupt`는 바로 Idle. 시간 값 Claude Code·Codex 120초/30분/30분, Copilot·Gemini 60초/10분/10분 | 계획 2–4 정리(S3) |
| 6.5 펫 폴더 | `idle.png/.json`, 파일 이름은 계획 3에서 정함 | `pet.toml` 키, `<상태>.png`(color 층), `<상태>.glow.p0–p7.png`, `<상태>.json`, 공용 이펙트는 합성 시트 한 장 | 계획 2–4 정리(S4) |
| 6.6 클릭 통과 | `set_cursor_hittest` 토글 | 창이 클릭을 받을지 토글(winit 창은 `set_cursor_hittest`, NSPanel은 `setIgnoresMouseEvents`). 포커스 항목의 해결 문구는 계획 4 Task 6 통과 뒤 붙임 | 계획 2–4 정리(S5) |
| 6.7 구조 | `src/core` 등 한 crate 구조, `interprocess` 같은 IPC 크레이트 | crate 7개(`pet-core`, `pet-git`, `pet-ipc`, `pet-agents`, `pet-engine`, `pet-render`, `app`), IPC는 std Unix 소켓 | 계획 2–4 정리(S6) |
| 6.8 설치 시점(Codex) | `Source`가 agent-pet인 hook만 신뢰 | 앱을 옮겨 명령이 바뀌면 다시 신뢰해야 하고, 다시 설치하면 안내를 알림창으로 다시 보여 줌 | 계획 2–4 정리(S7) |
| 6.9 설정과 데이터 | 설정 항목 5개, 네트워크 통신 없음 | 무시 목록·새 버전 확인·첫 실행 완료 여부 추가, 모르는 키 보존. 네트워크는 새 버전 확인만 | 계획 2–4 정리(S8) |
| 8-5 별도 클론 | 특정 도구 이름을 들어 worktree를 쓰는 이유를 설명 | "병렬 에이전트 도구들이 대개 worktree를 쓰기 때문" | 계획 2–4 정리(S12, M12) |
| 9.2 배포 방식·서명 안내 | 사용자의 다른 프로젝트와 같은 방식, 그 README 문구 참고 | 다른 프로젝트 언급 삭제 | 계획 2–4 정리(S9, C3) |
| 9.2 `/Applications` 밖 실행 | hook을 등록하지 않음 | 로그인 항목도 켜지 않음(임시 경로가 로그인 항목에 등록되지 않게) | 계획 2–4 정리(S9) |
| 9.2 메뉴 항목 이름 | "hook 제거" | "모든 연결 해제" | 계획 2–4 정리(S9) |
| 9.2 릴리스 파이프라인 | 사용자의 다른 프로젝트 `release.yml` 흐름을 따름 | 흐름만 적음(draft 릴리스, 이름 끝 `(beta)`, 다운로드 표) | 계획 2–4 정리(S9, C3) |
| 10 저장소 라이선스 | 사용자의 다른 프로젝트 라이선스를 예로 듦 | "후보: Apache-2.0" | 계획 2–4 정리(S10, C3) |
| 2 목표 6, 3, 6.1–6.3, 6.7, 6.8, 8-6, 8-7 (2026-12-16) | 네 번째 에이전트 Gemini CLI(문서 기준, 수준 "경고 없음") | Antigravity CLI(`agy`). 설치 `~/.gemini/config/hooks.json`의 `busypets` 키, 수준 "전체(경고는 수정 직후)"(PostToolUse `overwriteResult`), 세션 키 `rootConversationId`, 서브에이전트는 `conversationId`가 다른 대화, 루트 Stop(`fullyIdle` true)이 남은 서브에이전트 수를 지움, 헤드리스는 부모 `agy`의 `-p`, IDE·앱 세션도 대상(미실측) | 계획 1 뒤 2026-12-16 실측(agy 1.5.31, `agy -p`)과 공식 문서. Gemini CLI 종료 |
| 6.6 "포커스" (2026-12-16) | 후보 목록(모두 미확인) | 처음부터 `NonactivatingPanel`로 만든 NSPanel + `acceptsFirstMouse` + accessory 정책으로 해결, 시험 결과 | 5 (계획 4 Task 6) |

바꾸지 않은 곳: §8의 7–10항 중 8–10항(방해 금지, 같은 브랜치 이름표, 앱 문구·README 언어)은 실험과 관계없어 그대로다. 7항은 Copilot 인자만 더했다.
