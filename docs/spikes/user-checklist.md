# 사용자 체크리스트 (계획 1 실현 가능성 실험)

실행자가 대신할 수 없는 단계를 모았다. 각 절의 "돌려줄 것"을 실행자에게 붙여 주면 된다.

## Task 2 — Claude Code 대화형 시나리오

목적: 헤드리스 실행(`claude -p`)으로는 볼 수 없는 이벤트를 대화형 세션에서 기록한다. Esc 뒤의 이벤트 순서, 승인 창의 PermissionRequest와 Notification, `/compact`, `/clear`, `claude --resume`을 본다. hook은 `spikes/out/hook-lab/.claude/settings.local.json`(프로젝트 범위)에만 등록되어 있고, 사용자 전역 설정은 바꾸지 않았다.

### 준비 (레포 루트에서)

```sh
cd <agent-pet 레포 루트>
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

## Task 3 — Codex / Gemini / Copilot 대화형 시나리오

목적: 헤드리스 실행(`codex exec`, `copilot -p`)으로 볼 수 없는 것을 대화형 세션에서 기록한다. hook 신뢰 절차, 대화형에서 받은 경고 인용, 승인 창의 이벤트, Esc 뒤의 이벤트 순서, `/compact`, 이어 열기, 그리고 질문 3용 대화형 hook 값이다. hook은 `spikes/out/hook-lab/` 안의 프로젝트 범위 파일(`.codex/hooks.json`, `.github/hooks/hooklog.json`, `.gemini/settings.json`)에만 있다. 실행자는 에이전트의 전역 설정 파일을 고치지 않았다. 에이전트가 스스로 쓴 것은 결과 문서 질문 1 "에이전트가 스스로 바꾼 전역 상태"에 적었다.

세 에이전트 모두 기록은 `spikes/out/hooks.jsonl`(기본 경로)에 쌓인다. 줄마다 `agent` 필드로 나뉜다.

### 준비 (레포 루트에서, 한 번만)

```sh
cd <agent-pet 레포 루트>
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
