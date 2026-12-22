# AGENTS.md

<!-- omh:agent-instructions:begin -->
## 기준 문서

- 제품 결정의 기준은 `docs/superpowers/specs/2026-12-15-agent-pet-design.md`이다. 구현 순서와 인터페이스는 `docs/superpowers/plans/2026-12-15-0[1-5]-*.md`를 따른다. 각 계획 첫머리의 Global Constraints와 Review Focus를 먼저 읽는다.
- 계획은 1(실현 가능성 실험) → 2(Core) → (3 아트, 2와 병행 가능) → 4(App, macOS) → 5(배포) 순서다.
- 계획 1의 결과 문서 `docs/spikes/01-feasibility.md`가 계획 2–5의 입력이다. 계획 2–5의 `[실험 N]` 표시는 2026-12-15에 모두 고쳤다. 실행 중 결과 문서와 다른 점을 찾으면 그 계획 끝 "변경 기록"에 적는다.
- 계획 실행 규칙: 계획 안의 Task와 Step을 순서대로 하고 체크박스를 채운다. "(사용자)"로 표시된 단계에서는 멈추고 사용자에게 할 일을 한 번에 정리해 전달한 뒤 결과를 받는다. 계획과 다르게 정한 것은 그 계획의 "변경 기록"과 스펙에 함께 적는다.

## 현재 상태와 다음 할 일

- 계획 1(실현 가능성 실험)은 끝났다. 결과는 `docs/spikes/01-feasibility.md`, 스펙은 그 결과로 고쳤다.
- 계획 2(Core)는 브랜치 `feat/core`에서 코드 Task 1–14와 리뷰 수정까지 끝났다(2026-12-16). Task 14 Step 5(Claude·Codex 대화형 실측)는 통과했다(2026-12-16, 계획 2 "변경 기록"). Gemini CLI가 종료되어 Gemini 연결부는 브랜치 `feat/antigravity`에서 Antigravity CLI 연결부로 바꿨다(2026-12-16, 계획 2 Task 11). 사용자 범위 실측(Task 10·12 Step 0, Task 11 Step 5)도 2026-12-16에 끝나 계획 2에 남은 "(사용자)" 단계는 없다. Codex `transcript-head`와 Copilot 사용자 범위 값은 실측값이다. 대화형 Codex의 에이전트 pid는 TUI가 아니라 공유 `codex app-server` 데몬이라 프로세스 정리 규칙이 듣지 않는다(SessionEnd·조용한 시간 규칙이 맡는다). 밖에서 되돌린 수정은 주기 재계산 때 충돌을 푼다(파일 단위, 기록 때와 HEAD가 같을 때만). 계획 2와 Antigravity 연결부는 `main`에 합쳤다(2026-12-16).
- 코드베이스 분석에서 찾은 문제를 브랜치 `fix/conflict-release`에서 고쳐 `main`에 합쳤다(2026-12-22, 계획 2 "변경 기록"): 머지·커밋 뒤 충돌 해제, git 호출 마감, 종료 대기 상한, snapshot 순서, 경고 기록 정리, `engine.rs` 분리. git은 `pet_git::run_with_deadline`으로만 실행한다(`.output()`을 직접 부르지 않는다).
- 계획 3(아트, `feat/art`)은 끝났다. 슬라임 시트 25개(상태 17, 이펙트 8), 8색 팔레트, 아이콘을 사용자가 승인했고(2026-12-16, `art/APPROVALS.md`) `main`에 합쳤다. PNG를 다시 구울 때는 `/opt/homebrew/bin/node`를 쓴다(`art/README.md`).
- 계획 4(App, 브랜치 `feat/app`)의 코드는 끝났고 로컬 `main`에 합쳤다(2026-12-17, push 안 함). 펫 클릭이 포커스를 뺏는 문제(Task 6)는 처음부터 `NonactivatingPanel`로 만든 NSPanel + `acceptsFirstMouse` + accessory 정책으로 풀었다.
- 계획 4에 남은 것: Task 12 Step 1은 체크하지 않았다: 배율 2 화면에서 펫 7마리 Idle5/Typing2는 0.94%로 예산 안에 들었지만(멈춘 펫 애니메이션을 Core Animation에 맡김, 2026-12-17), 4초마다 상태가 바뀌는 순환 장면은 1.98%다(시트 캐시를 둘지는 사용자 결정). Step 2의 클릭이 필요한 항목(드래그, 설정 창 컨트롤, 메뉴, 펫 클릭 포커스)과 사용자 항목(로그아웃·로그인, 모니터, 배율 1)은 `docs/qa/app-checklist.md`에 남았다. 알림창이 떠 있는 동안 CPU가 86–95%이던 버그는 고쳤다(0.10%).
- 계획 밖으로 사용자 결정에 따라 더한 기능(2026-12-16, 모두 계획 4 "변경 기록"과 스펙에 있다): 완료(Done)는 확인할 때까지 남는다. Codex·Copilot·Antigravity 대화형 세션은 연 순간 펫이 뜨고(`pet_engine::opened`), 에이전트 프로세스가 끝나면 펫이 나간다(`Engine::with_alive`). 앱 데이터 폴더(`~/Library/...`)의 세션은 백그라운드로 보고, 감시로만 찾은 세션은 3초 뒤에 띄운다. 펫 크기·글자 크기, 이름표 브랜치 표시(`이름 · 브랜치`, 호버 말풍선은 2026-12-17에 없앴다), 네이티브 설정 창(`ui/settings_model.rs` + `platform/macos/settings_window.rs`), 짧은 메뉴, 펫 드래그(끄는 동안 화면 전체 높이, 잡힌 모습 `held`), 고정 자리 없이 돌아다니는 펫(2026-12-17), Building 패턴 즉시 반영, 내장 펫은 slime(기본), axolotl, redpanda, penguin, dragon 다섯(2026-12-22 사용자 결정. cat·dog 초안은 뺐고 `5b70010`에서 되살린다), 이름표 높이는 펫의 지금 자세 머리를 따른다(2026-12-22)와 사용자 펫 폴더(`<데이터 폴더>/pets/<id>/pet.toml`, 2026-12-17).
- 계획 5(배포)는 브랜치 `ci/release`에서 Task 1–5를 끝냈고 PR #1로 `main`에 합쳤다(2026-12-17, 작업 폴더 `../busypets-release`는 지웠다). Task 4a(자동 업데이트)도 끝났다. `v0.1.0`과 `v0.1.1`을 공개했고(2026-12-17), 0.1.0에서 0.1.1로 가는 실제 자동 업데이트를 확인했다(`docs/release-checklist.md`). `v0.1.2`(편집기가 띄운 Copilot 런타임에 펫이 뜨던 문제 수정)도 공개했다(2026-12-19). `v0.1.3`(머지 뒤 충돌 해제, git 호출 마감)을 공개했고 사이트가 릴리스 태그에서 자동으로 배포됐다(2026-12-22). `v0.1.4`(앱을 다시 켜도 열린 세션의 펫 유지)도 공개했다(2026-12-22). `v0.1.5`(우파루파 펫, 이름표 높이)도 공개했다(2026-12-22). `v0.1.6`(레서판다·목도리 펭귄·꼬마 용)도 공개했다(2026-12-22). `v0.1.7`(쉬는 펫이 더 자주, 더 멀리 산책)도 공개했다(2026-12-22). `v0.2.0`(소리 알림, 기다리는 에이전트로 가기 ⇧⌥⌘P)도 공개했다(2026-12-22). `v0.3.0`(메뉴의 업데이트 확인, 1시간마다 자동 확인)도 공개했다(2026-12-22). Task 6 Step 3의 로그인 항목·삭제 확인은 남았다.
- 헬로키티·쿠로미(© Sanrio)는 공개 저장소와 릴리스에 넣지 않는다(2026-12-17 사용자 결정, 전준연). git 기록에서도 뺐고, 팩·소스·캡처는 저장소 밖 `../busypets-private-pets/`에 있다. 사용자 펫 폴더로 개인적으로만 쓴다. 그 파일을 저장소에 복사하지 않는다.
- 자동 업데이트는 Repot 방식으로 정했다(2026-12-17 사용자 결정, 전준연, 계획 5 Task 4a): 서명된 `latest.json` + minisign, 코드 서명·공증 없음. 서명 비밀 키는 `~/.config/busypets-release/update.key`(저장소 밖, 백업 필요)이고 GitHub Secret `BUSYPETS_UPDATE_KEY`에 등록했다(2026-12-17). debug 빌드에서만 `BUSYPETS_UPDATE_URL`(127.0.0.1 허용)과 `BUSYPETS_UPDATE_AUTO_INSTALL=1`이 듣는다. `dev-app.sh`는 버전을 `Cargo.lock`에서 읽으므로 버전을 바꾼 뒤에는 `cargo build`를 먼저 한다.
- 소개 사이트 `site/`는 `.github/workflows/pages.yml`로 https://junjuny0227.github.io/busypets/ 에 배포한다(2026-12-18 사용자 요청, Pages 소스는 GitHub Actions). 릴리스 공개 때는 태그에서 배포하므로 `github-pages` 환경이 `main`과 태그 `v*`를 허용한다(2026-12-22). 스프라이트·글꼴 subset·버전은 빌드 때 `assets/`와 `Cargo.toml`에서 만든다(`site/vite-plugins/busypets-assets.ts`). 헬로키티·쿠로미·cat·dog는 넣지 않는다(테스트가 막는다).
- 정해지지 않은 것: Windows·Linux 설정 창은 그 OS를 시작할 때 고른다(설정 규칙은 `settings_model`에 모아 둔다).
- 펫 클릭은 그 펫의 에이전트 창(cmux, iTerm2, Terminal.app, Orca, VS Code 등)을 앞으로 띄우고, 세션의 상태·마지막 도구는 메뉴바 세션 목록 행에서 본다(2026-12-16 사용자 결정, 2026-12-17 호버 말풍선 제거, 계획 4 Task 7a, 스펙 6.6.1).
- 정식 이름은 `busypets`다(2026-12-15 결정): 실행 파일·패키지 `busypets`, 번들 ID `io.github.junjuny0227.busypets`, 저장소 `junjuny0227/busypets`, 환경 변수 접두사 `BUSYPETS_`. 저장소는 `junjuny0227/busypets`(로컬 `~/Developer/junjuny0227/busypets`)이고, 이전 로컬 저장소 `agent-pet`의 기록을 합쳐 가져왔다. 스펙 파일 이름 `2026-12-15-agent-pet-design.md`는 기존 참조 때문에 그대로 둔다. 계획 1 결과 문서와 샘플의 `agent-pet`은 당시 기록이라 바꾸지 않는다.
- 저장소 라이선스는 MIT다(루트 `LICENSE`, 2026-12-15). 사용자가 정할 것으로 남은 항목은 없다.
- 각 계획을 시작하기 전에 그 계획의 Global Constraints, Review Focus, 끝의 "변경 기록"을 읽는다.

## 빌드와 테스트

아직 실행하지 않은 명령은 unverified다. 해당 Task에서 처음 실행해 exit 0을 보면 `verified (exit 0, <날짜>)`로 바꾼다.

계획 2부터 쓰는 명령(레포 루트에서 실행):

| 명령 | 상태 | 생기는 시점 |
|---|---|---|
| `cargo test --workspace` | verified (exit 0, 2026-12-15) | 계획 2 Task 1 |
| `cargo clippy --workspace --all-targets -- -D warnings` | verified (exit 0, 2026-12-15) | 계획 2 Task 1 |
| `cargo fmt --check` | verified (exit 0, 2026-12-15) | 계획 2 Task 1 |
| `sh scripts/check-core-deps.sh` (`pet-core` 직접 의존성 검사) | verified (exit 0, 2026-12-15) | 계획 2 Task 1 |
| `sh scripts/dev-app.sh --release` (ad-hoc 서명 `target/dev-app/busypets.app`) | verified (exit 0, 2026-12-16) | 계획 4 |
| `BUSYPETS_DATA_DIR=$PWD/target/<폴더> cargo run --release -p busypets --example overlay_demo -- --scene` (메뉴 없이 오버레이만. 옵션 `--pet <id>`, `--pet-size`, `--text-size`, `--no-tags`, `--no-branch`, `--drag <id>`) | verified (2026-12-16, 실행 뒤 `kill -TERM`으로 끝냄) | 계획 4 Task 7 |
| `BUSYPETS_UPDATE_KEY_FILE=~/.config/busypets-release/update.key sh scripts/build-update.sh <ver>` (`build-app.sh` 뒤, 서명된 업데이트 tar.gz·`.sig`·`latest.json`. 키가 없으면 exit 1) | verified (exit 0, 2026-12-17) | 계획 5 Task 4a |
| `cd site && pnpm install --frozen-lockfile && pnpm test && pnpm build` (소개 사이트, Vite, 결과 `site/dist`. `pnpm typecheck`, `pnpm preview`는 http://localhost:1431/busypets/) | verified (exit 0, 2026-12-18) | 계획 밖(사이트) |
| `sh scripts/measure.sh <pid> [초]` (CPU 평균·최대, footprint), `sh scripts/measure.sh --hook <실행 파일> <fixture> [횟수]` (hook 지연) | verified (exit 0, 2026-12-16) | 계획 4 Task 12 |

아래는 모두 **계획 1에서만 사용**한 명령이다. `spikes/`는 계획 1 마지막 Task에서 지웠으므로 지금은 실행할 수 없다. 원본은 `git show eff3f4f:spikes/<경로>`로 본다(`docs/spikes/01-feasibility.md` "실험 환경").

| 명령 | 상태 | 생기는 시점 |
|---|---|---|
| `cargo build --release --manifest-path spikes/probe/Cargo.toml` | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 1 |
| `spikes/probe/target/release/hello` | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 1 |
| `sh spikes/hook-lab.sh` (실험 폴더와 에이전트 4개의 프로젝트 범위 hook 설정 생성) | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 2 |
| `spikes/probe/target/release/hooklog --agent <id>` (hook stdin을 JSONL로 기록) | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 2 |
| `spikes/probe/target/release/latency --runs 50 -- spikes/probe/target/release/hook_client` | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 4 |
| `spikes/probe/target/release/overlay` (옵션 `--pets`, `--sheet`, `--present`, `--frame`, `--screen`) | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 5, 6 |
| `sh spikes/assets.sh` (pixelfx 슬라임 시트 굽기, Node 필요) | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 6 |
| `spikes/probe/target/release/palette` | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 6 |
| `sh spikes/bundle.sh` (ad-hoc 서명 `.app`과 `.dmg`) | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 7 |
| `sh spikes/check-enclosing.sh` (tree-sitter fixture 32개) | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 8 |
| `sh spikes/merge-lab.sh` (미커밋 `merge-tree` 충돌 검출) | verified (exit 0, 2026-12-15), 계획 1에서만 사용 | 계획 1 Task 8 |

## 지켜야 할 경계

- 에이전트의 사용자 전역 설정(`~/.claude/`, `~/.codex/`, `~/.gemini/`, `~/.copilot/`)을 수정하지 않는다. 테스트는 임시 home(`tempfile`)에만 설치한다. hook 실험은 실험 폴더의 프로젝트 범위 설정에만 등록한다(계획 1은 `spikes/out/hook-lab/`, 계획 2는 `target/e2e/hook-lab/`).
- 예외는 계획에 "(사용자)"로 표시하고 이 예외를 적어 둔 단계뿐이다: 계획 2 Task 10·12 Step 0, Task 11 Step 5, Task 14 Step 5의 신뢰 기록 정리, 계획 4에서 `/Applications`의 앱으로 에이전트를 연결하는 확인 단계(Task 10 Step 5, Task 12 Step 2). 이때는 ① 바꿀 파일, 바꿀 내용, 되돌리는 방법을 사용자에게 보여 주고 ② 사용자가 그 단계에 명시적으로 동의한 뒤에만 ③ 원본을 `<파일>.busypets-probe.bak`으로 백업하고(파일이 없었으면 없었다고 적는다) ④ 끝나면 되돌리고 `cmp`로 원본과 같은지 확인하고(원래 없던 파일은 지운다) ⑤ 결과를 그 계획의 "변경 기록"에 적는다. 동의하지 않으면 그 단계를 건너뛰고 계획에 적힌 대안을 쓴다.
- 관리자 권한(`sudo`)을 쓰지 않는다.
- `pet-core`는 `serde`, `serde_json`, `regex` 외의 의존성을 두지 않고, 파일·프로세스·시간 조회를 하지 않는다(현재 시각은 `now_ms: u64` 인자로 받는다). `sh scripts/check-core-deps.sh`가 의존성 규칙을 검사한다.
- 측정 출력(`spikes/out/` 등)은 커밋하지 않는다. 커밋하는 샘플(`docs/spikes/samples/`)은 홈 경로를 `/Users/dev`로 바꾼다.
- `.superpowers/`는 git이 무시하는 작업 폴더다. 커밋하지 않고 지우지 않는다.

## 함정

계획 1에서 겪은 것이다. 근거는 `docs/spikes/01-feasibility.md`의 해당 질문 절에 있다.

- 헤드리스 `claude -p`에는 사용자 전역 hook도 돈다. 실험에서는 `--setting-sources project,local`로 빼야 결과가 섞이지 않는다. 대화형 세션은 전역 hook이 켜진 채이므로 그 영향을 따로 적는다.
- 셸의 에이전트 래퍼 함수나 스크립트를 거치지 말고 설치된 실행 파일을 `env -i`로 비운 환경에서 직접 실행한다. 그래야 hook 환경 변수가 에이전트가 넣은 값인지 알 수 있다.
- Codex 프로젝트 hook은 신뢰가 두 겹이다: 프로젝트 신뢰(`trust_level`)와 hook마다의 신뢰(`/hooks`, `trusted_hash`). 신뢰가 없으면 `codex exec`는 경고 없이 hook을 건너뛴다. `-c 'projects…trust_level=…'`로 한 번만 덮어쓰는 방법은 통하지 않았다.
- `codex exec --trust`와 `/hooks`의 신뢰는 사용자 `~/.codex/config.toml`에 영구로 쓰인다. 실험 한 번만이면 `--dangerously-bypass-hook-trust`를 쓰고, 그래도 생긴 항목은 결과 문서에 적고 사용자에게 알린다.
- Copilot 저장소 hook은 폴더 신뢰(`trustedFolders`)가 있어야 돈다. `-p`에서는 경고 없이 건너뛴다. 실험은 임시 `COPILOT_HOME`(내용은 `trustedFolders`만 넣은 `config.json`)으로 사용자 `~/.copilot`을 건드리지 않는다. 로그인은 키체인을 그대로 쓴다(사용자 계정으로 요청이 나간다). `COPILOT_PROMPT_MODE_REPO_HOOKS`는 1.0.51에서 효과가 없었다.
- Copilot은 문서와 달리 저장소의 `.claude/settings*.json` hook을 읽지 않았다. 또 hook 환경에 `CLAUDE_PROJECT_DIR`을 넣는다. 환경 변수로 에이전트를 추측하지 않는다.
- 화면 기록 권한이 없는 셸의 `screencapture`는 배경화면만 찍는다(오류 없음). 그리기 결과 비교는 프로세스 안 스냅샷(`CALayer renderInContext`)으로 하거나 권한 있는 도구를 쓴다.
- 비대화형 셸의 백그라운드 작업은 SIGINT를 무시한 채 시작한다. `kill -INT`가 안 듣는다고 Ctrl+C가 안 듣는 것은 아니다. `kill -TERM`으로 끝낸다.
- 격리(quarantine)·translocation 시험은 사람이 Finder로 끌어 옮긴 사본으로 해야 한다. `cp`·`ditto`는 격리 표시가 따라오지 않고, Finder AppleScript `duplicate` 사본은 승인 뒤에도 translocation된다. Gatekeeper 승인은 같은 실행 파일에서 다시 재현되지 않으니 창 문구는 처음에 캡처한다.
- 승인 전의 ad-hoc 앱 실행 파일을 터미널이나 hook에서 부르면 Gatekeeper 창에서 멈춘다. 자동화 스크립트에서 부르지 않는다.
- macOS 27 노치 화면에서는 메뉴바 아이콘이 오버플로(`≪`)에 숨는다. 화면 클릭 자동화가 안 되면 접근성 API(AXPress)로 연다.
- 메모리는 `ps` RSS가 아니라 `vmmap --summary`의 physical footprint로 잰다. 큰 버퍼를 해제해도 malloc 캐시가 footprint에 남는다.
- winit 창을 만든 뒤 `object_setClass`로 클래스를 바꾸지 않는다. 종료 때 KVO crash가 난다.
- 앱이 등록하는 hook 명령은 셸(`… || true`)을 거치므로 hook의 부모 프로세스는 에이전트가 아니라 셸이다. 계획 1 샘플의 `ppid`·`parent_cmd`는 셸 없이 잰 값이다(계획 2 Task 13 "에이전트 pid").
- 샘플 fixture는 세션 id가 에이전트마다 하나다. 펫 여러 마리를 띄우려면 `jq`로 `session_id`(Copilot은 `sessionId`)를 바꿔 보낸다. Claude는 hook 환경에 `CLAUDE_CODE_ENTRYPOINT=cli`가 없으면 10초 동안 숨는다.
- AppKit 창을 만드는 테스트는 `harness = false`로 메인 스레드에서 돌린다.

계획 4에서 겪은 것이다. 근거는 계획 4 "확인 기록"과 "변경 기록"에 있다.

- 이 맥의 사용자 전역 설정에는 busypets hook이 연결돼 있다. 실험으로 실제 에이전트(`codex`, `copilot`, `agy`)를 띄우면 그 hook이 사용자가 쓰고 있는 앱에 이벤트를 보낸다. 2026-12-16에 실험 agy 세션 펫 4마리가 사용자 화면에 남았다. 에이전트를 띄울 때는 환경에 `BUSYPETS_DATA_DIR=<임시 폴더>`를 넣는다(hook이 그 폴더의 소켓을 찾는다).
- 앱(`/Applications`의 것 포함)을 실험으로 띄울 때는 임시 `HOME`과 `BUSYPETS_DATA_DIR`을 쓴다. 2026-12-16 측정 중 실제 HOME으로 띄운 앱의 첫 실행 알림에 다른 창의 Return이 들어가 실제 `~/.claude/settings.json`과 `~/.codex/hooks.json`에 hook이 설치됐다(백업으로 되돌림). 지금은 연결 버튼이 Return으로 눌리지 않는다.
- 사용자가 이 맥을 쓰는 동안에는 전역 마우스·키 이벤트를 보내지 않는다. 키는 앱 프로세스에만 보내고, 화면은 창 id로 그 창만 찍는다. 프로세스로 보낸 클릭은 설정 창에 닿지 않았으므로 컨트롤 동작은 모델 테스트로 확인한다.
- `BUSYPETS_DATA_DIR`에 이전 실행의 `pet.sock`이 남아 있으면 hook이 닿지 않아 펫이 빠진다. 실험 전에 지운다.
- Codex 0.178 대화형 세션의 rollout 파일(`~/.codex/sessions/…`)은 세션을 열 때 써지지 않았다(끝낼 때나 데몬이 다시 시작할 때 써짐). 세션 열림 신호는 `~/.codex/tui-thread-reference-capabilities/<세션 id>`다.
- 한글 입력기에서는 ⌘A·⌘W의 문자가 `ㅁ`·`ㅈ`로 온다. 단축키는 문자 대신 물리 키 위치로도 맞춘다.
- winit `ControlFlow::WaitUntil`은 100ns 반복 타이머를 남겨 CPU를 먹었다(펫 7마리 최대 2%대). 이벤트 루프는 `ControlFlow::Wait`와 앱의 CFRunLoopTimer로 깨운다.
- 같은 바이너리도 시스템 부하에 따라 CPU가 두 배까지 달랐다. 비교 측정은 이전 빌드와 같은 시간대에 번갈아 잰다.
- `BUSYPETS_OPEN_SETTINGS=general|agents|advanced`(설정 창을 바로 여는 확인용 변수)는 debug 빌드에서만 듣는다. release 빌드로 확인할 때는 메뉴바에서 연다.
- 사용자가 자리를 비우면 화면이 잠겨 전역 클릭으로 하는 화면 확인이 모두 막힌다(2026-12-17 밤에 드래그·설정 창 클릭 확인을 못 함). 클릭 확인은 사용자가 있을 때 잠금이 풀린 상태에서 한다.
- Orca는 사용자가 맥을 쓰는 동안 약 5–7분마다 `~/Library/Application Support/orca/rate-limit-pty-cwd`에서 agy를 몇 초 띄운다. 자리를 비우면 멈추므로 밤에는 관찰되지 않는다.

## 규칙

- 브랜치는 계획마다 정해져 있다: 1 `spike/feasibility`, 2 `feat/core`, 3 `feat/art`, 4 `feat/app`, 5 `ci/release`. 모두 그때의 `main`에서 만든다.
- 문서는 한국어, 커밋 메시지는 영어 Conventional Commits(`chore(spike): …`, `docs: …`)로 쓴다.
- push, 태그, 릴리스, 원격 저장소 생성은 실행 전에 사용자에게 확인을 받는다.
- 버전(2026-12-22 사용자 결정): 새 기능이나 새 펫처럼 새로 할 수 있는 일이 생기면 마이너를, 버그 수정이나 있던 것을 다듬는 변경만 있으면 패치를 올린다.
<!-- omh:agent-instructions:end -->
