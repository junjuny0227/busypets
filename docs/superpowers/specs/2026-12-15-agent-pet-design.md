# busypets 설계 문서

- 작성일: 2026-12-15
- 상태: 사용자 검토 전 초안. 계획 1(실현 가능성 실험) 결과를 반영했다(2026-12-15). 계획 2–5를 맞춘 뒤 최종 검토(2026-12-15)로 고친 곳도 있다. 바뀐 절 목록은 둘 다 `docs/spikes/01-feasibility.md` 끝의 "스펙 변경" 표에 있다.
- 2026-12-16 변경: Gemini CLI가 종료되고 Antigravity CLI(`agy`)로 바뀌어, v1 연결부의 Gemini CLI를 Antigravity CLI로 바꿨다(사용자 승인). 고친 절: 2 목표 6, 3, 6.1, 6.2, 6.3, 6.7, 6.8, 8-6, 8-7. 근거는 2026-12-16 실측(agy 1.5.31, `agy -p`, 워크스페이스 `.agents/hooks.json`)과 공식 문서 https://antigravity.google/docs/hooks.md?tab=cli 다. 계획 1의 Gemini 관련 문장(문서 기준)은 당시 기록으로 둔다. 같은 날 리뷰 수정으로 6.3(Antigravity Stop이 남은 서브에이전트 수를 지움), 6.8(수준 "전체(경고는 수정 직후)", IDE·앱 세션, 문서 값 fixture)을 더 고쳤다. 같은 날 사용자 범위 실측(Codex·Copilot·Antigravity, 사용자 동의, 계획 2 Task 10·12 Step 0, Task 11 Step 5)으로 6.3(대화형 Codex의 에이전트 pid, Antigravity Esc 취소), 6.8(Antigravity 표 행과 설치 시점의 세 에이전트), 8-6(Codex·Antigravity 판별)을 더 고쳤다.
- 2026-12-16 변경(2): 펫을 누르면 그 에이전트가 도는 창을 앞으로 가져오는 기능을 v1에 넣었다(사용자 결정, 전준연). 세션 정보 말풍선은 클릭이 아니라 펫 몸 위에 커서를 올렸을 때 뜬다. 고친 절: 2 목표 7과 비목표, 6.6(클릭·호버 동작, 6.6.1 클릭으로 창 가져오기). 터미널마다 창을 찾는 방법은 아직 재지 않았다(미확인). 계획 4 Task 7a Step 0에서 잰다.
- 2026-12-16 변경(3): 계획 4 Task 7a Step 0 실측(실행자가 CLI·AppleScript로, cmux·iTerm2·Terminal.app·Orca)과 구현으로 6.6.1을 고쳤다: cmux는 CLI 대신 AppleScript, 식별 키 목록(`ORCA_TERMINAL_HANDLE`, `__CFBundleIdentifier` 추가)과 비밀값 제외, 터미널 판단 차례, 앱 활성화 방식, 대화형 Codex의 tty 규칙. 남은 미확인은 VS Code·Cursor와 Orca 밖에서 부르는 `orca terminal switch`다. 근거는 계획 4 "확인 기록"과 "변경 기록" 2026-12-16 Task 7a 행.
- 2026-12-16 변경(4): 완료를 3초 일시 표시에서 "사용자가 확인할 때까지"로 바꿨다(사용자 결정, 전준연). 고친 절: 5.3 상태 표의 완료 행, 6.3 턴 끝과 "완료 확인".
- 2026-12-16 변경(5): "설정…"이 `config.toml`을 텍스트 편집기로 여는 대신 macOS 설정 창(일반·에이전트·고급 탭)을 열고, 메뉴에는 자주 쓰는 항목(세션, 펫 숨기기, 방해 금지, 새 버전, 설정…, 종료)만 남겼다(사용자 결정, 전준연). 고친 절: 2 목표 5, 5.2, 5.5, 6.8(기능 수준, 설치 시점), 6.9, 8-4, 9.2(로그인 항목, 모든 연결 해제, 업데이트, hook 상태).
- 2026-12-16 변경(6): 사용자 결정(2026-12-16, 전준연)과 그 뒤 밤 작업(2026-12-17)으로 고쳤다. ① 펫을 끌어 옮긴다(6.6). ② 펫 종류에 고양이·강아지·헬로키티·쿠로미 초안을 더했다(2 목표 4, 5.1, 5.3, 6.5. 모두 승인 전, 헬로키티·쿠로미는 © Sanrio라 MIT 밖). ③ Building 패턴을 앱을 다시 열지 않고 적용한다(6.3, 6.9, 8-4). ④ 다른 앱이 앱 데이터 폴더에서 띄우는 에이전트 실행에는 펫을 만들지 않고, 감시만 찾은 세션은 3초 기다린다(6.3, 8-6. 사용자 보고: 펫이 떴다 사라짐). ⑤ Codex 세션 열림 짝짓기와 `/new`·`/resume` 실측(6.3). ⑥ 호버 말풍선 첫 줄의 `도구: 명령`(6.6), ⌘,는 메뉴가 열린 동안만(5.5, 8-4), 설정 규칙은 OS와 무관한 모델에(6.9). 근거는 계획 4 "변경 기록"과 "확인 기록"의 2026-12-17 행.
- 2026-12-17 변경(7): 사용자 결정(2026-12-17, 전준연). 헬로키티·쿠로미(© Sanrio 캐릭터의 팬 그림)는 공개 저장소와 릴리스에 넣지 않는다. 내장 펫은 슬라임·고양이·강아지 셋이고, 내장 펫 밖의 팩은 사용자 펫 폴더(`<데이터 폴더>/pets/<id>/`)에서 읽는다. 고친 절: 2 목표 4, 5.1, 6.5, 6.9, 8-4.
- 2026-12-17 변경(8): 사용자 결정(2026-12-17, 전준연: "펫은 일단 슬라임만 있는거로 하자"). 내장 펫은 슬라임 하나다. 고양이·강아지 초안(승인 전)은 저장소에서 뺐고, 마지막 전체 판은 커밋 `5b70010`에 있다(되살리는 법은 `art/README.md`). 사용자 펫 폴더와 설정 창 펫 종류 팝업, 슬라임 `held`, `PetAnim::OPTIONAL`은 그대로다. 고친 절: 2 목표 4, 5.1, 5.3, 6.5.
- 2026-12-17 변경(9): 사용자 결정(2026-12-17, 전준연, 추천안). 호버 말풍선을 뺐다. 이름표 끝에 git 브랜치를 붙이고(`<이름> · <브랜치>`, 설정 `tag_branch`), 상태와 마지막 도구·명령은 메뉴바 세션 행에 보인다. 띠 높이는 이름표만 넣으면 되어 보통·보통 212pt → 202pt가 됐다. 고친 절: 2 목표 7, 5.2, 5.5, 6.6, 6.6.1, 6.9, 8-4.
- 2026-12-17 변경(10): 사용자 결정(2026-12-17, 전준연 "진행해"). v0.1부터 Repot 방식의 자동 업데이트를 넣는다: 릴리스의 `latest.json`과 minisign 서명(Apple 서명·공증은 여전히 하지 않음). 앱은 새 버전을 뒤에서 받아 앱에 넣은 공개 키로 서명을 확인한 뒤 풀고, 메뉴 "새 버전 X 설치 후 다시 시작"을 눌러야 바꾼다. 고친 절: 5.5 메뉴, 6.9(네트워크), 8-4 설정 창 일반 탭(이름 "업데이트 자동 확인"), 9.2 서명과 업데이트. 근거와 실행 기록은 계획 5 Task 4a.
- 2026-12-22 변경(11): 사용자 결정(2026-12-22). 내장 펫에 우파루파(`axolotl`)를 더해 슬라임과 둘이 됐다(이 저장소에서 새로 디자인한 캐릭터, MIT. 기본값은 그대로 슬라임). 이름표 높이가 펫 키를 따른다. 고친 절: 2 목표 4, 5.1, 5.2, 6.5.
- 2026-12-22 변경(12): 사용자 결정(2026-12-22, "승인"). 내장 펫에 레서판다(`redpanda`), 목도리 펭귄(`penguin`), 꼬마 용(`dragon`)을 더해 다섯이 됐다(이 저장소에서 새로 디자인한 캐릭터, MIT. 기본값은 그대로 슬라임). 레서판다와 펭귄은 에이전트 색을 스카프·목도리와 외곽선에만 쓴다. 고친 절: 2 목표 4, 5.1, 6.5.
- 2026-12-22 변경(13): 사용자 결정(2026-12-22). Idle 펫이 더 자주, 더 멀리 걷는다(8–20초, 16–40pt → 6–15초, 20–80pt). 고친 곳: "펫 배치" 항목.
- 2026-12-22 변경(14): 사용자 결정(2026-12-22). 소리 알림과 "기다리는 에이전트로 가기"를 더했다(설계 `2026-12-22-sound-and-jump-design.md`). 고친 절: 5.5, 6.3, 6.6.1, 6.9, 8-4.
- 2026-12-22 변경(15): 사용자 결정(2026-12-22, "24시간 너무 길어"). 새 버전을 1시간마다 확인하고 메뉴에 "업데이트 확인"을 더했다. 고친 절: 5.5, 6.9, 9.2.
- 이름: `busypets`(2026-12-15 사용자 결정). 처음 쓰던 임시 이름 `agent-pet`은 같은 이름의 오픈소스(MoraLin/agent-pet, ntd4996/agentpet)와 겹쳐 바꿨다. 사용자는 이름의 중심을 충돌 감지가 아니라 에이전트 상태 표시(바쁨, 기다림, 끝남)에 두기로 했다. 이 문서 파일 이름은 기존 참조를 지키려고 그대로 둔다

## 1. 의도와 이유

개인 장난감으로 Rust로 바이브코딩해서 만들되, 다른 개발자도 설치해서 쓸 만한 도구를 만든다.

AI 코딩 에이전트(Claude Code 등) 상태에 반응하는 데스크톱 펫은 이미 많다. Clawd on Desk(약 6.9k 스타, Electron), AgentPet(약 410 스타, Swift) 등이 세션 상태 표시, 권한 요청 알림, 서브에이전트 표시까지 이미 한다. 그래서 이 프로젝트의 차별점은 **에이전트 사이의 관계**다.

- 같은 레포에서 일하는 에이전트들이 **같은 파일이나 같은 함수를 동시에 고치면** 감지한다.
- 펫끼리 **째려보고, 싸우고, 번개를 맞는** 식으로 보여준다.
- 해당 **에이전트에게도 경고 메시지를 넣어** 스스로 피해 가게 한다.

기존 도구들은 worktree로 격리해서 충돌을 피하기 때문에 충돌이 머지할 때에야 드러난다. 머지 전에 미리 겹침을 알려주는 표준 도구는 아직 없다. 이 부분이 실제로 사고를 막아주는 쓸모가 된다.

## 2. 목표, 비목표, 안티골

### 목표 (v1)
1. 에이전트 세션 하나당 펫 한 마리를 화면 아래에 띄운다. 전체화면 앱을 포함한 **모든 창 위에 항상** 보인다. 펫 픽셀이 아닌 곳의 클릭은 아래 창으로 통과시킨다.
2. 에이전트 상태를 펫 동작으로 보여준다 (§5.3 상태표).
3. 같은 레포 안에서 겹치는 수정을 3단계로 감지하고, 펫 반응과 에이전트 경고로 알린다. **수정을 막지는 않는다.**
4. 펫 종류를 계속 늘릴 수 있는 구조로 만든다. 지금 내장 펫은 슬라임, 우파루파, 레서판다, 목도리 펭귄, 꼬마 용이다(2026-12-22 사용자 결정, §5.1). 내장 펫 밖의 펫은 사용자 펫 폴더로 더한다(§6.5).
5. 메뉴바 아이콘과 메뉴로 상태를 확인하고, 메뉴의 "설정…"이 여는 설정 창에서 설정한다.
6. **여러 코딩 에이전트를 지원한다.** v1은 Claude Code, Codex CLI, Antigravity CLI, Copilot CLI다(사용자 결정: B. 처음 고른 Gemini CLI는 2026-12-16 종료되어 그 후속인 Antigravity CLI로 바꿨다). 그 뒤 Clawd on Desk처럼 하나씩 늘린다(§6.8).
7. 펫을 누르면 그 에이전트가 도는 창(터미널 탭, 편집기 창)을 앞으로 가져온다(2026-12-16 사용자 결정, §6.6.1). 세션 세부(상태, 마지막 도구·명령)는 메뉴바 세션 행에 있다(2026-12-17 사용자 결정으로 호버 말풍선을 뺐다, §5.5).

### 비목표 (v1에서 하지 않음)
- Windows와 Linux 지원. 코드 구조만 대비한다 (§6.7).
- v1의 4개 외 에이전트(Cursor, opencode, Kiro, Qwen, Pi, Hermes 등) 지원. 구조만 준비하고 v1.x에서 하나씩 추가한다.
- 펫에서 권한 요청을 직접 허용하거나 거부하는 기능.
- 충돌하는 수정을 막는 기능 (사용자가 C안 대신 B안을 고름).
- 원격 승인, 모바일, 토큰 사용량 대시보드.

### 안티골 (작동은 해도 이렇게 되면 실패)
- 무거운 앱. 웹뷰를 쓰거나, 가만히 있을 때도 CPU를 계속 잡아먹으면 실패다. 하루 종일 켜두는 앱이다.
- 잘못된 충돌 경고를 남발해서 에이전트 작업을 방해하면 실패다.
- 펫이 클릭을 가로채 사용자 작업을 방해하면 실패다.
- hook 때문에 에이전트가 느려지거나, 앱이 꺼져 있을 때 에이전트가 오류를 내면 실패다.
- 픽셀아트 품질이 낮으면 실패다. 사용자가 초기 목업을 보고 "퀄리티가 너무 낮다"고 지적했다. 기준은 pixelfx 슬라임 수준이다.
- 사용자 코드나 대화를 외부로 보내면 실패다. 전부 로컬에서 처리한다.

## 3. 제약

- **플랫폼**: macOS 먼저.
- **언어**: Rust. 사용자의 처음 목표가 "Rust로 만들기"다.
- **에이전트 연동**: 각 에이전트가 공식 제공하는 hook을 쓴다. Codex CLI는 `hooks.json`/`config.toml`, Antigravity CLI는 `hooks.json`(사용자 범위 `~/.gemini/config/hooks.json`), Copilot CLI는 `hooks.json`이다. 설정 위치, 이벤트 이름, payload, 출력 형식은 에이전트마다 다르므로 **빌더는 v1의 4개 에이전트 모두 현재 문서와 실제 동작을 확인한다.** Claude Code에서 쓰는 이벤트는 SessionStart, SessionEnd, UserPromptSubmit, PreToolUse, PostToolUse, PostToolUseFailure, Notification, PermissionRequest, SubagentStart, SubagentStop, Stop, PreCompact다. **빌더는 구현 전에 현재 Claude Code hooks 문서에서 각 이벤트의 존재 여부와 payload 필드를 확인해야 한다.** 특히 PermissionRequest, SubagentStart, PostToolUseFailure와, PreToolUse의 컨텍스트 주입 방식(`additionalContext` 등)을 확인한다. 참고로 Clawd on Desk가 이 이벤트들을 쓰고 있다.
  - 계획 1에서 확인했다(Claude Code 2.1.347, Codex CLI 0.177.4, Copilot CLI 1.0.51. Gemini CLI는 설치하지 않아 문서 기준이었고, 2026-12-16 Antigravity CLI로 바뀌었다. Antigravity CLI는 agy 1.5.31로 실측했다, §6.8). 12개 모두 있다. 여기에 `Interrupt`(Esc로 턴을 끊으면 Stop 대신 온다)를 더해 쓴다. 에이전트별 대응은 §6.8 표, 근거는 `docs/spikes/01-feasibility.md` 질문 1–3이다.
- **hook은 빨라야 한다**: 에이전트의 모든 도구 호출마다 실행된다. 앱이 꺼져 있거나 응답이 없으면 즉시(약 100ms 안에) 아무 출력 없이 종료 코드 0으로 끝낸다.
- **아트**: pixelfx(https://github.com/patch-gg/pixelfx, MIT, Copyright Patch, Hugo Duprez)로 만든다. NOTICE에 출처를 남긴다. 스프라이트 시트는 개발할 때 Node로 미리 굽고, 실행할 때는 Node가 필요 없다.
- **Linux Wayland**: 창 위치 지정과 항상 위에 두기가 막혀 있다. 나중에 Linux를 지원해도 X11 먼저, Wayland는 되는 데스크톱만 지원한다.

## 4. 접근 방식 (검토한 안과 선택)

| 안 | 내용 | 장점 | 단점 |
|---|---|---|---|
| **1. 순수 Rust 네이티브 (선택)** | `winit` 창 + 스프라이트 직접 그리기 + `objc2`로 macOS 창 설정 | 수 MB 바이너리, 낮은 CPU와 메모리, 전부 Rust | 말풍선이나 설정 UI를 직접 그려야 함 |
| 2. Tauri | Rust 코어 + 웹뷰 캔버스, pixelfx JS를 실시간 실행 | UI 만들기 쉬움, 이펙트를 미리 굽지 않아도 됨 | 웹뷰 메모리 수십~100MB, Rust 비중이 작아짐 |
| 3. Rust + Swift | Rust 두뇌 + Swift 오버레이, 소켓 통신 | macOS 창을 다루기 가장 쉬움 | 언어 두 개, 처음 목표와 어긋남 |

**1안을 고른 이유**: 펫을 그리는 일은 시트에서 프레임을 잘라 붙이는 것뿐이라 웹뷰가 필요 없다. 늘 켜두는 앱이라 가벼움이 가장 중요하다. Windows와 Linux 확장성은 1안과 2안이 같다. 같은 OS 창 제약을 받기 때문이다.

## 5. 사용자가 정한 것

### 5.1 펫
- 첫 펫은 **슬라임**이다. pixelfx `critters/slime` 기반이다.
- 펫 종류는 **많을수록 좋다**. 계속 추가할 수 있어야 한다 (§6.5 펫 팩).
- 에이전트마다 색을 다르게 한다. 같은 슬라임을 팔레트만 바꿔서 쓴다.
- 펫 종류(2026-12-16 사용자 결정, 2026-12-17 두 번, 2026-12-22 한 번 고침, 전준연): 내장 펫은 슬라임(`slime`, 기본), 우파루파(`axolotl`), 레서판다(`redpanda`), 목도리 펭귄(`penguin`), 꼬마 용(`dragon`)이다(뒤의 넷은 2026-12-22). 설정 창 일반 탭의 펫 종류에서 고르고, 모든 펫이 하나의 종류를 함께 쓴다. 사용자 펫 폴더(§6.5)의 팩도 같은 목록에서 내장 펫 다음에 고른다(사용자 팩이 없으면 목록에는 내장 펫만 있다). 2026-12-17에 그린 고양이(`cat`)·강아지(`dog`) 초안(승인 전)은 뺐고 커밋 `5b70010`에서 되살릴 수 있다.
- 헬로키티·쿠로미(© Sanrio 캐릭터의 팬 그림, MIT로 낼 수 없음)는 공개 저장소와 릴리스에 넣지 않는다(2026-12-17 사용자 결정, 전준연). 그림과 소스는 저장소 밖에 두고, 쓰려면 팩 폴더를 사용자 펫 폴더에 넣는다(개인 사용, §6.5).

### 5.2 화면에 띄우는 방식
- 전체화면 앱을 포함해 **모든 창 위에 항상** 띄운다.
- 펫은 화면 아래를 따라 지낸다. 크기는 설정 창의 **펫 크기**(작게·보통·크게 = 픽셀 1·2·3배율, 높이 약 30·60·90pt)로 고르고 기본은 보통(약 60pt, 목업에서 이의가 없던 크기)이다. 픽셀 그림이 흐려지지 않게 정수 배율만 쓴다(2026-12-16 사용자 결정).
- 이름표 글자는 설정 창의 **글자 크기**(작게·보통·크게)로 고르고, 펫 크기와 따로다(2026-12-17부터 이름표에만 쓴다. 호버 말풍선을 뺐다). 비트맵 글꼴 Galmuri11(줄 높이 16px)을 1·2·3배로 그린다(줄 높이 16·32·48pt). 보통(2배)이 그전 모습이다(2026-12-16 사용자 결정).
- 두 크기 모두 고르면 바로 바뀌고(다시 시작하지 않음) `config.toml`에 남는다(§6.9).
- **이름표는 기본으로 켠다**. 설정 창에서 켜고 끌 수 있다.
- 이름표 규칙 (제안, 이의 없음):
  - 그 레포에 에이전트가 하나뿐이면 레포 이름 (`infra`)
  - 같은 레포에 에이전트가 둘 이상이면 레포 › 브랜치 (`api-server › feat-login`). 브랜치는 git 브랜치 기준이다.
  - git이 아닌 폴더면 폴더 이름
  - 이름표끼리 겹치면 위아래로 엇갈려 쌓는다.
  - 이름표 높이는 펫 키를 따른다(2026-12-22 사용자 결정): 그 펫이 지금 하는 자세의 머리(`anchors.head`) 바로 위에 두고, 웅크린 자세에서도 idle 머리보다 낮추지 않는다(머리 위 이펙트를 가리지 않게). 줄 엇갈림은 펫마다 자기 높이에서 센다.
  - 도구 종류(claude, codex)는 이름표에 넣지 않고 메뉴에만 표시한다.
  - **이름표 끝에 git 브랜치를 붙인다**(2026-12-17 사용자 결정, 전준연): `<이름> · <브랜치>`(예 `Developer · main`). git이 아닌 폴더면 이름만, detached HEAD는 `(detached)`다. 위 규칙으로 이미 `레포 › 브랜치`인 이름표는 브랜치를 다시 붙이지 않고 구분자만 ` · `로 바꾼다(`busypets › main (claude)` → `busypets · main (claude)`). 설정 창의 "이름표에 브랜치 표시"(`tag_branch`, 기본 켬)로 끄면 위 규칙 그대로다. 규칙은 `overlay_view::tag_with_branch` 한 곳에 있다. 이름표가 길어져도 줄 배치(최대 3줄)와 `…` 자르기는 그대로다.

### 5.3 상태
사용자가 고른 상태(Idle, Thinking, Typing, Building, Juggling, Conducting)에, 제안한 승인 대기, 완료, 에러, 충돌을 더했다. 사용자가 이 표를 확인했다.

| 상태 | 들어가는 조건 | 슬라임 동작 |
|---|---|---|
| Idle | 활동 없음 | 말랑하게 숨 쉬다 가끔 깡충 |
| Thinking | UserPromptSubmit 직후, 도구 사이(PostToolUse 후), Read/Grep/Glob 같은 읽기 도구 | 머리 위 생각 표시 |
| Typing | PreToolUse의 Edit, Write, MultiEdit, NotebookEdit | 노트북 앞에서 타닥타닥 |
| Building | PreToolUse의 Bash 명령이 빌드나 테스트 패턴과 맞을 때 (§6.3) | 망치질 |
| Juggling | 살아 있는 서브에이전트 1개 | 공(작은 슬라임) 튕기기 |
| Conducting | 살아 있는 서브에이전트 2개 이상 | 지휘봉을 흔들며 작은 슬라임들 지휘. 작은 슬라임 수 = 서브에이전트 수 |
| 승인 대기 | 에이전트의 승인 대기 이벤트(§6.8 표: Claude Code·Codex는 PermissionRequest, Copilot은 `notification(permission_prompt)`) | 느낌표를 띄우고 마우스 커서 쪽으로 다가감 |
| 완료 | Stop(에이전트별 응답 완료 이벤트) | 점프하며 반짝 한 번, 그 뒤 사용자가 확인할 때까지 반짝임을 남긴다(§6.3 "완료 확인"). 확인하면 Idle |
| 에러 | PostToolUseFailure(에이전트별 도구 실패, §6.8 표. Codex에는 없다) | 찌그러짐과 머리 위 별(약 3초) |
| 충돌 | 충돌 감지기 (§6.4) | 1단계 째려보기, 2단계 싸우기, 3단계 번개 |

- 표의 동작은 슬라임 기준이다. 다른 펫 종류(§5.1, 지금은 사용자 펫 폴더의 팩)도 같은 17개 상태를 자기 모습으로 그린다(생각 구름, 노트북, 망치, 공, 지휘봉, 느낌표 등 연출은 같다). 상태와 따로, 끌어 옮기는 동안의 잡힌 모습 `held`가 있다(2026-12-17, §6.5·§6.6).
- Clawd on Desk에서 "Building"은 "세션 3개 이상 작업 중"이라는 뜻이다. 우리는 펫이 에이전트마다 따로 있으므로 "빌드나 테스트 명령 실행 중"으로 새로 정의했다.
- 나중에 넣을 후보: 잠자기(오래 활동 없음), 청소하기(PreCompact).
- 끊긴 턴: Esc나 Ctrl+C로 끊으면 Stop이 오지 않는다(Claude Code·Codex는 `Interrupt`만, Copilot은 아무 이벤트도 없다). 펫이 Typing이나 승인 대기에 머물지 않도록 §6.3의 턴 끝 규칙과 시간 기반 복귀를 따른다.

### 5.4 충돌
- 같은 레포에서 일하는 에이전트끼리만 따진다. 다른 worktree든 같은 폴더든 포함한다.
- 3단계로 반응한다. 같은 파일이면 째려보고, 같은 함수면 싸우고, 머지 충돌이 확실하면 번개를 맞는다.
- **B안**: 펫으로 보여주고, 에이전트가 파일을 고치기 직전에 경고 메시지를 넣는다. 막지는 않는다.

### 5.5 메뉴바
목업에서 확인했다. 메뉴바에는 작은 슬라임 아이콘, 에이전트 수, 충돌 배지(`⚔ 1`)를 표시한다. 메뉴 구성은 다음과 같다.
- 충돌 카드: 레포, 파일 › 함수, 양쪽 에이전트, "경고 보냄 · N분 전"
- 에이전트 목록: 색 점, 도구 · 이름 · 브랜치, 상태와 세부 내용(예: `Typing · Bash: cargo test`, `승인 대기 · 0:42`)
- 기다리는 에이전트로 가기(⇧⌥⌘P, §6.6.1), 펫 숨기기(⌥⌘P), 방해 금지(30분), 새 버전 x.y.z 설치 후 다시 시작(받아서 검증까지 끝났을 때만. 앱이 스스로 바꿀 수 없으면 대신 새 버전 x.y.z 있음, §9.2), 업데이트 확인(확인하는 동안과 설치할 새 버전이 준비된 뒤에는 누를 수 없거나 보이지 않는다), 설정…(⌘,. 메뉴가 열려 있을 때만 듣는다. 기본 메뉴가 없는 accessory 앱이라 전역 단축키가 아니다), 종료. 메뉴에는 자주 쓰는 항목만 둔다. 펫 종류, 펫 크기, 글자 크기, 에이전트 연결, 이름표 표시, 이름표에 브랜치 표시, 충돌 경고, 로그인 시 실행, 새 버전 확인, Building 패턴, 충돌 무시 목록은 설정 창(§8-4)에 있다(2026-12-16 사용자 결정, 전준연)
- 메뉴바는 `tray-icon`으로 만든다. 열린 메뉴의 행 내용은 바로 갱신되지만, 행 수가 바뀌는 변경(세션 생김·끝남)은 메뉴를 닫은 뒤 반영한다. 다시 만들면 열린 메뉴가 닫혔기 때문이다(2026-12-16, 계획 4 Task 8 화면 확인).
- 에이전트 목록 행은 `<agent id> · <이름표> · <브랜치> — <세부>`이고 이름표의 ` (agent)` 접미사는 빼며, 색 점은 체크 표시 열에 그린다(2026-12-16, 같은 확인). 브랜치는 §5.2 이름표 규칙과 같고(`(detached)`, git이 아니면 없음) `tag_branch` 설정과 관계없이 늘 붙인다.
- 세부(2026-12-17 사용자 결정, 전준연. 호버 말풍선 첫 줄이 하던 일): `<상태>`, 승인 대기면 ` · 기다린 시간`, 확인 전 완료면 ` · 확인 전`, 마지막 도구가 있으면 ` · <도구>: <명령>`(도구만이나 명령만이면 그것만, 32자에서 `…`, 줄바꿈은 공백). 상태 이름에는 지휘 수(`Conducting (3)`)와 충돌 단계(`충돌 (2단계)`)가 붙는다. 예: `Typing · Bash: cargo test`, `승인 대기 · 1:05 · apply_patch`, `완료 · 확인 전`. 행 글은 `menu_model::session_text`·`session_detail`(OS와 무관)이 만들고, 메뉴가 열린 동안에도 위 규칙대로 제자리에서 바뀐다.
- **노치가 있는 맥(macOS 27)에서는 메뉴바 아이콘이 메뉴바 오버플로(`≪` 단추) 안에 숨는다.** 펼쳐도 시간이 지나면 다시 접힌다. 첫 실행 안내에 "아이콘이 안 보이면 메뉴바의 `≪`를 누르세요"를 넣는다. v1은 아이콘 말고 다른 진입점을 만들지 않는다. 대신 첫 실행 알림과, 앱이 이미 실행 중일 때 다시 열면 뜨는 "이미 실행 중" 알림에 `≪` 위치를 적는다(계획 4 Task 9, 11). 사용해 보고 불편하면 다시 정한다.

### 5.6 구현 방식
1안(순수 Rust 네이티브)으로 하고, 처음부터 공통 코드와 플랫폼 코드를 나눈다.

## 6. 설계

### 6.1 구성
바이너리 하나에 하위 명령을 둔다.

```
busypets              # 메뉴바 앱 실행 (기본)
busypets hook --agent <id> [--event <이름>]  # 각 에이전트의 hook에서 호출. stdin JSON을 앱으로 전달 (id: claude, codex, antigravity, copilot). Copilot은 payload에 이벤트 이름이 없어 --event로 넘긴다
busypets status       # 앱 실행 여부, hook 설치 여부, 세션 목록 (문제 해결용)
busypets serve        # UI 없이 엔진만 띄우고 snapshot을 JSON 줄로 출력 (개발·확인용)
# hook 등록과 제거는 앱이 한다 (§9.2). 실행 파일은 OS별 설치 파일 안에 들어 있다.
```

앱 프로세스 안의 구성 요소는 다음과 같다.
- **이벤트 서버**: 로컬 소켓(macOS는 Unix 소켓)으로 hook 이벤트를 받는다.
- **세션 추적기**: 세션별 상태 머신, 레포와 브랜치 식별, 서브에이전트 수
- **충돌 감지기**: §6.4
- **렌더러**: 오버레이 창, 펫 이동과 애니메이션, 이름표
- **메뉴바**: 아이콘과 메뉴

### 6.2 hook 처리 (`busypets hook`)
- stdin으로 hook JSON을 받아 앱 소켓으로 보낸다. 연결과 응답을 합친 마감은 짧게 잡는다. 계획 2는 내부 마감을 90ms로 정했다(응답 없는 앱에서 100ms 마감의 최악이 110.5ms였다). 그래서 프로세스 시작과 종료를 포함해도 약 100ms 안에 끝난다.
- 대부분의 이벤트는 보내고 끝낸다(출력 없음).
- **수정 직전 이벤트이면서 도구가 파일 수정일 때만**(Antigravity는 예외로 수정 직후, 아래 표) 앱에 "이 세션이 이 파일을 고쳐도 되나"를 묻는다. 충돌이 있으면 **그 에이전트가 받아들이는 형식으로** 경고 컨텍스트를 출력한다. 경고만 하고 막지는 않는다. 경고를 넣을 수 없는 에이전트는 아무것도 출력하지 않는다. 에이전트별 형식(계획 1 질문 2에서 실측, 모두 종료 코드 0과 stdout):

  | 에이전트 | 이벤트, 대상 도구 | 출력 |
  |---|---|---|
  | Claude Code | `PreToolUse`, `Edit`·`Write`·`MultiEdit`·`NotebookEdit` | `{"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"<경고>"}}` |
  | Codex CLI | `PreToolUse`, `apply_patch` | Claude Code와 같다 |
  | Copilot CLI | `preToolUse`, `edit`·`create` | `{"additionalContext":"<경고>"}`. 레퍼런스 표에는 없고 changelog에만 있는 필드라 Copilot 버전이 바뀌면 다시 확인한다 |
  | Antigravity CLI | **예외: 수정 직후** `PostToolUse`, `edit_file`·`write_file` | `{"overwriteResult":"<원래 result>\n\n<경고>"}`. 도구 결과 뒤에 경고를 붙여 돌려준다. `PreToolUse`의 `{"decision":"allow","reason":…}`는 에이전트에게 보이지 않았다(2026-12-16 실측). 그래서 경고는 수정 직전이 아니라 수정 직후에 닿는다 |

  - Antigravity는 `PreInvocation`의 `{"injectSteps":[{"systemMessage":{"systemMessage":"<경고>"}}]}`도 에이전트가 원문을 인용했다(2026-12-16 실측). 모델 호출마다 오는 이벤트라 파일 수정에 묶이지 않아 경고에는 쓰지 않는다.

  - `permissionDecision` 같은 허용·거부 값은 넣지 않는다. 넣지 않으면 에이전트의 평소 권한 흐름이 그대로 간다.
  - Codex는 경고를 머리글 없는 developer 메시지로 받으므로 문구는 반드시 `⚠ busypets:`으로 시작한다. 실제 파일·함수 이름이 정확해야 에이전트가 경고를 자기 일과 연결한다.
- 앱이 없거나, 타임아웃이 나거나, 오류가 나면 아무 출력 없이 종료 코드 0으로 끝낸다. stdout 쓰기 오류도 무시한다(닫힌 stdout에서 panic하면 종료 코드가 0이 아니게 되고, Copilot `preToolUse`에서는 0이 아닌 코드가 도구 거절이다). 계획 1 실측 p95: 앱 없음 4.2ms, 정상 4.4ms, 소켓만 남음 3.1ms, 응답 없음 109.2ms.
- 같은 (세션 쌍, 파일 또는 함수)에 대한 경고는 10분에 한 번만 보낸다. 경고를 남발하지 않기 위해서다.
- 경고 문구 예시는 다음과 같다. 언어는 에이전트가 이해하기 쉬운 영어 또는 한국어 중 빌더가 정한다.
  > ⚠ busypets: Another agent is editing the same function. codex · fix-session (worktree fix-session) is changing `verify_token()` in src/auth.rs. A merge conflict is likely. Narrow your change or check their diff first (`git diff main...fix-session -- src/auth.rs`).

### 6.3 세션 식별과 상태
- 세션 키는 (에이전트 id, 그 에이전트의 세션 id)다. 서로 다른 에이전트의 세션 id가 겹쳐도 구별된다.
- 세션의 `cwd`에서 다음을 구한다.
  - 레포 루트: `git rev-parse --show-toplevel`
  - **같은 레포인지 묶는 기준**: `git rev-parse --git-common-dir`. worktree가 달라도 같은 레포로 묶인다.
  - 브랜치: `git rev-parse --abbrev-ref HEAD`
- 상태 우선순위(높은 것이 보임): 충돌 > 승인 대기 > 에러(일시) > 완료(일시) > Conducting/Juggling > Building > Typing > Thinking > Idle
- Building 판단 패턴의 기본값: `cargo (build|test|check|clippy)`, `(npm|pnpm|yarn|bun) (run )?(build|test)`, `make`, `go (build|test)`, `pytest`, `gradle`, `mvn`, `xcodebuild`, `swift (build|test)`. 설정에서 바꿀 수 있다. 바꾼 패턴(설정 창이나 손으로 고친 `config.toml`)은 앱을 다시 열지 않아도 다음 이벤트부터 쓴다. 지금 펫 상태는 다시 분류하지 않는다. 틀린 정규식이 하나라도 있으면 앞의 패턴 목록을 그대로 쓰고(일부만 적용하지 않음) 로그에 남긴다. 비우면 기본 패턴이고, 앱 시작 때 목록이 틀렸으면 기본 패턴이다(2026-12-17).
- 서브에이전트 수는 에이전트마다 다르게 센다(계획 1 질문 1).
  - Claude Code·Codex: SubagentStart에서 본 `agent_id` 집합. 모르는 `agent_id`의 SubagentStop(예: `/compact` 요약기)은 무시한다. Stop이 와도 열린 `agent_id`가 남아 있으면 Juggling/Conducting을 유지한다(background 서브에이전트).
  - Copilot: `subagentStart`/`subagentStop`에 id가 없으므로 세션마다 열린 `task` 호출 수(`preToolUse(task)` +1, `postToolUse(task)` −1)로 센다. `mode: background` 서브에이전트는 끝 이벤트가 없어 잡히지 않는다.
  - Antigravity: 서브에이전트 전용 이벤트가 없다. `invoke_subagent` 도구는 서브에이전트를 만들자마자 끝나므로(2026-12-16 실측) 그 짝으로 세지 않는다. 대신 서브에이전트 대화의 이벤트는 자기 `conversationId`와 최상위 대화의 `rootConversationId`를 함께 싣는다(최상위 대화에서는 둘이 같다). 그래서 세션 키는 `rootConversationId`로 잡고, `conversationId`가 다른 SessionStart/Stop을 SubagentStart/Stop으로 보며 그 안의 도구 호출은 부모 펫에 넣는다(새 펫을 만들지 않는다). 루트 Stop은 `fullyIdle`이 true일 때(모든 비동기 작업이 끝남, 공식 문서)만 응답 완료로 보므로, 그 Stop에서 남은 서브에이전트 수를 지운다. Stop 없이 끝난 서브에이전트(kill, 취소)가 남지 않게 하기 위해서다(계획 2 `TrackerConfig.stop_clears_subagents`). 다른 에이전트의 Stop은 서브에이전트 수를 지우지 않는다(background 서브에이전트).
- 서브에이전트 안의 도구 호출은 부모 세션의 펫 상태에 넣는다. Claude Code·Codex는 부모 `session_id` + `agent_id`로 온다. **Copilot은 `sessionId`가 `call_…` 값으로 온다.** 처음 보는 `sessionId`로는 절대 펫을 만들지 않고, 같은 `cwd`에서 열린 `task` 호출이 있는 Copilot 세션에 붙인다(여럿이면 가장 최근 것).
- 같은 `session_id`의 SessionStart(`resume`, `compact`)는 기존 펫을 그대로 쓴다. Claude Code `/clear`는 SessionEnd(`clear`, 옛 id) 바로 뒤 SessionStart(`clear`, 새 id)가 오고 hook env의 `CLAUDE_PID`가 같다. 이때 펫을 새로 만들지 않고 새 id로 옮긴다. 등록하는 hook 명령은 셸(`… || true`, §8-7)을 거치므로 hook의 부모 프로세스는 셸이다. 앱은 세션마다 한 번 에이전트 pid를 정한다(Claude는 `CLAUDE_PID`, 그 밖은 부모가 셸이면 그 부모). `/clear` 이어 붙이기, 헤드리스 판별의 부모 argv, 끝난 세션 정리는 이 pid를 쓴다. 대화형 Codex(TUI 0.178)는 hook을 TUI가 아니라 여러 세션이 함께 쓰는 `codex app-server` 데몬이 띄우므로 에이전트 pid가 그 데몬이다. 데몬은 TUI가 끝나도 남으므로 이 데몬 pid로는 끝난 세션을 정리하지 않는다(아래 "세션 열림"의 감시가 찾은 Codex 세션만 TUI pid로 정리한다). `codex exec`와 Copilot(대화형·`-p`)의 에이전트 pid는 그 실행 파일이다(2026-12-16 실측).
- **세션 열림**(2026-12-16 사용자 결정, 전준연): Codex·Copilot·Antigravity의 대화형 SessionStart hook은 첫 프롬프트 때 온다. 앱은 세션을 연 순간 각 에이전트가 남기는 파일(Codex `~/.codex/tui-thread-reference-capabilities/<세션 id>`와 그 파일과 짝지은 `codex` TUI 프로세스, Copilot `~/.copilot/session-state/<세션 id>/inuse.<pid>.lock`과 `workspace.yaml`, Antigravity `~/.gemini/antigravity-cli/crashes/crash_<pid>_*.log`)을 2초마다 보고 펫을 먼저 띄운다. 그 뒤 hook 이벤트는 같은 펫으로 간다. Antigravity는 첫 프롬프트 전에 대화 id가 없어 `pid-<pid>` 키로 띄우고, 같은 agy pid의 첫 hook을 그 펫에 이어 붙인다. Antigravity `/clear`는 이벤트가 없고 다음 프롬프트에 새 `conversationId`로 SessionStart가 같은 pid에서 오므로 같은 펫을 이어 쓴다. 앱을 켜기 전에 연 세션과 헤드리스 실행(`-p`, `codex exec`, 명령줄로 거름)에는 이 규칙을 쓰지 않는다.
  - Codex 짝짓기(2026-12-17): 참조 파일은 생긴 차례로 푼다. 파일 직전 10초 안에 시작한 세션 없는 TUI 중 가장 먼저 시작한 것 → 앱을 켠 뒤 시작한 세션 없는 TUI 중 가장 늦은 것(신뢰 창에 머문 TUI) → 세션을 받은 TUI가 없을 때만 앱을 켜기 전 TUI 중 가장 늦은 것 → 세션을 받은 TUI가 하나면 그 TUI 순이다. 가릴 수 없으면 펫을 미리 띄우지 않고 첫 hook에 맡긴다(틀린 pid보다 기다림이 낫다). `exec`·`review`·`login`·`mcp`·`app-server` 같은 TUI가 아닌 하위 명령은 후보가 아니다.
  - Codex `/new`·`/resume`(2026-12-17 실측, 0.178): `/new`는 같은 TUI가 새 참조 파일을 만든다. 같은 TUI의 새 세션은 그 TUI의 펫에 이어 붙어 펫이 하나로 남고(Claude `/clear`와 같음), TUI를 닫으면 나간다. `/resume`은 새 참조 파일을 만들지 않는다. 그래서 `/resume`한 세션이나 어느 TUI인지 가릴 수 없는 세션(앱을 켜기 전 TUI와 세션을 받은 TUI가 함께 있을 때 등)은 첫 프롬프트 hook 때 데몬 pid로 펫이 생기고, 이 펫은 TUI를 닫아도 SessionEnd·조용한 시간 규칙으로만 나간다.
  - 다른 앱이 뒤에서 띄운 에이전트 실행에는 펫을 만들지 않는다(2026-12-17, 사용자 보고: 낯선 이름표의 펫이 떴다 사라짐). cwd가 앱 데이터 폴더(`~/Library/Application Support`, `~/Library/Caches`, `~/Library/Containers`, `~/Library/Group Containers`, `/Library/…` 아래)인 세션은 감시와 hook 모두 헤드리스로 본다. 사람이 그런 폴더에서 일부러 연 에이전트에도 펫이 없다. 감시가 찾은 세션은 3초 동안 에이전트 프로세스가 살아 있을 때만 펫을 띄우고, 그 안에 끝난 실행은 펫을 만들지 않는다. 그 사이 그 세션의 hook이 오면 기다리지 않고 띄운다. 그래서 대화형 세션의 펫은 연 뒤 약 3–5초에 뜬다. 예: Orca가 `~/Library/Application Support/orca/rate-limit-pty-cwd`에서 사용량을 읽으려고 몇 분마다 띄우는 agy(수명 중앙값 3.3초, 2026-12-17 실측).
- **앱을 다시 켤 때**(2026-12-22 사용자 보고: 업데이트로 다시 시작하면 다음 대화 전까지 펫이 없음): 앱은 끝날 때(메뉴 종료, 업데이트 설치) 열린 세션을 데이터 폴더 `sessions.json`(모드 600)에 저장하고, 켤 때 에이전트 프로세스가 그대로 살아 있는(pid와 시작 시각이 같은) 세션의 펫을 같은 색과 상태로 되살린다. 파일은 읽고 지운다. 명령줄은 비밀 값이 있을 수 있어 저장하지 않고, 충돌과 수정 범위도 저장하지 않는다(다음 수정부터 다시 잡는다). 프로세스를 확인하지 않는 세션(대화형 Codex 데몬 pid만 아는 세션)과 앱이 비정상으로 끝난 경우는 전처럼 다음 hook 때 펫이 생긴다.
- **끝난 세션 정리**(2026-12-16): 펫은 SessionEnd를 받거나, 앱이 세션의 에이전트 프로세스가 끝난 것을 확인하면 나간다. 앱은 1초마다 프로세스를 띄우지 않고(`proc_pidinfo`) 확인하며, 두 번 이어서 없거나 시작 시각이 다르면(pid 재사용) 끝난 것으로 본다. SessionEnd가 없는 Antigravity와 탭을 그냥 닫은 세션 때문이다. 대화형 Codex hook의 데몬 pid와 hook 셸 pid는 확인하지 않는다. pid를 모르는 세션은 전처럼 30분 규칙이 맡는다.
- Copilot은 처음 보는 `sessionId`로 펫을 만들지 않으므로(서브에이전트 `call_…` 때문), 앱이 세션 도중에 켜지면 그 세션의 펫은 다음 프롬프트 때 생긴다.
- **턴 끝**: Stop(응답 완료)과 함께 `Interrupt`(Claude Code·Codex의 Esc), SessionEnd도 턴 끝으로 처리해 Typing·Building·승인 대기를 끝낸다. Stop은 완료를 보이고(사용자가 확인할 때까지, 아래 "완료 확인"), `Interrupt`는 완료 없이 바로 Idle로 간다. 열린 도구 호출은 그때 닫는다(Post 이벤트가 오지 않는다). 도구 시작 뒤 Post가 안 올 수도 있으므로(권한 거부, 다른 hook의 차단) `tool_use_id` 짝을 기다리지 않는다.
- **완료 확인**(2026-12-16 사용자 결정, 전준연): 완료는 사용자가 확인할 때까지 남는다. 확인으로 보는 것은 ① 그 펫 클릭, ② 그 세션의 새 프롬프트, ③ 그 세션의 터미널 앱이 앞 앱이 되는 것(그 앱에 확인 안 된 완료 세션이 하나뿐일 때만. 여럿이면 앱 단위로는 어느 탭을 봤는지 모르므로 클릭으로 확인한다)이다. 다시 일을 시작한 이벤트(도구 시작, 서브에이전트 시작, 승인 대기)가 오면 완료는 그대로 끝난다. 30분 동안 확인이 없으면 저절로 Idle이 된다. 화면은 done 애니메이션을 한 번 재생한 뒤 idle 위에 반짝임을 낮은 fps로 얹는다. 에러는 지금처럼 일시(약 3초)다. `pet-core`는 앱이 보내는 "확인" 입력만 받고, 클릭과 앱 전환은 앱이 알아낸다.
- **소리 알림**(2026-12-22 사용자 결정, 설정 `sounds`, 기본 꺼짐): 승인 대기(`Ping`)나 완료(`Glass`)가 새로 시작될 때 macOS에 든 소리를 한 번 낸다. 한꺼번에 여럿이면 승인 대기 하나만 낸다. 앱을 켜기 전에 시작된 것(되살린 세션), 방해 금지나 소리 끔 동안 시작된 것은 울리지 않는다. 펫 숨기기만으로는 조용해지지 않는다. 맨 앞 앱에서 도는 세션이 하나뿐이면 보고 있는 것으로 쳐 울리지 않는다("완료 확인" ③과 같은 까닭으로 여럿이면 울린다). 판단은 `attention.rs`, 재생은 `platform/macos/sound.rs`다.
- **시간 기반 복귀**: 이벤트가 빠지는 경우(Copilot의 Ctrl+C는 이벤트가 하나도 없다)를 위해, 마지막 이벤트 뒤 일정 시간 조용하면 대기 상태로 돌린다. 승인 대기에도 더 긴 상한을 둔다. 시간 값(마지막 이벤트 뒤 Idle / 열린 도구 / 승인 대기)은 Claude Code·Codex 120초 / 30분 / 30분, Copilot·Antigravity 60초 / 10분 / 10분이다(계획 2 Task 3. Antigravity는 Gemini 값을 이어받았다). Copilot은 Ctrl+C에 이벤트가 없어 이 규칙이 유일한 복귀 수단이다. Antigravity도 대화형에서 실행 중인 명령을 Esc로 끊으면 Stop이 오지 않는다. 명령은 백그라운드로 계속 돌고 끝날 때 PostToolUse만 오며, 펫은 조용한 시간 60초 뒤 Idle로 돌아온다(2026-12-16 실측).
- SessionEnd가 오면 펫이 퇴장한다(펑 하고 사라지거나 걸어 나감). 이벤트 없이 오래 조용하고 프로세스도 사라졌으면 정리한다.

### 6.4 충돌 감지
- **비교 대상**: git common dir이 같은 세션들.
- **각 세션의 "건드린 범위"**:
  - PreToolUse와 PostToolUse의 Edit/Write payload(파일 경로, 바꾼 문자열)
  - 세션 worktree의 `git diff`(merge-base 대비, 커밋 안 한 변경 포함)
- **1단계 · 같은 파일**: 두 세션의 변경 파일 경로(레포 루트 기준)가 겹친다.
- **2단계 · 같은 함수**: tree-sitter로 파싱해서 변경된 줄 범위를 감싸는 함수나 메서드를 찾고, 두 세션의 함수 집합이 겹치는지 본다.
  - v1 지원 언어: Rust, TypeScript/JavaScript, Python, Go
  - 그 외 언어는 1단계까지만 판단한다.
  - 함수 키(계획 1 질문 9): Rust는 `Type::method`, TS/JS/Python/Go는 `Class.method`. 익명 클로저·콜백·람다 안의 수정은 바깥의 이름 있는 함수로 본다(충돌을 놓치지 않게). 같은 이름의 오버로드나 여러 `impl` 블록은 구별하지 못한다.
- **3단계 · 머지 충돌 확정**: 서로 다른 브랜치이면 `git merge-tree --write-tree <A> <B>`로 실제 충돌 여부를 계산한다. 커밋하지 않은 변경은 이렇게 넣는다(계획 1 질문 9): 각 worktree의 index를 임시 파일로 복사하고 `GIT_INDEX_FILE=<임시>`로 `git add -A` → `git write-tree` → `git commit-tree <트리> -p HEAD`, 두 HEAD의 merge-base로 `git merge-tree --write-tree --name-only --merge-base <base> <A> <B>`. 사용자의 index와 작업 파일은 바뀌지 않는다. 종료 코드 1은 충돌, 2 이상은 오류다(오류는 충돌로 보지 않는다). 파일 388개 레포에서 최대 95.5ms였다. 아주 큰 레포에서 시간 상한을 넘으면 PostToolUse 때만 계산한다(상한은 계획 2에서 정함). `commit-tree`가 만드는 임시 객체는 임시 객체 폴더(실제 객체 DB는 alternates로 읽음)에 쓰고 끝나면 지운다. 사용자 레포에는 객체가 쌓이지 않는다(계획 2 리뷰 수정).
- **같은 폴더(같은 worktree)를 두 세션이 함께 쓸 때**: 머지 개념이 없고 서로 덮어쓰는 문제가 생긴다. 그래서 같은 파일을 건드리기만 해도 최소 2단계로 취급한다.
- **다시 계산하는 시점**: Edit/Write의 PostToolUse를 받을 때와 주기적으로(약 10초, 디바운스). git이나 파싱 작업은 메인 스레드와 렌더링을 막지 않게 백그라운드에서 한다.
- **해제**: 겹침이 사라지면(머지, 되돌리기, 세션 종료) 펫이 떨어져서 원래 자리로 돌아간다.
  - 머지(2026-12-22): 한 세션의 파일에 커밋하지 않은 변경이 없고, 그 HEAD가 상대 HEAD의 조상이거나 두 HEAD의 파일 내용이 같으면(스쿼시, 체리픽) 그 수정은 상대에게 이미 들어간 것으로 보고 둘 사이의 겹침에서 뺀다. 한쪽 방향만 들어가도 풀리고, 아직 받지 않은 제3의 worktree와는 그대로 겹친다. 끝낸 세션이 다시 고치면 새 수정으로 본다. 같은 폴더를 쓰는 두 세션은 수정이 커밋되면 풀린다. 주기 재계산(약 10초) 때 판단하고, git으로 판단하지 못하면 앞의 결과를 둔다.
- **목표 정확도**: 잘못된 경고가 적은 쪽을 우선한다(안티골). 판단이 애매하면 낮은 단계로 본다.

### 6.5 펫 팩과 아트
- 내장 펫(§5.1): `slime`, `axolotl`, `redpanda`, `penguin`, `dragon`(2026-12-22 사용자 결정). 슬라임 밖의 넷은 몸(`art/fx/pets/<pet>/_body.js`)과 공용 상태 연출(`art/fx/pets/_states.js`, `_rig.js`)을 나눠 그리고, 상태의 길이·fps·반복은 슬라임과 같다. 고양이·강아지 초안과 그 공용 리그(`art/fx/pets/_animal.js`: 네 발 몸, `_states.js`: 상태 연출, 펫별 `_species.js`)는 뺐고 커밋 `5b70010`에 있다. 내장 펫 목록은 설정 모델 한 곳(`settings_model::PETS`)이고 `assets/pets/` 폴더와 같아야 한다(테스트).
- **사용자 펫 폴더**(2026-12-17 사용자 결정, 전준연): `<데이터 폴더>/pets/<id>/pet.toml`(데이터 폴더는 `BUSYPETS_DATA_DIR` 또는 `~/Library/Application Support/busypets`, §6.9). 형식은 내장 팩과 같다(아래). 설정 창 펫 팝업은 내장 펫 다음에 읽히는 사용자 팩을 id 순으로 보인다. 이름은 `pet.toml`의 `name`이고 비었으면 폴더 이름이다. 폴더 이름(id)은 경로 성분 하나여야 하고(`/`·역슬래시·`.`·`..`·빈 값 불가), 내장 펫과 id가 같은 팩은 무시한다(내장 펫이 이긴다). 없거나 읽지 못하는 팩을 고른 설정은 슬라임으로 그린다. 폴더는 설정 창을 열 때·탭을 바꿀 때·설정이 바뀔 때 읽고 감시하지 않는다. 오버레이는 시작할 때와 펫 종류가 바뀔 때 팩을 읽는다. 배포본에 넣을 수 없는 팩(헬로키티·쿠로미 같은 © 캐릭터 팬 그림)은 이렇게 개인적으로만 쓴다(§5.1). 규칙은 `settings_model::user_pets`·`is_pet_id`와 `app::overlay_pet`에 있다.
- **펫 하나 = 폴더 하나**:
  ```
  pets/slime/
    pet.toml        # id, 이름, 작가, 라이선스, 배율, 기준 팔레트(7단계), 에이전트 팔레트 8개, prop_colors(치환하지 않는 소품 색), [states](상태 → 시트 이름), [fallback]
    idle.png        # color 층(straight RGBA, 기준 팔레트·소품 색·투명만)
    idle.glow.p0.png … idle.glow.p7.png   # 에이전트 색 0–7의 glow(light) 층(RGB = 더할 빛, A는 0 또는 255)
    idle.json       # Aseprite 형식 JSON(pixelfx --sheet 출력 형식). 세 종류가 함께 쓴다
    typing.png/.json
    ...
  effects/          # 펫끼리 공유하는 이펙트: 느낌표, 펑, 생각, 별, 꽃가루, Zzz, 번개 등
  ```
  공용 이펙트(`effects/`)는 에이전트 색이 없으므로 pixelfx가 합성한 시트 한 장(premultiplied)과 JSON이다. 형식의 기준은 계획 3 Task 1이다.
- **빠진 상태는 대체한다**: 펫이 모든 상태를 그리지 않아도 된다. 빠진 상태는 기본 포즈에 공용 소품이나 이펙트를 얹어 표시한다. 펫 추가 비용을 줄이기 위해서다.
- **잡힌 모습 `held`**(2026-12-17 사용자 결정, 전준연): 끌어 옮기는 동안의 애니메이션(매달려 늘어진 채 살짝 흔들림)이다. `[states]`에 `held = "held"`로 둔다. 선택 상태라 시트도 `[fallback]`도 없는 팩(사용자 펫 폴더의 예전 팩 등)도 읽히고, 그때는 idle로 그린다(이펙트 없음). 규칙은 `PetAnim::OPTIONAL`과 `load_pack`에 있다. 띠 높이(§6.6)는 `held` 시트를 세지 않는다(끄는 동안은 창이 화면 높이로 커진다).
- **에이전트 색**: 런타임에 팔레트를 바꾼다. 기본 에이전트 팔레트는 8개(초록, 파랑, 보라, 주황, 분홍, 청록, 노랑, 빨강)다. 방식(계획 1 질문 7):
  - pixelfx에서 **color 층**(기준 팔레트로 그린 것)과 **glow(light) 층**을 따로 굽는다. glow 층은 에이전트 색마다 굽는다.
  - 런타임에는 color 층의 기준 팔레트 7단계만 에이전트 팔레트 7단계로 1:1(정확 일치) 치환하고, 그 색의 glow 층과 pixelfx `composite`와 같은 식으로 합성한다. 결과는 pixelfx가 그 색으로 구운 시트와 바이트 단위로 같았다.
  - 합성까지 구운 시트에 치환하는 방식은 쓰지 않는다. glow가 몸 위에까지 더해지고 RGB가 premultiplied라 팔레트 색과 정확히 일치하는 픽셀이 0%였다.
  - 무엇을 물들이는지는 펫마다 다르다. 슬라임은 몸 전체를 물들인다. 몸을 물들이면 알아볼 수 없는 팩은 정체성 색을 `prop_colors`로 고정하고 일부(외곽선 등)만 기준 팔레트로 그려 물들인다. 메뉴바 점 색(팔레트 4단계)이 그 부분의 색이다.
  - glow 층을 색마다 굽는 대신 초록 glow의 색상(hue)만 돌리는 방법도 눈으로는 거의 같다. 에셋 크기가 문제가 되면 이것으로 바꿀 수 있다.
- **아트 파이프라인**: 레포의 `art/`에 pixelfx 이펙트 소스(JS)와 시트를 굽는 스크립트를 둔다. Node는 개발할 때만 필요하다. 구운 PNG와 JSON은 레포에 커밋한다.
- **품질 기준**: 슬라임 상태 동작(Thinking, Typing, Building, Juggling, Conducting, 에러, 완료, 충돌 3단계)은 pixelfx 방식으로 새로 만든다. 초안을 쓰고, 렌더링해서 보고, 다듬는 과정을 최소 3번 반복한다. 목업에서 라이브러리 이펙트를 빌려 쓴 "임시" 자리표시는 최종 결과물이 아니다.
- **밝은 배경 대응**: pixelfx 시트 PNG의 RGB는 알파가 곱해진(premultiplied) 값이다. 이것을 PNG 규약대로 straight로 읽어 합성한 것이 밝은 배경에서 glow가 회색 얼룩이 되는 주원인이었다. **시트는 premultiplied로 읽는다.** 그렇게 하면 흰 배경 위에서도 glow가 그 색의 옅은 빛으로 보였다(계획 1, 흰 창 위에서 확인, 배경화면 위는 추정). 그래도 지저분하면 glow를 약하게(`light` 옵션 낮춤) 굽는다.
- **라이선스**: pixelfx MIT 고지를 NOTICE에 넣는다. 슬라임의 퍼들 부분은 Hugo Duprez의 Sprite Fusion(MIT)을 각색한 것이다. 저장소와 배포본의 그림은 모두 MIT로 낼 수 있는 것만 둔다. © 캐릭터 팬 그림(헬로키티·쿠로미)은 넣지 않는다(2026-12-17 사용자 결정, §5.1).

### 6.6 화면 (macOS)
- 오버레이 창: v1은 **주 모니터**만 지원한다. 화면 아래쪽 띠 모양의 투명하고 테두리 없는 창이다.
  - 띠 높이는 펫 크기와 글자 크기로 정한다(한 곳, `overlay_view::band_height_pt`): 펫·이펙트 그림 전체와, 가장 높은 머리 위에 이름표 3줄이 들어가는 높이 중 큰 쪽이다. 펫·글자가 보통·보통이면 202pt, 작게·작게 107pt, 크게·크게 297pt다(2026-12-17 말풍선을 빼며 다시 셈. 그전은 세 줄 말풍선까지 넣어 212·107·317pt, 처음 고정값은 200pt). 크기를 바꾸면 창을 새 높이로 옮기고 클릭 통과 판정도 새 자리로 바로 다시 한다. 승인 대기 펫이 커서 쪽으로 다가가는 범위는 이 띠 안으로 한정한다.
- 창 레벨과 동작(`objc2`로 NSWindow 직접 설정, 계획 1 질문 5에서 확인):
  - 레벨 `NSScreenSaverWindowLevel`(1000). 전체화면 앱, 모든 Space, Mission Control, Dock(자동 가리기 켬·끔) 위에서 보였다.
  - collectionBehavior: `canJoinAllSpaces | fullScreenAuxiliary | stationary | ignoresCycle`. `hasShadow = false`, `opaque = false` + 투명 배경, `hidesOnDeactivate = false`. 띄울 때는 `orderFrontRegardless`(앱을 활성화하지 않음).
  - 앱 활성화 정책은 accessory다. Dock 아이콘이 없다. winit 0.30은 기본으로 `Regular` 정책과 `activateIgnoringOtherApps(true)`를 걸고, `set_visible(true)`가 `makeKeyAndOrderFront`를 부른다. 그래서 `with_activation_policy(Accessory)`, `with_activate_ignoring_other_apps(false)`, `with_default_menu(false)`를 걸고, 창은 보이지 않게 만든 뒤 `orderFrontRegardless`로 띄운다.
- **클릭 통과**: 기본은 통과한다. 커서가 펫의 **몸(color 층) 알파**가 0이 아닌 픽셀 위에 있을 때만 클릭을 받는다(창이 클릭을 받을지 토글. winit 창이면 `set_cursor_hittest`, objc2 NSPanel이면 `setIgnoresMouseEvents`). glow는 프레임 사각형의 대부분을 덮으므로 합성 시트 알파로 판정하면 펫 둘레 빈 곳의 클릭까지 가로챈다. 커서 위치는 winit 커서 이벤트에 기대지 않고 `NSEvent.mouseLocation`을 띠 안에서 30Hz, 밖에서 4Hz, 그리고 프레임마다 읽는다.
- **펫 클릭이 다른 앱의 포커스를 뺏으면 안 된다(계획 4의 차단 문제).** 계획 1에서 기본 창과, 만든 뒤 `object_setClass`로 바꾼 NSPanel 둘 다 펫을 누르면 앞 앱이 되어 사용자가 치던 글자를 잃었다. 계획 4는 다음 후보(모두 미확인)를 같은 시험(타이핑 중 펫 클릭 → 바로 친 글자가 원래 창에 들어가는지)으로 확인해 하나를 쓴다: 처음부터 `nonactivatingPanel` 스타일로 만든 NSPanel, `acceptsFirstMouse`, `becomesKeyOnlyIfNeeded`, 그리고 이들과 accessory 정책의 조합. **`object_setClass`로 창 클래스를 바꾸는 방법은 쓰지 않는다**(winit의 KVO 관찰을 지울 수 없어 종료 때 crash). 계획 4에서 처음부터 `NonactivatingPanel`로 만든 NSPanel(`canBecomeKeyWindow` NO) + `acceptsFirstMouse` + accessory 정책으로 해결했다. 시험: 타이핑 중 펫 클릭 → 이어 친 글자가 원래 창에 들어감, 클릭 전후 `lsappinfo front` 같음(2026-12-16, macOS 27.2.1).
- 펫 클릭(2026-12-16 사용자 결정): 펫 몸을 한 번 누르면 그 에이전트가 도는 창을 앞으로 가져온다(§6.6.1). 충돌 상태의 펫도 같다. 이때도 오버레이 창은 key 창이나 앞 앱이 되지 않는다. 앞으로 오는 것은 에이전트의 앱이다.
- 호버 말풍선은 없다(2026-12-17 사용자 결정, 전준연, 추천안). 펫 위에 커서를 올려도 아무것도 뜨지 않는다. 예전 말풍선의 내용은 나눠 옮겼다: 브랜치는 이름표 끝(§5.2), 상태와 마지막 도구·명령은 메뉴바 세션 행(§5.5). 커서 폴링(띠 안 30Hz, 밖 4Hz, 그리는 프레임마다)은 클릭 통과와 끌기에만 쓰고, 말풍선을 띄울 시각에 따로 깨우는 일도 없어졌다.
- 그리기 순서(2026-12-17 사용자 결정, 전준연): 이름표가 맨 뒤이고, 그 앞에 펫(상태 그림 포함), mini, 머리 이펙트 순으로 그린다. 생각 구름 같은 상태 그림이 이름표 자리와 겹쳐도 가려지지 않는다.
- **펫 끌어 옮기기**(2026-12-16 사용자 결정, 2026-12-17 고침, 전준연): 펫 몸을 누른 채 3pt를 넘게 움직이면 끌기다. 펫이 커서를 따라가고(잡은 점 유지, 잡힌 동안 `held` 모습, §6.5), 이름표는 따라간다. 띠 안뿐 아니라 **주 모니터 화면 어디로든**(띠 폭 안, 위로는 `visibleFrame` 위 끝 곧 메뉴 막대 아래까지, 이름표가 잘리지 않게) 들어 올릴 수 있다(2026-12-17). 이를 위해 잡는 순간 오버레이 창(같은 non-activating NSPanel)을 띠 아래 끝은 그대로 두고 위로 그 높이만큼 키우고, 띠 좌표의 그림은 창 안에서 그만큼 내려 그린다(물리 픽셀에 맞춘 높이, `overlay_view::lift_room_pt`). 떼면 그 자리에서 중력(1배율 1500px/s², 펫 배율에 비례)으로 바닥에 떨어지고, 내려앉으면 창을 띠로 되돌린다. 키운 동안에도 클릭 통과는 같다(펫 몸 위나 누르는 동안만 받는다). 이벤트·커서 좌표는 창이 아니라 띠 기준으로 계산해 창 크기가 바뀌는 중에 온 이벤트도 어긋나지 않는다. 내려앉은 펫은 그 x에 머문다(정해진 자리가 없다, 아래 "펫 배치". 2026-12-17 사용자 결정으로 예전 열린 결정을 닫았다). 끌기는 창 가져오기와 완료 확인을 하지 않는다. 클릭은 뗄 때 정해진다(누른 뒤 3pt 안에서 떼면 클릭). 빈 곳을 누르면 끌지 않는다. 누르는 동안은 클릭 통과를 끄지 않고, 떼기를 놓치면 다음 커서 폴링이 마우스 버튼 상태를 보고 누르기를 버린다. 끄는 동안에도 오버레이는 앞 앱이 되지 않는다.
- 펫 배치(2026-12-17 사용자 결정, 전준연): 펫마다 정해진 자리(기본 자리)는 없다. 새 펫은 들어오던 대로 들어오되, 띠 양 끝과 다른 펫들 사이의 가장 넓은 틈 가운데에 선다(세션 키 순, 있던 펫은 밀지 않는다, `stage::free_spot`). Idle 펫은 6–15초마다 지금 자리에서 20–80pt 떨어진 곳(띠 안, 다른 펫과 펫 폭 + 8pt 간격)으로 걷거나 idle-hop을 한다. 한쪽이 막히면 반대쪽으로, 둘 다 막히면 idle-hop이다. 2026-12-22 사용자 결정으로 더 자주, 더 멀리 걷는다(전에는 8–20초, 16–40pt). 무대 난수는 세션 키로 시드해 같은 입력이면 같은 길을 걷는다. Idle이 아닌 상태(Typing, Thinking 등)는 선 자리에 머문다. 승인 대기 펫은 커서의 x 위치 쪽으로 가고, 대기가 끝나도 그 자리에 머문다. 충돌한 두 펫은 짝지은 때 둘의 가운데에서 만나 마주 보고(사이에 선 펫은 지나친다), 충돌이 풀려도 그 자리에 머문다.
- 렌더링: 필요할 때만 다시 그린다. 애니메이션 중일 때만 프레임 타이머를 돌리고, 펫이 하나도 없으면 멈춘다.
  - 방식(계획 1 질문 7): 펫마다 CALayer 하나를 두고, 그 펫의 현재 상태 시트를 IOSurface 하나에 담아 `contents`로 준다. 매 프레임 `contentsRect`와 `frame`만 바꾸고, 모두 한 `CATransaction`에 넣어 암묵 애니메이션을 끈다. 확대 필터는 `kCAFilterNearest`, 위치는 물리 픽셀에 맞춘다. 펫 7마리 12fps에서 CPU 0.42–0.78%였다.
  - 쓰지 않는 방식: `softbuffer` 0.4(macOS에서 알파를 버려 투명 창이 검게 칠해진다), 띠 전체를 매 프레임 그리기(CPU 5.4–19.1%), 시트 CGImage를 `contents`로 주기(CoreAnimation이 시트 사본을 더 가져 메모리 예산 초과).

#### 6.6.1 클릭으로 창 가져오기

2026-12-16 사용자 결정(전준연)으로 v1에 넣었다. 값과 방법은 계획 4 Task 7a Step 0 실측(2026-12-16, cmux 0.65.2, iTerm2 3.7.9, Terminal.app 488.9, Orca 1.4.309)으로 정했다. 아래에서 "미확인"으로 남긴 것은 아직 재지 않은 것이다.

- **식별값 모으기**: hook은 에이전트가 돌던 터미널의 환경 변수를 물려받는다. `pet-ipc`의 `TERMINAL_ENV`가 터미널 식별 키 목록이고(`FORWARDED_ENV`는 헤드리스 판별 키와 이 목록을 합친 것), 다음 8개다: `TERM_PROGRAM`, `TERM_PROGRAM_VERSION`, `ITERM_SESSION_ID`, `TERM_SESSION_ID`, `CMUX_WORKSPACE_ID`, `CMUX_SURFACE_ID`, `ORCA_TERMINAL_HANDLE`, `__CFBundleIdentifier`. `__CFBundleIdentifier`는 실측에서 매번 그 터미널 앱의 번들 ID였다. VS Code 계열은 `TERM_PROGRAM=vscode`만 쓰고 `VSCODE_*`는 넣지 않는다. **비밀값은 넘기지 않는다**: cmux `CMUX_SOCKET_CAPABILITY`, Orca `ORCA_AGENT_HOOK_TOKEN`·`ORCA_AGENT_LAUNCH_TOKEN` 등 토큰류는 목록에 없다. 엔진은 세션마다 처음 본 식별값, 에이전트 pid의 tty, 에이전트 pid에서 부모를 따라 올라가(최대 32단계) 처음 만나는 GUI 앱의 pid와 번들 ID를 정해 둔다. GUI 앱 판정(`NSRunningApplication`, regular 정책만)은 앱이 함수로 넘겨 주고, `serve`처럼 화면이 없으면 비워 둔다. `pet-core`는 넘겨받은 값을 저장만 하고 프로세스나 파일을 보지 않는다. 이 조회는 hook에 답한 뒤 이벤트 작업 스레드에서 한다(hook 응답을 늦추지 않는다).
  - 부모 사슬: cmux·Terminal.app은 직계 부모, iTerm2는 `iTermServer` 데몬을 한 번 거쳐 GUI 앱에 닿는다. Orca는 셸의 사슬이 `orca-terminal-host` 데몬(ppid 1)에서 끝나 GUI 앱에 닿지 않는다.
- **터미널 판단**: 프로세스 사슬의 GUI 앱 → `__CFBundleIdentifier` → `TERM_PROGRAM` 차례로 터미널을 정하고(`TERM_PROGRAM=ghostty`는 CMUX 키가 있을 때만 cmux), **그 터미널의 키만 믿는다**. 다른 터미널의 키가 새어 들어올 수 있기 때문이다(Orca에서 띄운 Terminal.app 셸에 `ORCA_*`가 Orca 값 그대로 남았다). GUI 앱과 환경 변수가 서로 다른 터미널을 가리키면 환경 변수 식별값은 버린다. 값은 형식 검사(영숫자와 `-_:`, tty, 번들 ID)를 통과해야 쓴다.
- **창 찾는 방법**(앞에서부터, 식별값이 있는 첫 방법을 쓰고 실패하면 다음으로 간다):
  1. cmux: AppleScript `focus (first terminal whose id is "<CMUX_SURFACE_ID>")` 뒤 앱 활성화. AppleScript의 tab id가 `CMUX_WORKSPACE_ID`, terminal id가 `CMUX_SURFACE_ID`이고 두 값이 다 있어야 한다. cmux CLI(`select-workspace` 등)는 cmux 밖에서 시작한 프로세스를 거부하므로 쓰지 않는다.
  2. iTerm2(AppleScript 앱 이름 `"iTerm"`): `ITERM_SESSION_ID`(`w0t0p0:<UUID>`)의 `:` 뒤 UUID와 `unique id`가 같은(값이 없으면 `tty`가 같은) 세션을 모든 창·탭에서 찾아 `activate`한 뒤 그 창·탭·세션을 고른다(고른 뒤 `activate`하면 마지막 key 창이 앞으로 왔다, Task 7a Step 4).
  3. Terminal.app(`TERM_PROGRAM=Apple_Terminal`): `TERM_SESSION_ID`는 AppleScript로 읽을 수 없어 tty로 찾는다. `activate` → `tty`가 에이전트 tty(`/dev/ttys…`)인 탭을 `selected` → 그 창 `index` 1. 활성화 전에 `index`를 바꾸면 듣지 않는다.
  4. Orca: `ORCA_TERMINAL_HANDLE`(`term_<UUID>`)로 앱 번들 안의 `orca terminal switch --terminal <handle>`을 부른 뒤 번들 ID로 앱을 활성화한다. Orca 밖 프로세스에서도 CLI가 듣고 `switch`가 그 탭을 앞에 띄웠다(Task 7a Step 4, 실패하면 앱 활성화로 간다).
  5. VS Code·Cursor(`TERM_PROGRAM=vscode`, 둘은 번들 ID로 가른다): 번들 안 `code`·`cursor` CLI로 세션의 worktree 루트(없으면 cwd)를 열어 그 폴더의 창을 앞으로 가져온다(`-r`는 열려 있지 않은 폴더면 앞 창의 폴더를 바꾸므로 쓰지 않는다). 창 단위까지만 가고, 터미널 패널은 고르지 못한다. 이미 열린 폴더면 새 창을 열지 않고 그 창이 앞으로 왔다(VS Code, Task 7a Step 4). Cursor는 미확인.
  6. 그 밖: 조상 GUI 앱(없으면 검사를 통과한 `__CFBundleIdentifier`의 실행 중 앱)을 활성화한다.
  - 아무것도 모르면 아무것도 하지 않는다(앞 앱은 클릭 전 그대로, 로그만 남긴다). 예전에는 그 펫 말풍선을 약 3초 보였지만 2026-12-17 호버 말풍선과 함께 뺐다.
  - 앱 활성화: 선택·포커스 명령만으로는 앱이 앞으로 오지 않아(실측) 방법마다 활성화를 붙인다. AppleScript 방법은 같은 스크립트의 `activate`, 그 밖은 메인 스레드에서 `NSRunningApplication activateWithOptions`를 부른다. accessory 앱의 활성화가 협조적 활성화(macOS 14부터)에 막히는지는 busypets.app에서 미확인이다(계획 4 Task 7a Step 4).
  - AppleScript 소스는 고정하고 값은 `osascript`의 `on run argv` 인자로만 넘긴다. CLI는 셸 없이 절대 경로와 argv로 부른다.
- **알려진 한계**:
  - AppleScript는 대상 앱마다 macOS 자동화(Automation) 권한이 한 번 필요하다. 첫 클릭에 시스템 창이 뜨고, 거부(-1743)하면 다음 방법으로 내려간다. `Info.plist`에 `NSAppleEventsUsageDescription`을 넣는다. 실측에서는 osascript를 띄운 쪽이 이미 허용을 가져 창이 뜨지 않았고, busypets.app 기준 창은 미확인이다.
  - 대화형 Codex의 hook은 공유 `codex app-server` 데몬이 띄우므로(§6.3) 환경 변수와 tty는 그 데몬을 처음 띄운 탭의 값이다. Codex는 클릭할 때 cwd가 세션 cwd와 같은 `codex` 프로세스(TUI)를 찾아 그 pid, tty, 조상 앱으로 바꾼다. 데몬 환경 변수의 탭 식별값은 **TUI의 tty가 엔진이 기록한(데몬의) tty와 같을 때만** 남기고, 다르면 `TERM_PROGRAM`·`__CFBundleIdentifier`만 남긴다(같은 앱의 다른 탭일 수 있기 때문. 그러면 iTerm2·Terminal.app은 TUI tty로 찾고, cmux·Orca는 앱 활성화). TUI가 여럿이거나 없으면 앱 활성화로 내려간다.
  - VS Code·Cursor의 터미널 패널은 고르지 못한다(창까지만). 두 편집기의 실제 환경 변수와 부모 사슬은 미확인이다(VS Code는 앱 소스만 읽었고 Cursor는 실측 맥에 없었다).
- 변경(2026-12-16, 계획 4 Task 7a Step 0): 처음 정한 cmux CLI(`select-workspace`/`focus-panel`)를 AppleScript로 바꿨고, Orca 변수 이름(`ORCA_TERMINAL_HANDLE`), `__CFBundleIdentifier`, 터미널 판단 차례, 활성화 방식을 정했다. Codex 규칙은 "조상 앱이 같은 터미널일 때만 남긴다"에서 "TUI tty가 기록된 tty와 같을 때만 남긴다"로 고쳤다(같은 앱의 다른 탭을 앞으로 가져오는 문제, 리뷰).
- **기다리는 에이전트로 가기**(2026-12-22 사용자 결정): ⇧⌥⌘P나 메뉴 항목으로, 가장 오래 승인을 기다린 세션의 창을 펫 클릭과 같은 방법으로 앞으로 가져온다. 없으면 가장 오래된 확인 전 완료로 가고 확인한 것으로 친다. 둘 다 없으면 아무것도 하지 않는다. 펫이 숨겨져 있어도 동작한다.

### 6.7 공통 코드와 플랫폼 코드 분리
```
crates/
  pet-core/     # 이벤트, 세션, 상태 머신, 충돌 판단, 경고 정책, 이름표 (OS·파일·프로세스 접근 없음)
  pet-git/      # 레포 정보, tree-sitter 감싸는 함수, merge-tree 확인
  pet-ipc/      # 소켓 프로토콜, hook 클라이언트, 서버
  pet-agents/   # 에이전트 연결부: claude.rs, codex.rs, antigravity.rs, copilot.rs (설치·이벤트 변환·경고 출력, §6.8)
  pet-engine/   # 위를 묶는 엔진
  pet-render/   # 시트 로딩, 팔레트 치환과 glow 합성, 무대 배치 (OS 무관)
  app/          # 실행 파일(hook, serve, status, 앱). src/platform/macos/ 가 창·레이어·메뉴바·로그인 항목
```
- IPC는 std의 Unix 소켓을 쓴다(hook을 std만으로 작게 두기 위해서다, 계획 1 질문 4). Windows를 지원할 때 named pipe 구현을 `pet-ipc` 안에 더한다.

### 6.8 에이전트 연결부 (사용자 결정: v1 4개로 시작해 점점 늘린다)
- **연결부 하나 = 에이전트 하나**다. 연결부는 세 가지를 한다.
  1. **설치와 제거**: 그 에이전트의 설정 파일에 hook(또는 플러그인)을 넣고 뺀다. 설정 파일은 백업한 뒤 병합하고, 우리가 넣은 항목만 지운다.
  2. **이벤트 변환**: 그 에이전트의 payload를 아래 **공통 이벤트**로 바꾼다.
  3. **경고 출력**: 공통 경고를 그 에이전트의 출력 형식으로 바꾼다.
- 상태 판단(§6.3)과 충돌 감지(§6.4)는 공통 이벤트만 본다. 새 에이전트를 추가할 때는 연결부만 쓰면 된다.
- **공통 이벤트**(계획 1에서 에이전트별 대응을 확인했다):
  - 세션 시작과 끝
  - 프롬프트 제출
  - 도구 시작: 종류(읽기 / 파일 수정 / 명령 실행 / 기타), 파일 경로들, 명령 문자열, 바꾼 내용
  - 도구 끝: 성공 또는 실패
  - 승인 대기
  - 서브에이전트 시작과 끝
  - 응답 완료(끊김 포함)
  - 컨텍스트 압축

  | 공통 이벤트 | Claude Code | Codex CLI | Copilot CLI | Antigravity CLI(2026-12-16 실측) |
  |---|---|---|---|---|
  | 세션 시작 / 끝 | SessionStart / SessionEnd | SessionStart(첫 프롬프트 때) / SessionEnd | sessionStart(첫 프롬프트 때) / sessionEnd | SessionStart(새 대화의 첫 모델 호출 전) / **없음** |
  | 프롬프트 제출 | UserPromptSubmit | UserPromptSubmit | userPromptSubmitted | 없음. 대신 PreInvocation·PostInvocation이 모델 호출마다 온다(`invocationNum`) |
  | 도구 시작 | PreToolUse. 수정 `Edit`·`Write`·`MultiEdit`·`NotebookEdit`(`tool_input.file_path` 절대 경로), 읽기 `Read`·`Grep`·`Glob`, 명령 `Bash` | PreToolUse. 수정 `apply_patch`(패치 본문의 `*** Update File:` 등에서 cwd 기준 상대 경로), 명령 `Bash`(읽기도 Bash로 옴) | preToolUse(`toolArgs`는 JSON 문자열). 수정 `edit`·`create`(`path` 절대 경로), 읽기 `view`, 명령 `bash`, `report_intent`는 버림 | PreToolUse(`toolCall.name`, `toolCall.args`). 수정 `edit_file`(`Path`·`Target`·`Replacement`)·`write_file`(`Path`·`Content`)(`Path` 절대 경로), 읽기 `read_file`(`Path`), 명령 `run_command`(`CommandLine`) |
  | 도구 끝: 실패 | PostToolUseFailure | **없음**(0이 아닌 종료도 PostToolUse, 종료 코드 필드 없음) | postToolUseFailure, 또는 `bash` 결과 끝의 `<exited with exit code N>`(N≠0) | 없음. PostToolUse의 `error`(실패면 오류 문구, 성공이면 빈 문자열) |
  | 승인 대기 | PermissionRequest | PermissionRequest | `notification(permission_prompt)`. permissionRequest는 자동 승인 때도 와서 쓰지 않는다 | 없음 |
  | 서브에이전트 | SubagentStart/Stop(`agent_id`) | SubagentStart/Stop(`agent_id`) | subagentStart/Stop(id 없음, §6.3) | 없음(`conversationId` ≠ `rootConversationId`인 SessionStart/Stop, §6.3) |
  | 응답 완료 | Stop. Esc는 `Interrupt` | Stop. Esc는 `Interrupt` | agentStop. Ctrl+C는 이벤트 없음 | Stop(`terminationReason`, `fullyIdle`) |
  | 컨텍스트 압축 | PreCompact → SessionStart(compact) | PreCompact → PostCompact | preCompact(끝 이벤트 없음) | 없음 |

- hook 명령에는 에이전트 id를 인자로 넣는다. 환경 변수로 에이전트를 추측하지 않는다(Copilot도 hook 환경에 `CLAUDE_PROJECT_DIR`을 넣는다). Copilot은 camelCase payload에 이벤트 이름이 없으므로 이벤트 이름도 인자로 넣는다(§6.1).
- **기능 수준**: 에이전트마다 되는 범위가 다르다. 연결부는 자기 수준을 선언하고, 설정 창의 에이전트 탭에 표시한다.

| 수준 | 조건 | 되는 것 |
|---|---|---|
| 전체 | 수정한 파일 경로를 알 수 있고, 수정 직전에 컨텍스트를 넣을 수 있다 | 펫 상태, 충돌 감지, 에이전트 경고 |
| 전체(경고는 수정 직후) | 수정한 파일 경로를 알 수 있고, 수정 직전에는 컨텍스트를 넣을 수 없지만 수정 직후 도구 결과에 붙일 수 있다(Antigravity, §6.2) | 펫 상태, 충돌 감지, 에이전트 경고(수정이 끝난 뒤에 닿는다). 코드의 `Capability::PostEditWarning` |
| 경고 없음 | 수정한 파일 경로는 알 수 있지만 컨텍스트를 넣을 수 없다 | 펫 상태, 충돌 감지(상대 에이전트에게만 경고) |
| 상태만 | 파일 경로를 알 수 없다 | 펫 상태 |

  - 승인 대기, 서브에이전트처럼 에이전트가 이벤트를 주지 않는 상태는 그 에이전트에서 나타나지 않는다. 표에 따로 적는다.
- **v1 연결부**: Claude Code, Codex CLI, Antigravity CLI, Copilot CLI. 계획 1에서 정한 수준(Antigravity CLI는 2026-12-16 실측으로 정함):

  | 에이전트 | 수준 | 나타나지 않는 상태 / 주의 |
  |---|---|---|
  | Claude Code | 전체 | 없음 |
  | Codex CLI | 전체 | **에러(일시)**: 실패 이벤트와 종료 코드가 없다. 셸 명령으로 고친 파일은 경로를 모른다. 설치 뒤 Codex의 hook 신뢰 검토가 필요하다(아래 "설치 시점") |
  | Copilot CLI | 전체 | 끊기(Ctrl+C)에 이벤트가 없어 시간 기반 복귀에 기댄다(§6.3). 압축 끝 이벤트 없음. background 서브에이전트는 끝 이벤트가 없다. 서브에이전트 도구 호출은 `call_…` sessionId라 추정으로 붙인다(§6.3). 경고 필드가 문서화가 덜 됐다(§6.2) |
  | Antigravity CLI | 전체(경고는 수정 직후, §6.2) | **승인 대기**: 이벤트가 없다. 세션 끝·컨텍스트 압축 이벤트가 없어 세션 끝은 시간 기반 복귀(§6.3)와 프로세스 정리에 기댄다. 서브에이전트 전용 이벤트가 없다(§6.3). 실패 전용 이벤트 없이 PostToolUse `error`로 본다. 실측은 `agy -p`와 사용자 범위 대화형 `agy -i`(1.5.31)로 했다. 명령 승인 창이 떠 있는 동안에도 이벤트가 없다. 대화형 Esc 취소에는 Stop이 오지 않아 시간 기반 복귀에 기댄다(§6.3). 취소(`USER_CANCELED`)와 에러(`ERROR`) Stop은 만들지 못해, 그 fixture는 측정한 Stop에서 `terminationReason`만 문서 값으로 바꾼 것이다(대응은 문서 기준) |
- **헤드리스 판별**(§8-6)은 연결부마다 한다.
- **설치 시점**: 앱이 첫 실행 때 **컴퓨터에 설치된 에이전트만** 찾아서 목록으로 보여주고, 사용자가 고른 것만 연결한다(§9.2). 연결 버튼은 클릭해야만 눌린다(Return으로 눌리지 않고, Esc는 "나중에"). 알림이 키 입력을 가져가는 동안 다른 창에 치던 Return이 설정 파일을 바꾸는 일을 막기 위해서다(2026-12-16, 계획 4 Task 12 사고). 나중에 설정 창의 에이전트 탭에서 켜고 끈다(§8-4).
  - Codex: 사용자 범위 `~/.codex/hooks.json`에 넣어도 hook마다 신뢰가 필요하다. 새 hook이 있으면 Codex 세션을 열 때 "Hooks need review" 창이 뜬다. 안내에는 "`Source`가 busypets인 hook만 신뢰"(사용자의 다른 hook까지 신뢰하지 않게)를 적는다. 실측(2026-12-16, 0.178)에서 이 창의 `1. Review hooks`는 hook마다 `Source  User config - ~/.codex/hooks.json`을 보이고 `t`로 하나씩 신뢰한다. 사용자 범위 hook과 셸 문법은 그대로 돈다. 신뢰 해시를 busypets이 직접 써 넣지 않는다(규칙이 문서에 없음). 신뢰는 명령의 해시로 기록되므로, 앱을 옮겨 hook 명령이 바뀌면 다시 신뢰해야 한다. 신뢰가 없으면 Codex는 경고 없이 그 hook을 건너뛴다. 그래서 앱이 위치가 바뀐 것을 보고 다시 설치하면 이 안내를 알림창으로 다시 보여 준다(계획 4 Task 9).
  - Copilot: 사용자 범위 `~/.copilot/hooks/busypets.json`(camelCase 형식)에 넣는다. 저장소 범위는 폴더 신뢰가 필요해 쓰지 않는다. 사용자 범위는 신뢰하지 않은 폴더의 대화형(세션 한정 신뢰)과 `-p`에서 모두 돌았고 `trustedFolders`를 쓰지 않았다(2026-12-16 실측). `notification`을 꼭 등록한다(승인 대기).
  - Antigravity: 사용자 범위 `~/.gemini/config/hooks.json`에 넣는다. 최상위 키가 hook 이름이고, busypets는 `"busypets"` 키 하나 아래에 모든 이벤트를 둔다(지울 때 그 키만 뺀다). 이 파일은 Antigravity CLI·IDE·앱이 함께 쓴다. 그래서 연결하면 IDE·앱의 에이전트 세션도 펫과 경고 대상이 된다. IDE·앱의 payload는 재지 않았다. 워크스페이스 범위 `.agents/hooks.json`은 폴더 신뢰가 필요해 쓰지 않는다. `~/.gemini/antigravity-cli/settings.json`의 hook은 읽히지 않았다. hook은 `sh -c "<명령>"`으로 돈다(부모는 sh, 그 부모가 agy). 실측에서 hook 프로세스의 cwd는 `.agents` 폴더였으므로 레포는 payload `cwd`로 찾는다. hook 환경 변수는 걸러지지 않고(`BUSYPETS_DATA_DIR`가 전달됨) `ANTIGRAVITY_CONVERSATION_ID`가 들어온다(모두 2026-12-16 실측). 사용자 범위 hook은 대화형 `agy`에서도 돌고, 수정 직후 경고를 agy가 그대로 인용했다. 신뢰하지 않은 폴더에서는 신뢰 창에 답하기 전에 cwd가 `~/.gemini/antigravity-cli/brain/<conversationId>/scratch`인 이벤트가 온다. 이 cwd의 이벤트는 무시한다(펫을 만들지 않는다, 2026-12-16 실측).
- **이후 추가 후보**: Cursor, opencode(플러그인 방식), Kiro, Qwen Code, Pi, Hermes 등. Clawd on Desk의 연동 방식 문서를 참고한다.

### 6.9 설정과 데이터
- `~/Library/Application Support/busypets/config.toml`: 이름표 켜기/끄기, 이름표에 브랜치 표시(`tag_branch`, 기본 켬, 2026-12-17), 충돌 경고 켜기/끄기, 소리 알림(`sounds`, 기본 끔, 2026-12-22), 방해 금지 종료 시각, 펫 종류, 펫 크기(`pet_size`), 글자 크기(`text_size`), Building 패턴, 충돌 무시 목록, 새 버전 확인 켜기/끄기, 첫 실행 완료 여부. 펫 종류 값은 내장 펫 id나 사용자 펫 폴더의 id다. 크기 값은 `"small"`·`"medium"`·`"large"`이고 모르는 값이나 다른 형식은 `"medium"`으로 읽는다(설정 파일 오류로 보지 않는다). 손으로 고친 값도 다른 키처럼 2초 안에 반영한다. Building 패턴과 충돌 무시 목록도 앱을 다시 열지 않고 적용된다(2026-12-17, §6.3). 모르는 키는 저장할 때 지우지 않는다. 이 파일은 설정 창(§8-4)이 쓰고, 고급 탭의 "설정 파일 열기…"로 직접 열 수도 있다.
- `~/Library/Application Support/busypets/pets/<id>/`: 사용자 펫 팩(§6.5, 2026-12-17). 앱은 읽기만 한다.
- 설정 규칙(값, 검사, 저장·적용, 연결 동작, 펫 목록, 팝업 항목과 순번, 목록 칸 다시 채우기, 목록 오류 글)은 OS와 무관한 `ui/settings_model.rs`에 있고 macOS 설정 창은 그리기만 한다(2026-12-17). Windows·Linux는 새 창만 만들면 된다.
- 네트워크 통신은 새 버전 확인과 새 버전 내려받기(§9.2, 1시간마다, 끌 수 있음. 메뉴에서 바로 확인할 수도 있다)만 한다. 사용자 코드나 대화는 보내지 않는다.

## 7. 빌더에게 맡기는 것
- 렌더링 크레이트 선택(`softbuffer`, `pixels`, `wgpu` 등)과 메뉴바 크레이트 선택. 계획 1에서 정했다: 렌더링은 `objc2`로 CALayer + IOSurface(§6.6), 메뉴바는 `tray-icon`(§5.5), 이벤트 루프는 `winit` 0.30
- 애니메이션 타이밍, 걷기 동작, 이름표 배치 알고리즘의 세부
- 소켓 경로, 메시지 형식, 경고 문구 다듬기
- tree-sitter 연동 세부, 커밋하지 않은 변경을 merge-tree에 반영하는 방법
- 테스트 전략. 다만 상태 머신과 충돌 감지는 단위 테스트가 필수다.

## 8. 빌더 점검 후 정한 것 (Claude의 결정, 사용자 확인 전)
빌더 점검에서 나온 질문 중 빌더가 합리적으로 정할 수 있는 것을 다음과 같이 정했다. 사용자가 다르게 원하면 바꾼다.

1. **세션의 "건드린 범위"**: 기본은 **그 세션이 자기 수명 동안 hook으로 수정한 것**(Edit/Write/MultiEdit payload의 파일과 줄 범위)이다.
   - 브랜치에 원래 있던 커밋, 사람이 한 커밋, 세션 시작 전 작업은 포함하지 않는다. 오래된 기능 브랜치가 모든 것과 겹쳐 경고가 쏟아지는 걸 막기 위해서다.
   - 줄 범위는 수정 직후(PostToolUse) 파일을 다시 읽어 확정한다. 같은 폴더를 두 세션이 함께 쓰는 경우에도 hook payload로 누가 고쳤는지 구분할 수 있다.
   - 한계: Bash로 한 수정(`sed`, 코드 생성기, 포매터)은 보이지 않는다. v1에서는 이 한계를 받아들이고 README에 적는다.
   - 3단계(머지 충돌 확정)는 서로 다른 브랜치일 때만 계산한다. 두 세션의 worktree 상태(커밋 안 한 변경 포함)를 임시 트리로 만들어 `git merge-tree`에 넣는다. 범위는 1·2단계에서 이미 겹친 파일로 한정한다.
2. **경고를 보내는 단계와 대상**:
   - 에이전트 경고는 **2단계(같은 함수) 이상**에서만 보낸다. 같은 폴더를 함께 쓰는 경우는 1단계부터 보낸다(서로 덮어쓰기 위험).
   - 1단계(같은 파일)는 펫이 째려보기만 하고 에이전트에게는 알리지 않는다.
   - **지금 수정하려는 에이전트에게만** 경고한다. 상대 에이전트는 자기가 그 부분을 수정하려 할 때 경고를 받는다.
   - 기본 무시 목록: lockfile(`Cargo.lock`, `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock` 등), 생성 파일, `.gitignore`에 걸린 파일. 설정에서 바꿀 수 있다.
   - hook이 약 100ms 안에 답할 수 있도록 겹침 정보는 앱이 미리 계산해 둔다.
3. **자원 예산**: 펫이 있을 때 평균 CPU 1% 미만, 메모리 50MB 미만을 목표로 한다. CPU 예산은 상태가 유지되는 장면 기준이고, 몇 초마다 상태가 바뀌는 장면은 참고값이다(2026-12-17 결정).
   - 메모리는 **physical footprint**(활동 모니터의 "메모리" 열)로 잰다. RSS는 공유 시스템 프레임워크까지 세서 펫이 없어도 74MB라 쓰지 않는다(계획 1 질문 7). 계획 1에서 기본 malloc의 footprint는 53MB로 예산을 넘었다(큰 임시 버퍼가 malloc 캐시로 남음). 계획 4에서 임시 버퍼를 없앤 실제 로드 경로로 다시 잰다.
   - Idle 애니메이션은 약 12fps로 낮추고, 움직임이 큰 상태(싸움, 점프)만 30fps로 그린다. 그리기는 §6.6의 CALayer + IOSurface 방식으로 한다(CPU로 띠 전체를 그리는 방식은 계획 1에서 5–19%라 버렸다).
   - 커서 위치 확인(클릭 통과용)은 펫 근처에서만 자주 하고, 나머지는 느리게 한다.
4. **설정 화면** (2026-12-16 사용자 결정, 전준연): "설정…"(⌘,. 메뉴가 열려 있을 때만)은 macOS 기본 설정 창 하나를 연다(이미 열려 있으면 앞으로 가져온다). 닫아도 앱은 끝나지 않고, ⌘W로 닫는다. 탭은 셋이다.
   - **일반**: 펫 종류(내장 펫 다음 사용자 펫 폴더의 팩, §6.5), 펫 크기, 글자 크기(작게·보통·크게), 이름표 표시, 이름표에 브랜치 표시(이름표 아래 들여 쓴 체크. 이름표를 끄면 누를 수 없다, 2026-12-17), 에이전트에게 충돌 경고 보내기, 승인 대기와 완료를 소리로 알리기(기본 꺼짐, §6.3), 로그인 시 실행, 업데이트 자동 확인.
   - **에이전트**: 에이전트마다 이름, 연결 상태(연결됨·연결 안 됨·설치 안 됨)와 기능 수준, 연결/연결 해제 단추. 맨 아래 "모든 연결 해제". 연결과 해제는 전에 메뉴가 하던 동작 그대로다(`*.busypets.bak` 백업, Codex 신뢰 안내). 연결 상태와 로그인 항목은 창을 열 때와 탭을 바꿀 때만 읽는다(계속 보지 않는다).
   - **고급**: Building 패턴(한 줄에 정규식 하나), 충돌 무시 목록(한 줄에 glob 하나), 각 "기본값으로" 단추, "설정 파일 열기…"(`config.toml`을 기본 텍스트 편집기로). 칸에는 지금 쓰는 값이 보인다. 비우거나 기본값과 같으면 키를 지워 기본값을 따른다. 편집을 마치면(칸을 떠나거나 창을 닫으면) 저장하고, 틀린 정규식 줄은 칸 아래에 빨갛게 보여 주고 저장하지 않는다(앞 값을 둔다). Building 패턴과 충돌 무시 목록은 저장하는 즉시 적용된다(2026-12-17. 그전 창에 있던 "앱을 다시 열면 적용" 안내는 뺐다).
   - 바꾸면 바로 `config.toml`에 저장하고(모르는 키·주석 유지) 바로 반영한다. 반영 경로는 하나다: 앱 `apply_config` → `Engine::set_app_config`(설정 창, 손으로 고친 파일, 메뉴 모두). 엔진은 `conflict_warnings`·`ignore`·`build_patterns`가 바뀐 때만 받고, Building 패턴은 순수 함수 `Tracker::set_build_patterns`로 바꾼다. 펫 종류를 바꾸면 오버레이와 메뉴바 세션 점 색이 새 펫으로 바뀐다. 창이 열린 동안 파일을 손으로 고쳐도 2초 안에 창의 값이 바뀐다(고치던 칸은 그대로 둔다).
   - 앱은 accessory 정책이라 창을 띄울 때 앱을 활성화하고, 닫으면 그 전 앞 앱을 돌려준다. 기본 메뉴가 없어 ⌘W와 편집 단축키(⌘X·⌘C·⌘V·⌘A·⌘Z·⇧⌘Z)는 창이 받는다. 한글 입력 소스에서도 키 위치로 받는다.
5. **같은 레포의 별도 클론**: v1에서는 비교하지 않는다. git common dir 기준(worktree)만 묶는다. 병렬 에이전트 도구들이 대개 worktree를 쓰기 때문이다.
6. **어떤 세션에 펫을 띄울지**: 사람이 대화하는 세션만 띄운다. 헤드리스 실행(`claude -p`, `codex exec`, `agy -p`, Agent SDK, CI)은 펫과 충돌 감지에서 모두 뺀다. 판별할 수 없으면 짧게 끝나는 세션(예: 첫 이벤트 후 10초 안에 종료)은 펫을 띄우지 않는다. 계획 1에서 정한 판별 신호(모두 문서에 없는 값이라 10초 대안을 함께 둔다. 권한 모드와 터미널 유무는 구별에 쓸 수 없었다):
   - Claude Code: hook 환경 변수 `CLAUDE_CODE_ENTRYPOINT`가 `sdk`로 시작하면(`sdk-cli` 등) 헤드리스. 대화형은 `cli`.
   - Codex: SessionStart의 `transcript_path` 첫 줄 `session_meta.source == "exec"`(대화형은 `cli`)면 헤드리스. 보조로 `originator`(`codex_exec` / `codex-tui`)와 hook 부모 프로세스 argv의 하위 명령 `exec`. 실측(2026-12-16): 두 키는 첫 줄의 `payload` 아래에 있다. 대화형 TUI(0.178)는 app-server 데몬을 거쳐 `source`가 `vscode`이고 `originator`가 `codex-tui`라 `originator`로 대화형이 된다. 대화형 hook의 부모는 그 데몬이라 부모 argv로는 판별하지 않는다.
   - Copilot: hook 부모 프로세스 argv에 `-p`·`--prompt`가 있으면 헤드리스. 보조로 hook 환경에 `COPILOT_RUN_APP`이 없는 것.
   - Antigravity: payload에 신호가 없다. hook의 부모는 `sh`이고 그 위의 `agy` 실행 명령에 `-p`/`--print`/`--prompt`(값으로 프롬프트를 받음, `=` 형태 포함)가 있으면 헤드리스로 본다(2026-12-16 `agy -p` 실측). 대화형 `agy -i …`의 실행 명령에는 이 플래그가 없어 헤드리스로 보지 않는다(2026-12-16 실측). 대화형임을 알리는 신호는 없으므로 그 밖에는 "모름"으로 두고 10초 대안을 함께 쓴다.
   - 재개한 세션(`--resume`)은 같은 `session_id`면 같은 펫과 색을 유지한다.
   - cwd가 앱 데이터 폴더(`~/Library/Application Support` 등, §6.3 "세션 열림")인 세션은 에이전트와 상관없이 헤드리스로 본다. 다른 앱이 뒤에서 띄운 실행이기 때문이다(2026-12-17).

7. **hook 명령은 실패를 삼킨다**: 등록하는 명령은 `"<실행 파일>" hook --agent <id> 2>/dev/null || true # busypets-hook` 형태다(Copilot은 `--event <이름>`을 더한다, §6.1). Copilot `preToolUse`는 0이 아닌 종료 코드를 도구 거절로 다루므로 `|| true`가 꼭 필요하다. Antigravity는 0이 아닌 종료 코드와 시간 초과를 기록만 하고 넘어간다(fail open, 공식 문서). Antigravity hook도 같은 명령 형식이 `sh -c`로 돈다(2026-12-16 실측). 앱을 연결 해제 없이 지워도 에이전트 쪽에서 오류가 나지 않게 하기 위해서다. 끝의 표식으로 우리 항목을 찾아 바꾸거나 지운다(계획 2).
8. **방해 금지(30분)**: 펫을 30분 동안 숨기고 메뉴바만 남긴다. 에이전트 충돌 경고는 계속 보낸다(계획 4).
9. **같은 레포·같은 브랜치에 에이전트가 둘 이상이면** 이름표 끝에 도구를 붙인다(`api-server › main (codex)`). 브랜치가 없으면(detached) `(detached)`로 쓴다(계획 2).
10. **앱 문구**는 한국어와 영어 두 벌이고 시스템 언어로 고른다. **README**는 사용자의 다른 프로젝트처럼 영어, 한국어, 일본어, 중국어 간체 네 벌이다(계획 4, 5).

## 9. 빌더 점검 후 사용자가 정한 것

### 9.1 아트는 v1 출시 조건이다 (사용자 결정: A)
- 슬라임 전용 애니메이션을 **모두** 완성해야 v1을 출시한다. 대상은 Idle, Thinking, Typing, Building, Juggling, Conducting, 승인 대기, 완료, 에러, 충돌 3단계(두 펫 장면)다.
- 라이브러리 이펙트로 대신하는 자리표시는 개발 중에만 쓴다.
- 확인 절차(제안, 사용자가 명시적으로 답하지 않음): 애니메이션마다 렌더링 결과(contact sheet 또는 GIF)를 사용자에게 보여주고 확인을 받은 뒤 확정한다.
- 일정상 아트 작업이 큰 비중을 차지한다. 계획을 세울 때 코드 작업과 병행할 수 있게 나눈다.

### 9.2 실행과 배포 (사용자 결정)
- **여러 OS를 지원하는 구조로 만들고, Rust를 유지한다.** 출시 순서(제안, 사용자 확인 전): v1은 macOS, 그다음 Windows, 그다음 Linux(X11).
- **OS별 설치 파일만 배포한다.** Homebrew, Scoop, winget 같은 패키지 매니저는 지금 고려하지 않는다(사용자 결정).
- **Apple 코드 서명·공증을 하지 않는다**(ad-hoc 서명만). 사용자에게 Apple Developer 계정이 없다. 자동 업데이트 파일의 minisign 서명(아래 "업데이트")은 이것과 따로다. macOS에서는 첫 실행 때 Gatekeeper가 막으므로, README에 "시스템 설정 › 개인정보 보호 및 보안 › 그래도 열기"와 `xattr -dr com.apple.quarantine` 방법을 안내한다. README 설치 순서는 "dmg에서 앱을 Finder로 Applications에 끌어 옮기기 → Applications에서 열기 → 막히면 그래도 열기 → 앱이 뜬 뒤 에이전트 연결"이다. macOS 27.2의 시스템 설정 문구는 "Mac을 보호하기 위해 ‘<앱>.app’을(를) 차단했습니다."였다(계획 1). Windows는 SmartScreen 경고를 한 번 안내한다.
- **macOS (v1)**:
  - `.app` 번들을 `.dmg`에 넣어 GitHub Releases로 배포한다. 아키텍처별(`aarch64`, `x86_64`)로 나눌지, 유니버설로 하나만 낼지는 빌더가 정한다.
  - `Info.plist`의 `LSUIElement`로 Dock 아이콘 없이 메뉴바에서만 돈다. Launchpad와 Spotlight에는 보인다.
  - **hook 등록은 앱이 첫 실행 때 직접 한다.** 사용자가 Gatekeeper를 허용해서 앱을 연 뒤에야 hook이 생기므로, 허용 전에 hook이 실행 파일을 부르다 막히는 일이 없다. 이 순서는 필수다: 계획 1에서 승인 전 hook 호출은 조용히 실패하지 않고 Gatekeeper 창에서 멈췄다가, 창을 닫자 종료 코드 137로 죽었다(`|| true`도 멈춤은 막지 못한다). 새 버전으로 실행 파일이 바뀌면 다시 승인이 필요할 수 있으므로(추정) 업데이트 안내에 "옮긴 뒤 에이전트를 쓰기 전에 앱을 한 번 열기"를 넣는다. 설치된 에이전트 목록과 에이전트별로 바꿀 설정 파일을 보여주고, 사용자가 고른 것만 등록한다(§6.8). 설정 파일은 백업한 뒤 병합한다. 에이전트가 hook 신뢰 확인을 요구하면(예: Codex의 `/hooks` 검토) 그 방법을 안내한다.
  - hook 명령은 앱 번들 안의 실행 파일 절대 경로(`/Applications/<앱>.app/Contents/MacOS/<실행 파일> hook --agent <id>`)를 가리킨다. 업데이트로 앱을 같은 자리에서 바꿔도 경로가 유지된다.
  - **앱이 `/Applications`나 `~/Applications` 밖에서 실행되거나 App Translocation 상태이면 hook을 등록하지 않고 로그인 항목도 켜지 않는다(임시 경로가 로그인 항목에 등록되지 않게).** 다운로드 폴더나 dmg에서 바로 열면 App Translocation 때문에 임시 경로에서 실행되고, 그 경로를 hook에 적으면 깨진다. 이때는 "Finder에서 Applications 폴더로 끌어 옮긴 뒤 다시 열어 주세요"라고 안내만 한다.
    - 감지: 실행 파일 경로에 `/AppTranslocation/`가 들어 있는지 본다. 계획 1에서 비공개 API `SecTranslocateIsTranslocatedURL`과 모든 경우 결과가 같아 그 API는 쓰지 않는다.
    - `/Applications` 안이어도 translocation될 수 있다. 스크립트(Finder AppleScript `duplicate`)로 복사한 사본은 승인 뒤에도 translocation됐고, 사람이 Finder로 끌어 옮긴 사본만 풀렸다. 그래서 위치 검사와 translocation 검사를 둘 다 하고, README는 Finder 드래그만 안내한다.
  - 로그인 시 자동 실행은 기본으로 켜고 설정 창에서 끌 수 있다. **`SMAppService.mainApp`의 `register`/`unregister`로 한다**(계획 1 질문 8). ad-hoc 서명 앱에서도 승인 요청 없이 `Enabled`가 됐고, 로그인 항목 화면에 앱 이름으로 보인다. LaunchAgent는 쓰지 않는다: 등록하자마자 두 번째 인스턴스가 뜨고, 실행 파일 이름으로 보이며, plist를 지운 뒤에도 "백그라운드 앱 활동"에 행이 남았다. 상태는 `Enabled`면 켜짐, `NotRegistered`·`NotFound`(등록 전 값)는 꺼짐으로 본다. 로그아웃 뒤 로그인할 때 실제로 뜨는지는 계획 1에서 확인하지 못해 계획 4에서 확인한다.
  - 설정 창 에이전트 탭의 "모든 연결 해제"는 등록한 hook을 지우고 로그인 항목을 `unregister`한다. 앱을 지우기 전에 쓰라고 README에 안내한다.
- **업데이트** (2026-12-17 사용자 결정, 전준연. 그 전에는 "v1은 자동 업데이트를 넣지 않는다"였다): Repot과 같은 방식의 자동 업데이트를 v0.1부터 넣는다. 실행 기록은 계획 5 Task 4a.
  - 릴리스마다 `busypets-<버전>-macos-universal.app.tar.gz`(`.app` 하나), 그 minisign 서명 `.sig`(Ed25519, trusted comment `busypets <버전>`), `latest.json`(`version`, `notes`, `pub_date`, `platforms`의 `darwin-aarch64`·`darwin-x86_64`마다 `url`과 `signature`. 유니버설이라 둘이 같은 파일)을 올린다. 비밀 키는 GitHub Actions secret `BUSYPETS_UPDATE_KEY`에만 있고, 없으면 릴리스 작업이 실패한다. 공개 키는 `packaging/update-public.key`이고 앱에 들어간다.
  - 앱은 시작 1분 뒤, 그 뒤 1시간마다(2026-12-22 사용자 결정, 전에는 24시간. 새 버전을 찾았지만 받기·검증에 실패했으면 수십 MB를 거듭 받지 않게 24시간 뒤), 그리고 메뉴 "업데이트 확인"을 누를 때(자동 확인을 꺼도 된다. 결과를 알림창으로 알린다) `https://github.com/<repo>/releases/latest/download/latest.json`만 읽는다. 공개된 최신 릴리스만 보이므로 draft는 받지 않는다. 허용 호스트는 https의 `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`이고 리디렉션마다 다시 본다. 업데이트 파일 주소는 이 저장소의 `releases/download/`여야 한다. 크기 상한은 `latest.json` 64 KB, 업데이트 파일 256 MB다.
  - 새 버전이 있고 앱이 스스로 바꿀 수 있는 자리면(`<이름>.app` 번들, translocation 아님, 번들이 든 폴더에 쓸 수 있음) 같은 스레드에서 파일을 받아 **풀기 전에** 서명을 확인하고, 데이터 폴더 `updates/<버전>/`에 풀어 번들을 검사한다(파일이 `busypets.app` 하나, `CFBundleIdentifier`, 버전이 `latest.json`과 같음, 실행 파일, `codesign --verify --deep --strict`). 그러면 메뉴가 "새 버전 X 설치 후 다시 시작"이 된다. 누르기 전에는 아무것도 바꾸지 않는다.
  - 누르면 앱이 숨은 명령 `busypets __finish-update <pid> <준비한 앱> <지금 앱>`을 띄우고 끝난다. 도우미는 앱이 끝나기를 기다린 뒤 새 번들을 지금 번들 옆에 복사하고 `rename` 두 번으로 바꾼다(지금 앱 → `.busypets.app.backup`, 새 앱 → 원래 자리). 그 뒤 `open -n`으로 새 앱을 열고, 새 앱이 30초 안에 `updates/installing.json`을 지우지 않으면 백업을 제자리로 돌리고 예전 앱을 다시 연다. `sudo`는 쓰지 않는다. 앱이 스스로 받은 파일에는 격리 표시가 붙지 않아 Gatekeeper 승인 창이 다시 뜨지 않는다(리허설에서 `xattr`로 확인). 같은 경로라 hook 명령은 그대로 맞는다.
  - 스스로 바꿀 수 없는 자리(dmg 안, 쓸 수 없는 폴더, translocation, `.app` 밖의 개발 빌드)이거나 받기·검증이 실패하면 예전처럼 "새 버전 x.y.z 있음"을 띄워 릴리스 페이지를 연다(바꾸는 방법 안내 뒤).
  - 확인은 설정 창 일반 탭 "업데이트 자동 확인"(`update_check`)으로 끈다. 사용자의 코드나 대화는 보내지 않는다. §2의 "외부로 보내지 않는다"는 이 범위에서 지킨다.
  - 확인하지 않은 것: ad-hoc 서명은 업데이트마다 코드 해시가 바뀌므로 자동화 허용(펫 클릭, §6.6.1)이나 로그인 항목을 다시 물을 수 있다(첫 릴리스에서 두 번째 릴리스로 올리는 계획 5 Task 6 리허설에서 본다).
- **hook은 꺼진 앱을 자동 실행하지 않는다**: 매 도구 호출 지연을 막기 위해서다. 대신 설정 창 에이전트 탭과 `status` 하위 명령에서 hook 설치 상태를 보여준다.
- **릴리스 파이프라인**: 태그를 푸시하면 GitHub Actions가 OS별 설치 파일을 만들어 draft 릴리스에 올린다. 흐름은 draft 릴리스, 이름 끝의 `(beta)`, 릴리스 본문의 다운로드 표다. 설치 파일 도구는 빌더가 고른다. 예를 들어 `cargo-packager`는 dmg, NSIS/MSI, deb, AppImage를 만들 수 있다고 알려져 있으니 확인한다.
- **다른 OS를 위한 구조** (§6.7):
  - 자동 실행, hook 등록 경로, 오버레이 창, 메뉴바(트레이)를 플랫폼 계층에 둔다. Windows는 시작 프로그램, Linux는 XDG autostart를 쓴다.
  - Windows의 hook 명령은 경로 인용과 셸 차이를 고려한다.
  - 설치 파일: Windows는 `.exe` 설치 프로그램, Linux는 `.deb`, `.rpm`, `AppImage`.
  - 설정과 데이터 경로는 OS 표준 위치를 따른다(`directories` 같은 크레이트).

## 10. 아직 정하지 않은 것
- 없음. 저장소 라이선스는 MIT로 정했다(2026-12-15, 사용자가 GitHub 저장소를 만들며 `LICENSE`를 넣음).
