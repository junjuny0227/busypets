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
