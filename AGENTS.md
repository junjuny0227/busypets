# AGENTS.md

<!-- omh:agent-instructions:begin -->
## 기준 문서

- 제품 결정의 기준은 `docs/superpowers/specs/2026-12-15-agent-pet-design.md`이다. 구현 순서와 인터페이스는 `docs/superpowers/plans/2026-12-15-0[1-5]-*.md`를 따른다. 각 계획 첫머리의 Global Constraints와 Review Focus를 먼저 읽는다.
- 계획은 1(실현 가능성 실험) → 2(Core) → (3 아트, 2와 병행 가능) → 4(App, macOS) → 5(배포) 순서다.
- 계획 1의 결과 문서 `docs/spikes/01-feasibility.md`가 계획 2–5의 입력이다. 계획 2–5의 `[실험 N]` 표시는 실행 전에 결과 문서대로 고치고, 그 계획 끝 "변경 기록"에 적는다.
- 계획 실행 규칙: 계획 안의 Task와 Step을 순서대로 하고 체크박스를 채운다. "(사용자)"로 표시된 단계에서는 멈추고 사용자에게 할 일을 한 번에 정리해 전달한 뒤 결과를 받는다. 계획과 다르게 정한 것은 그 계획의 "변경 기록"과 스펙에 함께 적는다.

## 빌드와 테스트

아직 실행하지 않은 명령은 unverified다. 해당 Task에서 처음 실행해 exit 0을 보면 `verified (exit 0, <날짜>)`로 바꾼다.

| 명령 | 상태 | 생기는 시점 |
|---|---|---|
| `cargo build --release --manifest-path spikes/probe/Cargo.toml` | verified (exit 0, 2026-12-15) | 계획 1 Task 1 |
| `spikes/probe/target/release/hello` | verified (exit 0, 2026-12-15) | 계획 1 Task 1 |

- 실험 crate(`spikes/probe`)의 실행 파일은 `src/bin/<이름>.rs`마다 하나이고, `spikes/probe/target/release/<이름>`에 생긴다. `spikes/`는 계획 1 마지막 Task에서 지운다.

## 지켜야 할 경계

- 실험 중에는 에이전트의 사용자 전역 설정(`~/.claude/`, `~/.codex/`, `~/.gemini/`, `~/.copilot/`)을 수정하지 않는다. hook 실험은 `spikes/out/hook-lab/`의 프로젝트 범위 설정에만 등록한다.
- 관리자 권한(`sudo`)을 쓰지 않는다.
- 측정 출력(`spikes/out/`)은 커밋하지 않는다. 커밋하는 샘플(`docs/spikes/samples/`)은 홈 경로를 `/Users/dev`로 바꾼다.
- `.superpowers/`는 git이 무시하는 작업 폴더다. 커밋하지 않고 지우지 않는다.

## 규칙

- 브랜치는 계획마다 정해져 있다. 계획 1은 `spike/feasibility`이다.
- 문서는 한국어, 커밋 메시지는 영어 Conventional Commits(`chore(spike): …`, `docs: …`)로 쓴다.
- push, 태그, 릴리스, 원격 저장소 생성은 실행 전에 사용자에게 확인을 받는다.
<!-- omh:agent-instructions:end -->
