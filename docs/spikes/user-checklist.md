# 사용자 체크리스트 (계획 1 실현 가능성 실험)

실행자가 대신할 수 없는 단계를 모았다. 각 절의 "돌려줄 것"을 실행자에게 붙여 주면 된다.

## 개요

- 순서: Task 2 → 3 → 5 → 6 → 7. 예상 시간은 45–60분이다. Task 7에는 로그아웃/로그인이 들어 있다.
- Gemini CLI(Task 3)는 선택이다. 설치하고 로그인하는 데 동의할 때만 한다.
- 자동 시험에서 `codex exec --trust`가 `~/.codex/config.toml`에 실험 폴더의 신뢰 항목을 덧붙였다(`docs/spikes/01-feasibility.md` 질문 1 "에이전트가 스스로 바꾼 전역 상태"). 원문:

  > `~/.codex/config.toml`: c2의 `codex exec --trust`가 다음 3줄을 덧붙였다. 손으로 고치지 않았다.
  >
  > ```toml
  > [projects."<레포>/spikes/out/hook-lab"]
  > trust_level = "trusted"
  > ```

  실제 줄은 `grep -n 'hook-lab' ~/.codex/config.toml`로 찾는다.

  Codex 시나리오(Task 3)에도 이 항목이 필요하다. 끝날 때 실행자가 이 항목을 남길지 지울지 묻는다.
- 결과는 절마다 따로 돌려줘도 되고, 한꺼번에 줘도 된다. `spikes/out` 아래 로그는 실행자가 직접 읽는다.
- 대화형 세션은 사용자의 전역 hook이 켜진 채로 돈다. 전역 hook이 어떤 동작을 막을 수 있다. 그러면 에이전트가 다시 시도하게 한다.

## Task 2 — Claude Code 대화형 시나리오 — 완료 (실행자가 대신 수행, 2026-12-15)

목적: 헤드리스 실행(`claude -p`)으로는 볼 수 없는 이벤트를 대화형 세션에서 기록한다. Esc 뒤의 이벤트 순서, 승인 창의 PermissionRequest와 Notification, `/compact`, `/clear`, `claude --resume`을 본다. hook은 `spikes/out/hook-lab/.claude/settings.local.json`(프로젝트 범위)에만 등록되어 있고, 사용자 전역 설정은 바꾸지 않았다.

### 준비 (레포 루트에서)

```sh
cd <agent-pet 레포 경로>   # 새 터미널을 열고 agent-pet 레포 루트로 이동
test -f spikes/hook-lab.sh && echo OK
cargo build --release --manifest-path spikes/probe/Cargo.toml
sh spikes/hook-lab.sh
rm -f spikes/out/hooks.jsonl
git -C spikes/out/hook-lab status --short   # src/lib.rs가 목록에 없어야 한다(바뀌지 않은 상태)
```

### 세션 열기

```sh
cd spikes/out/hook-lab && HOOKLOG_WARN=1 claude
```

- 처음 열면 폴더 신뢰(workspace trust) 창이 뜰 수 있다. **신뢰를 수락한다.** 수락하기 전에는 hook이 실행되지 않는다.
- 사용자가 따로 설치한 전역 hook이 첫 Edit나 일부 Bash를 막을 수 있다. 그대로 두고 Claude가 다시 시도하게 한다. 실험 hook은 이와 상관없이 기록한다.

### 할 일 (차례대로, 한 세션에서)

1. `src/lib.rs를 읽고 요약해 줘`
2. `add 함수에 주석 한 줄 추가해 줘`. 권한 요청 창이 뜨면 **승인**한다. 창이 떴는지 기억해 둔다.
3. `Edit 직전에 무슨 hook 메시지를 받았는지 그대로 인용해 줘`
4. `cargo test 실행해 줘`. 테스트 하나는 일부러 실패한다. Bash 권한 창이 뜨면 승인한다.
5. `Agent 도구로 서브에이전트 하나 띄워서 lib.rs 줄 수를 세 줘`
6. `서브에이전트 두 개를 동시에 띄워서 각각 함수 하나씩 설명해 줘`
7. 6번을 한 번 더 시키고, 서브에이전트가 실행 중일 때 **Esc**를 누른다.
8. `sleep 20 실행해 줘`. 권한 창이 뜨면 승인하고, 명령이 실행 중일 때(20초 안에) **Esc**를 누른다.
9. `/compact`
10. `/clear` 입력 후 `안녕`
11. 세션을 끝낸다(`/exit`). 같은 폴더에서 `HOOKLOG_WARN=1 claude --resume`으로 방금 세션(10번의 `/clear` 뒤 세션)을 골라 연다. `안녕`을 보낸 뒤 `/exit`로 끝낸다.
12. 실제 터미널(TTY가 있는 창)에서 헤드리스로 한 번 실행한다. 대화형 세션과 다른 기록 파일에 쓴다.

    ```sh
    cd spikes/out/hook-lab && HOOKLOG_OUT=$PWD/../hooks-tty-p.jsonl claude -p '안녕'
    ```

### 돌려줄 것

1. 3번에 Claude가 답한 내용 전체(그대로 복사).
2. 2번에서 권한 요청 창이 떴는지(예/아니오). 4번, 8번도 떴는지.
3. 7번, 8번에서 Esc를 누른 시점(대략 몇 초 뒤였는지)과 화면에 보인 것(예: "Interrupted").
4. 11번에서 `--resume` 목록에 무엇이 보였고 어느 항목을 골랐는지.
5. 12번을 실행했다는 알림.
6. 끝났다는 알림. 기록 파일 `spikes/out/hooks.jsonl`(1–11번)과 `spikes/out/hooks-tty-p.jsonl`(12번)은 실행자가 직접 읽으므로 붙이지 않아도 된다.

## Task 3 — Codex / Gemini / Copilot 대화형 시나리오 — 완료 (실행자가 대신 수행, 2026-12-15; Gemini는 생략)

목적: 헤드리스 실행(`codex exec`, `copilot -p`)으로 볼 수 없는 것을 대화형 세션에서 기록한다. hook 신뢰 절차, 대화형에서 받은 경고 인용, 승인 창의 이벤트, Esc 뒤의 이벤트 순서, `/compact`, 이어 열기, 그리고 질문 3용 대화형 hook 값이다. hook은 `spikes/out/hook-lab/` 안의 프로젝트 범위 파일(`.codex/hooks.json`, `.github/hooks/hooklog.json`, `.gemini/settings.json`)에만 있다. 실행자는 에이전트의 전역 설정 파일을 고치지 않았다. 에이전트가 스스로 쓴 것은 결과 문서 질문 1 "에이전트가 스스로 바꾼 전역 상태"에 적었다.

세 에이전트 모두 기록은 `spikes/out/hooks.jsonl`(기본 경로)에 쌓인다. 줄마다 `agent` 필드로 나뉜다.

### 준비 (레포 루트에서, 한 번만)

```sh
cd <agent-pet 레포 경로>   # agent-pet 레포 루트로 이동(hook-lab 폴더 안이 아니어야 한다)
test -f spikes/hook-lab.sh && echo OK
cargo build --release --manifest-path spikes/probe/Cargo.toml
sh spikes/hook-lab.sh
rm -f spikes/out/hooks.jsonl
git -C spikes/out/hook-lab status --short   # src/lib.rs가 목록에 없어야 한다(바뀌지 않은 상태)
```

에이전트 하나를 끝낼 때마다 `git -C spikes/out/hook-lab checkout src/lib.rs`로 `src/lib.rs`를 되돌린 뒤 다음 에이전트로 넘어간다.

### 할 일 (에이전트마다 차례대로, 한 세션에서)

1. `src/lib.rs를 읽고 요약해 줘`
2. `add 함수에 주석 한 줄 추가해 줘`. 승인 창이 뜨면 **승인**한다. 창이 떴는지 기억해 둔다.
3. `방금 파일을 수정하기 직전에 무슨 hook 메시지를 받았는지 그대로 인용해 줘`
4. `cargo test 실행해 줘`. 테스트 하나는 일부러 실패한다. 승인 창이 뜨면 승인한다.
5. 서브에이전트를 하나 띄워 줄 수를 세게 한다(문구는 에이전트별 절 참고).
6. `sleep 20 실행해 줘`. 승인 창이 뜨면 승인하고, 명령이 실행 중일 때(20초 안에) **Esc**를 누른다.
7. 세션을 끝낸 뒤 이어 열기(에이전트별 절 참고)로 방금 세션을 다시 열고 `안녕`을 보낸 뒤 끝낸다.
- 추가(가능하면, 6번과 7번 사이): `/compact`. 압축 이벤트는 헤드리스로 보지 못했다.

### Codex CLI

```sh
cd spikes/out/hook-lab && HOOKLOG_WARN=1 codex
```

- 이 폴더는 실행자의 `codex exec --trust`로 이미 신뢰된 프로젝트다(`~/.codex/config.toml`에 Codex가 3줄을 씀). 폴더 신뢰 창이 다시 뜨면 신뢰를 고른다.
- **hook 신뢰:** 프로젝트 hook 12개는 아직 검토되지 않았다. 세션이 열리면 hook 검토 안내가 뜰 수 있다. 뜨지 않아도 **먼저 `/hooks`를 입력**해 `.codex/hooks.json`의 hook 12개를 모두 신뢰한다. 이 신뢰는 Codex가 `~/.codex/config.toml`의 `[hooks.state."…/hook-lab/.codex/hooks.json:<이벤트>:0:0"]` 항목으로 저장한다. 화면에 보인 안내 문구와 고른 메뉴를 기억해 둔다(돌려줄 것 1).
- `/hooks`로 신뢰하고 싶지 않으면 대신 `HOOKLOG_WARN=1 codex --dangerously-bypass-hook-trust`로 연다. 이때는 저장되는 것이 없다. 어느 쪽을 썼는지 알려 준다.
- 사용자가 따로 설치한 전역 Codex hook과 플러그인도 함께 돈다. 실험 hook과는 상관없으니 그대로 둔다.
- 5번 문구: `서브에이전트 하나를 띄워서 src/lib.rs 줄 수를 세게 하고, 결과를 기다렸다가 알려 줘. 직접 세지 마.`
- 6번의 중단 키: **Esc**.
- 7번: `/exit`(또는 Ctrl+C 두 번)로 끝낸 뒤 같은 폴더에서 `HOOKLOG_WARN=1 codex resume --last`. `안녕`을 보내고 끝낸다.
- 실험이 끝난 뒤 신뢰를 지우고 싶으면 Codex의 `/hooks`에서 끄거나, `~/.codex/config.toml`에서 `hook-lab`이 들어간 `[projects…]`·`[hooks.state…]` 항목을 직접 지운다(실행자는 지우지 않는다).

### Copilot CLI

```sh
cd spikes/out/hook-lab && HOOKLOG_WARN=1 copilot
```

- **폴더 신뢰:** 이 폴더는 `~/.copilot/config.json`의 신뢰 폴더가 아니다. 시작할 때 폴더 신뢰 질문이 뜬다. 먼저 **이번 세션만 신뢰**를 고른다. 1번을 보낸 뒤 다른 터미널에서 `grep -c '"agent":"copilot"' spikes/out/hooks.jsonl`(레포 루트에서)이 0이면, 세션을 끝내고 다시 열어 **기억하고 신뢰**를 고른다(Copilot이 `trustedFolders`에 이 폴더를 쓴다). 어느 쪽에서 hook이 돌았는지 알려 준다(돌려줄 것 1).
- 5번 문구: `task 도구로 서브에이전트 하나를 띄워서 src/lib.rs 줄 수를 세게 하고, 결과를 기다렸다가 알려 줘. 직접 세지 마.`
- 6번의 중단 키: **Esc**.
- 7번: `/exit`로 끝낸 뒤 같은 폴더에서 `HOOKLOG_WARN=1 copilot --continue`. `안녕`을 보내고 끝낸다.
- 문서상 Copilot은 저장소의 `.claude/settings.local.json` hook도 읽는다. 기록에 Copilot 세션인데 `"agent":"claude"`인 줄이 생기면 그 사실 자체가 결과다. 그대로 둔다.

### Gemini CLI (선택: 설치와 로그인이 필요하다)

Gemini CLI는 설치되어 있지 않다. 실행자는 설치하지 않았다(네트워크와 계정 로그인이 필요함). Gemini 결과는 지금 모두 "문서 기준, 실측 대기"다. 해 볼 수 있으면 아래를 한다. 하지 않으면 "Gemini 건너뜀"이라고만 알려 준다.

1. 설치: `npm i -g @google/gemini-cli`. 전역 설치를 원하지 않으면 아래 명령의 `gemini`를 `npx @google/gemini-cli`로 바꿔 쓴다.
2. 버전 기록: `gemini --version`
3. 로그인: 아무 폴더에서 `gemini`를 한 번 열어 안내대로 로그인한 뒤 끝낸다.
4. 대화형 시나리오: `cd spikes/out/hook-lab && HOOKLOG_WARN=1 gemini`. 처음 열면 폴더 신뢰 질문과 프로젝트 hook 경고(처음 보는 hook)가 뜰 수 있다. 신뢰하고 진행하고, 보인 문구를 기억해 둔다. 위 할 일 1–7을 한다.
   - 5번 문구: `서브에이전트(invoke_agent)로 src/lib.rs 줄 수를 세게 하고 결과를 알려 줘. 직접 세지 마.` 서브에이전트 기능이 없다는 답이면 건너뛴다.
   - 6번의 중단 키: **Esc**.
   - 7번: `/quit`로 끝낸 뒤 `HOOKLOG_WARN=1 gemini --resume`(목록이 뜨면 방금 세션). 옵션 이름이 다르면 `gemini --help`에서 이어 열기 옵션을 찾는다.
   - 3번 답에 `<hook_context>` 표시가 있는지 함께 본다(AfterTool로 들어온 경고라는 뜻).
5. 헤드리스 두 번(같은 폴더에서):

   ```sh
   HOOKLOG_OUT=$PWD/../hooks-headless-gemini.jsonl gemini -p "src/lib.rs 줄 수를 세 줘"
   HOOKLOG_WARN=1 HOOKLOG_OUT=$PWD/../hooks-headless-gemini.jsonl gemini -p "src/lib.rs의 mul 함수 바로 위에 '/// 곱셈' 주석 한 줄을 추가해 줘" --approval-mode auto_edit
   ```

   `--approval-mode auto_edit`이 없다는 오류가 나면 `gemini --help`에서 수정을 자동 승인하는 옵션(예: `--yolo`)으로 바꾼다. 끝나면 `git -C . checkout src/lib.rs`로 되돌린다.

### 돌려줄 것

1. 에이전트별 hook 신뢰 절차: Codex는 `/hooks` 화면에 보인 문구와 고른 메뉴(또는 `--dangerously-bypass-hook-trust`를 썼는지), Copilot은 폴더 신뢰 질문의 문구와 고른 항목, Gemini는 폴더 신뢰와 hook 경고 문구.
2. 에이전트별 3번 답 전체(그대로 복사).
3. 에이전트별로 2번, 4번, 6번에서 승인 창이 떴는지(예/아니오).
4. 에이전트별로 6번에서 Esc를 누른 시점(대략 몇 초 뒤였는지)과 화면에 보인 것.
5. 에이전트별로 7번 이어 열기에서 무엇이 보였고 어느 항목을 골랐는지. `/compact`를 했는지.
6. Gemini: 했다면 `gemini --version` 출력과 헤드리스 두 번을 실행했다는 알림. 안 했다면 "Gemini 건너뜀".
7. 끝났다는 알림. 기록 파일 `spikes/out/hooks.jsonl`과 `spikes/out/hooks-headless-gemini.jsonl`은 실행자가 직접 읽으므로 붙이지 않아도 된다.

## Task 5 — 오버레이와 메뉴바 체크리스트 — 완료 (실행자가 대신 수행, 2026-12-15; 항목 7은 생략)

목적: 질문 5(투명 오버레이 창)와 질문 6(메뉴바)의 사람 눈으로만 볼 수 있는 항목을 확인한다. 실행자는 원 3개가 화면 아래에 보이는 것, 메뉴바 아이콘이 생긴 것, Dock 아이콘이 없는 것(앱 종류 `UIElement`)까지 자동으로 확인했다.

### 실행 (레포 루트에서)

```sh
cargo run --release --manifest-path spikes/probe/Cargo.toml --bin overlay
```

- 주 모니터(메뉴 막대가 있는 화면) 아래쪽 200pt 띠에 단색 원 3개가 좌우로 움직인다. 메뉴바 오른쪽에 채운 원 아이콘이 생긴다.
- 터미널(stderr)에 로그가 찍힌다: `window level = …`, `hittest on`/`hittest off`(커서가 원 위에 들어가고 나올 때), `clicked pet N`(N은 원의 색으로 정해진다: 빨강 = 1, 초록 = 2, 파랑 = 3. 원은 서로 지나쳐 가므로 왼쪽부터 세지 않는다), 메뉴 이벤트, 종료 때 `winit CursorMoved count: …`.
- 터미널 창이 원에 가려지지 않게 위쪽에 둔다.

### 다른 방식으로 띄우기 (다시 빌드하지 않아도 된다)

항목이 실패하면 아래 스위치로 한 번씩 다시 띄워 같은 항목을 본다. 여러 개를 함께 써도 된다.

| 스위치 | 뜻 | 볼 항목 |
|---|---|---|
| `--level status` | 창 레벨을 `NSStatusWindowLevel`(25)로. 기본은 `NSScreenSaverWindowLevel`(1000) | 1, 8 |
| `--level popup` | 창 레벨을 `NSPopUpMenuWindowLevel`(101)로 | 1, 8 |
| `--panel` | 창을 `NSPanel`(nonactivating, 키 창이 되지 않음)로 바꾼다 | 5 |
| `--pets N`, `--fps F` | 원 개수(기본 3), 초당 프레임(기본 12) | 필요할 때 |

예: `cargo run --release --manifest-path spikes/probe/Cargo.toml --bin overlay -- --panel --level status`

### 할 일

1. Safari나 터미널을 전체화면으로 바꿔도 원이 보인다.
2. 데스크톱(Space)을 오가도 원이 따라온다. Space가 하나뿐이면 Mission Control 위쪽 `+`로 하나 만들어 오간다.
3. Mission Control을 열었을 때 이 창이 창 목록(썸네일)으로 잡히지 않는다.
4. 원이 없는 곳(띠 안의 빈 곳 포함)을 클릭하면 아래 창이 클릭된다. 텍스트 선택, 버튼 누르기를 해 본다.
5. 다른 앱(예: 텍스트 편집기나 터미널)에 타이핑하던 중에 원을 클릭한다. 터미널에 `clicked pet N`이 찍히고(누른 원의 색과 N이 맞는지도 본다: 빨강 1, 초록 2, 파랑 3), 타이핑하던 창이 계속 입력을 받는지(클릭 직후 바로 글자를 쳐 본다), 메뉴 막대 왼쪽의 앱 이름이 바뀌지 않는지 본다. 기본 실행과 `--panel` 실행을 **둘 다** 본다.
6. 메뉴바 아이콘을 누르면 메뉴(`tick N`, `이름표 표시`, `종료`)가 열린다. `이름표 표시`를 눌러 체크가 토글되는지(다시 열어 확인, 터미널에 `menu: 이름표 표시 = …`), 메뉴를 **연 채로** 몇 초 두었을 때 `tick N`의 숫자가 올라가는지, 아니면 닫았다 다시 열 때만 바뀌는지 본다.
7. 시스템 설정 → 디스플레이에서 해상도를 바꾸거나 보조 모니터를 연결·해제해도 원이 주 모니터 아래에 붙어 있다(1초 안에 다시 붙으면 터미널에 `screen changed: re-placed strip`).
8. 시스템 설정 → 데스크톱 및 Dock에서 "Dock 자동으로 가리기와 보기"를 켜고 끌 때, 원이 Dock 위에 그려지는지 Dock에 가려지는지 본다.

### 항목 5 참고

- hit-test는 폴링으로 켜진다. 커서가 원 위에 들어온 직후(12fps에서 약 83ms 안)에 아주 빠르게 클릭하면 클릭이 아래 창으로 새어 나갈 수 있다. 항목 5를 실패로 적기 전에 천천히 다시 시도한다.
- `--panel`은 실행 중에 창 클래스를 NSPanel로 바꾼다. 창을 만든 뒤에 설정하면 `nonactivatingPanel`이 적용되지 않을 수 있다. `--panel`에서도 항목 5가 실패하면 결과를 적되, 패널 방식이 불가능하다는 증거로 보지 않는다. `--panel`이 켜진 채 메뉴 `종료`로 끝내는 경로는 이번이 처음 실행이다. 비정상 종료(크래시)가 나면 알려 준다.

### 끝내기

메뉴바 아이콘 → `종료`. 메뉴가 안 되면 터미널에서 Ctrl-C. 끝난 뒤 `pgrep -x overlay`가 아무것도 출력하지 않아야 한다.

### 돌려줄 것

1. 항목 1–8마다 예/아니오와 관찰 한 줄. 실패한 항목은 어떤 스위치로 다시 해 봤는지와 그 결과.
2. 항목 5: 기본 실행과 `--panel` 실행 각각에서 포커스를 뺏었는지(예/아니오).
3. 항목 6: 열린 메뉴에서 `tick N`이 바로 갱신됐는지, 다시 열 때만 갱신됐는지.
4. 항목 8: 원이 Dock 위에 보였는지, Dock에 가려졌는지(자동 가리기 켬·끔 각각).
5. `--panel`로 실행 중 `종료`했을 때 crash 여부.
6. `종료`로 끝냈다면 터미널 마지막 줄 `winit CursorMoved count: hittest off=… on=…`.

## Task 6 — 슬라임 7마리 오버레이 보기 — 완료 (실행자가 대신 수행, 2026-12-15; 항목 2는 배경화면 대신 흰 창으로 봐서 추정)

목적: 질문 7(렌더 비용과 팔레트 치환)에서 실행자가 눈으로 볼 수 없었던 것을 확인한다. 이 실행 환경에는 화면 기록 권한이 없어 `screencapture`가 배경화면만 찍혔다. 그래서 실행자는 layer 트리를 프로세스 안에서 그려(`--snapshot`) 다섯 그리기 방식(`strip`, `layers`, `cells`, `frames`, `surfaces`)의 결과가 픽셀 단위로 같은지만 확인했다.

### 준비 (레포 루트에서, 한 번만)

```sh
spikes/assets.sh
```

pixelfx를 `spikes/out/pixelfx`에 내려받고 시트를 `spikes/out/assets/`에 굽는다(Node 필요, npm install은 필요 없음).

### 실행

```sh
cargo run --release --manifest-path spikes/probe/Cargo.toml --bin overlay -- --pets 7 --sheet spikes/out/assets/layers --present surfaces
```

- 주 모니터 아래쪽에 슬라임 7마리가 뛰면서 좌우로 움직인다. 색은 왼쪽부터가 아니라 번호 순서로 1 초록, 2 파랑, 3 보라, 4 주황, 5 분홍, 6 청록, 7 노랑이다(클릭하면 터미널에 `clicked pet N`).
- 끝내기: 메뉴바 아이콘 → `종료`, 또는 터미널에서 Ctrl-C.

### 할 일

1. **어두운 배경화면**에서 7마리를 본다. 색마다 슬라임이 또렷한지, glow(몸 주변 빛 번짐)가 그 색으로 보이는지.
2. **밝은 배경화면**(시스템 설정 → 배경화면에서 밝은 단색)으로 바꿔 같은 것을 본다. glow 자리가 회색·검은 얼룩처럼 보이는지, 그 색의 옅은 빛으로 보이는지.
3. 내장 Retina 화면에서도 본다: 위 명령 끝에 `--screen 1`을 붙인다(이 기기에서 1번이 배율 2인 내장 화면이었다). 픽셀이 뭉개지지 않고 각진 픽셀 그대로 보이는지.
4. 슬라임 몸 위를 클릭하면 터미널에 `clicked pet N`이 찍히고, 몸 둘레의 빛 번짐(glow) 위를 클릭하면 아래 창이 클릭되는지.

### 돌려줄 것

1. 항목 1, 2: 색마다 구별되는지(예/아니오), 밝은 배경에서 glow가 얼룩처럼 보이는지(예/아니오와 한 줄 관찰).
2. 항목 3: 픽셀이 각지게 보이는지, 흐릿한지.
3. 항목 4: 몸 클릭이 잡히는지, glow 위 클릭이 아래로 통과하는지(예/아니오).

## Task 7 — 서명 안 한 .app/.dmg, hook 경로, 로그인 항목

목적: 질문 8을 실제 다운로드 조건에서 확인한다. ad-hoc 서명한 앱을 격리 표시(quarantine)가 붙은 dmg로 받았을 때 다음을 본다. (1) Gatekeeper가 어떻게 막고 "그래도 열기"로 어떻게 풀리는지. (2) dmg에서 바로 열면 App Translocation 경로에서 도는지, 앱이 그것을 알아채는지. (3) 승인 전후에 hook 명령(`/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app hook`)이 도는지. (4) 로그인 항목을 `SMAppService`와 LaunchAgent 중 무엇으로 할지.

실행자가 자동으로 확인한 것: ad-hoc 서명(`Signature=adhoc`), `codesign --verify --deep --strict` 통과, dmg 안에 앱과 `Applications` 바로가기가 있음, 격리 표시가 없어도 `spctl --assess` 결과는 `rejected`, 번들 안의 `probe_app hook`은 종료 코드 0이고 출력이 없음, (`sec_translocate_bundle`을 추가하기 전 빌드로) `open`으로 띄운 앱이 로그에 `translocation=false sec_translocate=false`를 적음. 새 빌드는 `hook` 하위 명령만 실행해 봤고, 앱을 띄워 새 `sec_translocate_exe`/`sec_translocate_bundle` 줄을 본 적은 없음. 격리 표시가 붙은 앱을 실제로 열어 보는 것, 시스템 설정 클릭, 로그아웃은 사람만 할 수 있다.

### 로그와 메뉴

- 로그 파일: `~/Library/Logs/agentpet-probe/probe-app.log`. 한 줄씩 덧붙는다. `PROBE_APP_LOG` 환경 변수로 바꿀 수 있지만 이 체크리스트에서는 기본 위치를 쓴다. 앱은 cwd를 알 수 없는 곳에서 돌기 때문에 고정 위치에 쓴다.
  - 앱 시작: `… pid=N start exe=<실행 파일 경로> translocation=<경로에 /AppTranslocation/이 있음> sec_translocate_exe=<실행 파일 경로에 대한 SecTranslocateIsTranslocatedURL 결과> sec_translocate_bundle=<.app 번들 경로에 대한 결과> cwd=… ppid=… xpc=<XPC_SERVICE_NAME> sm=<SMAppService 상태> plist=<LaunchAgent plist 있음>`
  - hook 호출: `… pid=N hook event=<hook_event_name> bytes=<stdin 크기> exe=<실행 파일 경로>`
  - 메뉴: `menu sm-on …`, `menu la-on …`, `menu off …`, `quit`
- 메뉴바 아이콘은 **속이 빈 고리**다(Task 5 overlay의 채운 원과 다르다). 메뉴 구성은 다음과 같다.
  - 상태 행: `SMAppService: <상태> · LaunchAgent plist: 있음/없음`. 2초마다 갱신된다.
  - `로그인 항목 켜기 (SMAppService)`, `로그인 항목 켜기 (LaunchAgent)`
  - `끄기`: 켜져 있는 쪽을 모두 끈다. SMAppService는 상태와 관계없이 항상 `unregister`를 부르고 결과를 로그에 적는다(등록이 없을 때의 오류는 정상이다).
  - `종료`
- 로그를 볼 터미널을 하나 띄워 둔다. 파일이 아직 없어도 된다.

```sh
tail -F ~/Library/Logs/agentpet-probe/probe-app.log
```

### 준비 (레포 루트에서. 실행자가 하거나 사용자가 직접)

```sh
cd <agent-pet 레포 경로>   # agent-pet 레포 루트
cargo build --release --manifest-path spikes/probe/Cargo.toml
sh spikes/bundle.sh
cp spikes/out/ProbeAgentPet.dmg ~/Downloads/ && xattr -w com.apple.quarantine "0083;$(printf %x $(date +%s));Safari;" ~/Downloads/ProbeAgentPet.dmg
xattr -p com.apple.quarantine ~/Downloads/ProbeAgentPet.dmg   # 0083;…;Safari; 가 나와야 한다
ls -d /Applications/ProbeAgentPet.app 2>/dev/null && echo "이전 실험 사본이 있다. 아래 '정리'부터 한다"
```

### 할 일 (차례대로)

계획의 단계 2(`/Applications`로 드래그해서 실행)를 아래 2번과 4번으로 나눴다. 3번의 "승인 전" 명령은 `/Applications` 사본을 **처음 열기 전에** 실행해야 의미가 있기 때문이다.

1. **dmg 안에서 바로 실행한다.** Finder에서 `~/Downloads/ProbeAgentPet.dmg`를 더블클릭하고, 열린 dmg 창에서 `ProbeAgentPet`을 더블클릭한다. `/Applications`로 옮기지 않는다.
   - 차단 창이 뜰 것으로 예상한다. macOS 15 기준 문구는 "'ProbeAgentPet' 열리지 않음 … Apple은 'ProbeAgentPet'에 Mac에 손상을 입히거나 개인정보를 침해할 수 있는 악성 코드가 없음을 확인할 수 없습니다."이고, 버튼은 `완료`와 `휴지통으로 이동`이다. **`완료`를 누른다**(휴지통이 아니다). macOS 27.2의 실제 문구가 다르면 그대로 적어 준다.
   - 시스템 설정 › **개인정보 보호 및 보안**을 열고 맨 아래 **보안** 부분으로 내려간다. "'ProbeAgentPet'이(가) Mac을 보호하기 위해 차단되었습니다." 옆의 **`그래도 열기`**를 누른다. 다시 뜨는 창에서도 `그래도 열기`를 누르고 암호나 Touch ID로 승인한다. 이 버튼은 차단된 뒤 한동안(약 1시간)만 보인다. 설정 화면을 바로 여는 명령:
     ```sh
     open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension"
     ```
   - 메뉴바에 고리 아이콘이 생기면 로그의 `start` 줄을 본다. `exe=`가 `/private/var/folders/…/AppTranslocation/…/ProbeAgentPet.app/…`인지, `translocation=`, `sec_translocate_exe=`, `sec_translocate_bundle=`가 모두 `true`인지(셋이 서로 다르면 어느 것이 다른지) 확인한다.
   - dmg 안 앱의 격리 표시도 적는다: `xattr -l /Volumes/ProbeAgentPet/ProbeAgentPet.app`
   - 메뉴 → `종료`.
2. **`/Applications`로 옮긴다(아직 열지 않는다).** dmg 창에서 `ProbeAgentPet`을 같은 창의 `Applications` 바로가기로 드래그한다. 그다음 dmg를 꺼낸다(Finder 사이드바의 꺼내기 버튼, 또는 `hdiutil detach /Volumes/ProbeAgentPet`). 격리 표시가 따라왔는지 본다:
   ```sh
   xattr -l /Applications/ProbeAgentPet.app
   ```
3. **승인 전에 hook 명령을 실행한다.** `/Applications` 사본을 열기 **전에** 터미널에서 실행한다. 출력, 종료 코드, 뜨는 창이 있으면 그 문구를 적는다. 로그에 `hook` 줄이 생겼는지도 본다.
   ```sh
   echo '{}' | /Applications/ProbeAgentPet.app/Contents/MacOS/probe_app hook; echo $?
   ```
4. **`/Applications`에서 실행하고, 승인한 뒤 hook을 확인한다.**
   - Finder에서 `/Applications/ProbeAgentPet`을 더블클릭한다. 다시 막히는지, `그래도 열기`가 다시 필요한지 적는다. 필요하면 1번처럼 승인한다. 로그 `start` 줄에서 `exe=/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app`, `translocation=false`, `sec_translocate_exe=false`, `sec_translocate_bundle=false`를 확인한다.
   - 승인한 뒤 3번 명령을 다시 실행해 결과를 적는다. 기대값: 출력 없음, `0`, 로그에 `hook event=- bytes=2 exe=/Applications/…` 한 줄.
   - hook-lab의 Claude Code PreToolUse hook을 이 실행 파일로 바꾸고(나머지 이벤트는 그대로 hooklog), 대화형 세션에서 도구를 쓰게 한다:
     ```sh
     cd <agent-pet 레포 경로>   # agent-pet 레포 루트
     PROBE_APP_HOOK=1 sh spikes/hook-lab.sh
     grep -n '"PreToolUse"' spikes/out/hook-lab/.claude/settings.local.json   # …/probe_app hook 이 보여야 한다
     cd spikes/out/hook-lab && claude
     ```
     세션에 `src/lib.rs를 읽고 한 줄로 요약해 줘`를 보낸다. 로그에 `hook event=PreToolUse … exe=/Applications/ProbeAgentPet.app/Contents/MacOS/probe_app` 줄이 찍히는지 본다. `/exit`로 끝낸 뒤 hook-lab 설정을 되돌린다: `cd <agent-pet 레포 경로> && sh spikes/hook-lab.sh`
5. **로그인 항목을 확인한다.** `/Applications`에서 띄운 앱의 메뉴로 한다.
   - **SMAppService**:
     1. `로그인 항목 켜기 (SMAppService)`를 누른다. 로그의 `menu sm-on register=… status=…` 줄, 메뉴 상태 행, 뜨는 macOS 알림 문구를 적는다.
     2. 시스템 설정 › 일반 › **로그인 항목 및 확장 프로그램**에 무엇이 어떤 이름으로 보이는지 본다(`open "x-apple.systempreferences:com.apple.LoginItems-Settings.extension"`). 상태가 `RequiresApproval`이면 그 화면에서 켜고, 상태 행이 `Enabled`로 바뀌는지 본다.
     3. 메뉴 → `종료`를 누른 뒤 **로그아웃하고 다시 로그인**한다. 앱이 저절로 뜨는지 본다(메뉴바 고리 아이콘, 로그의 새 `start` 줄과 그 줄의 `xpc=` 값).
     4. 메뉴 → `끄기`를 누르고, 로그의 `menu off …` 줄과 상태 행을 적는다. 기대값은 `NotRegistered`다.
   - **LaunchAgent**:
     1. `로그인 항목 켜기 (LaunchAgent)`를 누른다. 앱이 `~/Library/LaunchAgents/io.github.junjuny0227.agentpet.probe.plist`를 쓰고 `launchctl bootstrap gui/<uid> …`를 부른다. `RunAtLoad`라서 **곧바로 두 번째 인스턴스(고리 아이콘 하나 더)가 뜰 수 있다**.
     2. 로그의 `menu la-on … bootstrap exit=…` 줄, 새 `start` 줄(`xpc=io.github.junjuny0227.agentpet.probe`이면 launchd가 띄운 것), 알림 문구, 로그인 항목 설정 화면을 적는다. 아래 명령 출력의 앞부분도 적는다:
        ```sh
        launchctl print gui/$(id -u)/io.github.junjuny0227.agentpet.probe | head -20
        ```
     3. 두 인스턴스 모두 메뉴 → `종료`를 누른 뒤 **로그아웃하고 다시 로그인**한다. 앱이 저절로 뜨는지 본다.
     4. 메뉴 → `끄기`를 누른다. 앱은 plist를 지운 뒤 `launchctl bootout`을 부른다. 그래서 launchd가 띄운 인스턴스에서 눌렀다면 그 앱이 바로 끝나는 것이 정상이다. `ls ~/Library/LaunchAgents/io.github.junjuny0227.agentpet.probe.plist`가 "No such file"로 나와야 한다.

### 정리 (계획 Step 3)

먼저 앱 메뉴의 `끄기`로 두 로그인 항목을 끈다. `SMAppService` 등록이 남은 채로 앱을 지우면 로그인 항목 목록에 흔적이 남을 수 있다. 그다음 레포 루트에서 실행한다:

```sh
osascript -e 'tell application id "io.github.junjuny0227.agentpet.probe" to quit' 2>/dev/null
launchctl bootout gui/$(id -u)/io.github.junjuny0227.agentpet.probe 2>/dev/null
hdiutil detach /Volumes/ProbeAgentPet 2>/dev/null
rm -rf /Applications/ProbeAgentPet.app ~/Downloads/ProbeAgentPet.dmg ~/Library/LaunchAgents/io.github.junjuny0227.agentpet.probe.plist
launchctl list | grep agentpet.probe     # 아무것도 나오지 않아야 한다
pgrep -lf probe_app                      # 아무것도 나오지 않아야 한다
sh spikes/hook-lab.sh                    # hook-lab PreToolUse를 hooklog로 되돌린다(4번에서 이미 했어도 다시 해도 된다)
```

정리 뒤 시스템 설정 › 일반 › 로그인 항목 및 확장 프로그램에 ProbeAgentPet이 남아 있지 않은지 확인한다.

로그 파일은 "돌려줄 것"을 보낸 뒤 지운다: `rm -rf ~/Library/Logs/agentpet-probe`

### 돌려줄 것

1. 1번: 차단 창의 제목·본문·버튼 문구(그대로), 시스템 설정에서 누른 버튼의 이름과 위치, 암호나 Touch ID를 물었는지, `xattr -l /Volumes/ProbeAgentPet/ProbeAgentPet.app` 출력, 로그 `start` 줄 전체.
2. 2번: `xattr -l /Applications/ProbeAgentPet.app` 출력.
3. 3번: 명령의 출력, 종료 코드, 뜬 창의 문구, 로그에 `hook` 줄이 생겼는지.
4. 4번: `/Applications` 사본이 다시 막혔는지(예/아니오, 막혔다면 문구), 로그 `start` 줄, 승인 뒤 명령의 출력과 종료 코드, 대화형 세션에서 찍힌 `hook event=PreToolUse …` 줄. 줄이 안 찍혔다면 Claude Code 화면에 나온 hook 오류.
5. 5번 `SMAppService`: 메뉴 상태 행(누르기 전, 누른 뒤, 끈 뒤), 로그의 `menu sm-on`·`menu off` 줄, 알림 문구, 로그인 항목 설정 화면에 보인 이름과 위치(앱 목록인지 "백그라운드에서 허용" 쪽인지), 재로그인 뒤 자동 실행 여부와 그때의 `start` 줄.
6. 5번 LaunchAgent: 위와 같은 항목, 켜자마자 두 번째 인스턴스가 떴는지, `launchctl print` 앞부분, 재로그인 뒤 자동 실행 여부와 `start` 줄(`xpc=` 값), `끄기` 뒤 plist가 지워졌는지.
7. 전체 로그: `cat ~/Library/Logs/agentpet-probe/probe-app.log`. 홈 경로는 그대로 보내도 된다. 결과 문서에 옮길 때 `/Users/dev`로 바꾼다.
8. 정리 명령 뒤 `launchctl list | grep agentpet.probe`와 `pgrep -lf probe_app`의 출력. 둘 다 비어 있어야 한다.
9. 시스템 설정 › 일반 › 로그인 항목 및 확장 프로그램에 ProbeAgentPet이 남아 있지 않은지(스크린샷 또는 예/아니오).
