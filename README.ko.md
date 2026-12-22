<div align="center">

<img src="assets/icons/app-icon-1024.png" width="128" height="128" alt="">

# busypets

**AI 코딩 에이전트 세션마다 픽셀 펫 한 마리. 두 에이전트가 같은 코드를 건드리면 펫끼리 싸운다.**

[소개 사이트](https://junjuny0227.github.io/busypets/ko/) · [다운로드](https://github.com/junjuny0227/busypets/releases/latest)

[English](README.md) · 한국어 · [日本語](README.ja.md) · [简体中文](README.zh-Hans.md)

</div>

busypets는 작은 macOS 메뉴바 앱입니다. Claude Code, Codex CLI, Copilot CLI, Antigravity CLI 세션마다 슬라임 한 마리가 화면 아래에 나타나 에이전트가 무엇을 하는지 보여 줍니다. 같은 저장소의 두 에이전트가 같은 파일이나 같은 함수를 고치면 펫끼리 째려보고, 싸우고, 번개를 맞으며, 에이전트에게는 경고가 들어가 스스로 피해 갈 수 있습니다. 모든 처리는 기기 안에서 합니다.

<!-- 대표 GIF(두 에이전트의 펫이 같은 함수를 두고 싸우는 장면)는 실제 앱에서 캡처한 뒤 여기에 넣는다. -->

## 무엇을 하나

- **에이전트 세션 하나에 펫 한 마리.** 펫은 주 화면 아래쪽에서 지내며 전체화면 앱을 포함한 모든 창 위에 보입니다. 펫 몸이 아닌 곳의 클릭은 아래 창으로 그대로 지나갑니다.
- **펫이 에이전트 상태를 보여 줍니다:**

  | 상태 | 언제 | 슬라임 동작 |
  |---|---|---|
  | Idle | 활동 없음 | 말랑하게 숨 쉬다 가끔 깡충 |
  | Thinking | 프롬프트 직후, 도구 사이, 파일을 읽을 때 | 머리 위 생각 풍선 |
  | Typing | 에이전트가 파일을 고칠 때 | 작은 노트북 앞에서 타닥타닥 |
  | Building | 에이전트가 빌드나 테스트 명령을 돌릴 때 | 망치질 |
  | Juggling | 서브에이전트 1개가 돌 때 | 작은 슬라임 튕기기 |
  | Conducting | 서브에이전트 2개 이상이 돌 때 | 서브에이전트 수만큼의 작은 슬라임을 지휘 |
  | 승인 대기 | 에이전트가 허락을 구할 때 | `!`를 띄우고 커서 쪽으로 다가감 |
  | 완료 | 에이전트가 턴을 마쳤을 때 | 반짝이며 점프하고, 확인할 때까지 반짝임을 남김 |
  | 에러 | 도구 호출이 실패했을 때 | 찌그러지고 머리 위에 별(약 3초) |
  | 충돌 | 다른 에이전트가 같은 코드를 고칠 때 | 아래 참고 |

- **충돌은 3단계**이고, 같은 저장소(같은 폴더든 다른 worktree든)에서 일하는 에이전트끼리만 봅니다.
  1. 같은 파일: 펫끼리 째려봅니다.
  2. 같은 함수: 싸웁니다.
  3. 머지 충돌이 확실함: 번개를 맞습니다.

  수정하려는 에이전트에게는 컨텍스트로 경고가 들어갑니다. busypets는 수정을 막지 않습니다.
- **펫을 누르면** 그 에이전트의 터미널 탭이나 편집기 창이 앞으로 옵니다. 이름표에는 폴더와 git 브랜치가 나오고, 메뉴바의 세션 목록에서 상태와 마지막 도구를 볼 수 있습니다.
- **메뉴바 아이콘**에는 세션 목록, 충돌, 기다리는 에이전트로 가기(⇧⌥⌘P), 펫 숨기기(⌥⌘P), 방해 금지, 설정…이 있습니다. 펫 종류(슬라임, 우파루파, 레서판다, 목도리 펭귄, 꼬마 용), 펫 크기, 글자 크기, 이름표, 소리 알림(기본 꺼짐), 에이전트 연결은 설정 창에 있습니다.

## 지원 에이전트

| 에이전트 | 수준 | busypets가 바꾸는 설정 파일 | 연결 뒤 할 일 |
|---|---|---|---|
| Claude Code | 전체 | `~/.claude/settings.json` | 없음 |
| Codex CLI | 전체(에러 상태 없음: Codex는 도구 실패를 알려 주지 않음) | `~/.codex/hooks.json` | Codex가 hook마다 신뢰를 묻습니다. "Hooks need review" 창(또는 `/hooks`)에서 Source가 `~/.codex/hooks.json`이고 명령에 busypets가 있는 hook만 신뢰하세요. "Trust all"은 피하세요. |
| Copilot CLI | 전체 | `~/.copilot/hooks/busypets.json` | 없음 |
| Antigravity CLI | 전체(경고는 수정 직후) | `~/.gemini/config/hooks.json`의 `busypets` 항목 | 실행 중인 `agy` 세션을 다시 시작하세요. Antigravity IDE와 앱도 같은 파일을 읽으므로 그 에이전트 세션도 펫으로 나타납니다(IDE·앱의 payload는 재지 않았습니다). |

수준: **전체**는 펫 상태, 충돌 감지, 에이전트 경고가 모두 된다는 뜻입니다. 에이전트가 이벤트를 주지 않는 상태는 나타나지 않습니다. busypets는 항목을 병합하기 전에 각 설정 파일을 같은 폴더에 백업합니다(`.busypets.bak`). 지원 에이전트는 앞으로 늘려 갑니다.

## 설치

1. [최신 릴리스](https://github.com/junjuny0227/busypets/releases/latest)에서 `busypets-<버전>.dmg`를 내려받습니다.
2. `.dmg`를 열고 **`busypets.app`을 Finder로 `응용 프로그램`(Applications) 폴더에 끌어 옮깁니다.** 디스크 이미지 안에서 바로 열거나 터미널·스크립트로 복사하지 마세요. 그러면 macOS가 임시 위치에서 실행하고(App Translocation) busypets가 에이전트 연결을 거절합니다.
3. `응용 프로그램` 폴더에서 busypets를 엽니다. 열 수 없다는 창이 뜨면 닫고, **시스템 설정 › 개인정보 보호 및 보안**의 보안 항목에서 "Mac을 보호하기 위해 ‘busypets.app’을(를) 차단했습니다." 옆의 **그래도 열기**를 누른 뒤 암호나 Touch ID로 승인합니다. macOS 15 이상에서는 우클릭 › 열기로 넘어갈 수 없습니다. 대안으로 `xattr -dr com.apple.quarantine "/Applications/busypets.app"`를 실행할 수 있습니다(프로젝트에서 시험하지 않은 방법).
4. busypets가 뜨면 첫 실행 알림에 이 맥에서 찾은 에이전트가 나옵니다. 연결할 에이전트를 체크하고 **연결**을 누릅니다. **앱을 열어 승인하기 전에는 에이전트 연결(hook)이 생기지 않습니다.** 승인 전에는 터미널에서 앱 안의 실행 파일을 부르지 마세요. macOS 승인 창에서 멈춥니다.
5. 메뉴바 아이콘이 보이지 않으면 메뉴바 오른쪽의 `≪`를 눌러 숨겨진 항목을 펼칩니다(노치가 있는 맥).
6. **업데이트:** busypets는 새 버전을 뒤에서 내려받고, 풀기 전에 서명을 확인합니다. 준비되면 메뉴에 **새 버전 x.y.z 설치 후 다시 시작**이 보이고, 누르기 전에는 아무것도 바뀌지 않습니다. 메뉴에 **새 버전 x.y.z 있음**이 보이면(쓸 수 없는 폴더에서 실행하는 등 앱이 스스로 바꿀 수 없을 때) busypets를 종료하고, 새 버전을 같은 방법으로 `응용 프로그램` 폴더에 끌어 옮긴 뒤, 에이전트를 다시 쓰기 전에 앱을 한 번 엽니다(막히면 3번처럼 승인합니다).

busypets는 코드 서명과 공증을 하지 않습니다. 만든 사람에게 Apple Developer 계정이 없습니다. 릴리스마다 `.dmg`의 SHA-256을 적어 두니 `shasum -a 256 -c busypets-<버전>.dmg.sha256`으로 확인하세요.

## 개인정보

- 네트워크 요청은 1시간마다(또는 메뉴의 업데이트 확인을 누를 때) GitHub Releases에서 새 버전을 확인하는 것과, 새 버전이 있을 때 그것을 내려받는 것뿐입니다. 자동 확인은 설정… › 일반 › 업데이트 자동 확인에서 끌 수 있습니다.
- 코드와 대화는 맥 밖으로 나가지 않습니다. hook 이벤트는 로컬 소켓으로 에이전트에서 앱으로만 갑니다.

## 제거

1. 설정… › 에이전트에서 **모든 연결 해제**를 누릅니다. 모든 에이전트 설정에서 busypets hook을 지우고 로그인 시 실행을 끕니다.
2. busypets를 종료하고 `응용 프로그램` 폴더에서 휴지통으로 옮깁니다.

연결을 해제하지 않고 앱을 지워도 에이전트는 오류 없이 동작합니다. busypets가 없으면 hook이 조용히 끝나기 때문입니다. 다만 위 표의 설정 파일에 항목이 남습니다. 지우려면 busypets를 다시 설치해 모든 연결 해제를 쓰거나, 손으로 지웁니다: `~/.claude/settings.json`과 `~/.codex/hooks.json`에서 명령에 `busypets`가 있는 hook, `~/.copilot/hooks/busypets.json` 파일, `~/.gemini/config/hooks.json`의 `busypets` 키. 설정은 `~/Library/Application Support/busypets/`에 있습니다.

## 알려진 한계

- 셸 명령으로 한 수정(예: Bash의 `sed`)은 감지하지 못합니다. 에이전트의 수정 도구로 한 것만 봅니다.
- 같은 저장소의 별도 클론끼리는 비교하지 않습니다. 한 클론의 폴더와 worktree만 봅니다.
- 펫은 주 모니터에만 나타납니다.
- macOS만 지원합니다. Windows와 Linux는 계획 중입니다. macOS 14 이상이 필요하고 macOS 27(Apple silicon)에서 확인했습니다. Intel 빌드는 아직 실행해 보지 않았습니다.
- Antigravity CLI는 승인 대기와 세션 끝 이벤트가 없고, 충돌 경고가 수정 전이 아니라 수정 직후에 에이전트에 닿습니다.
- 어떤 터미널 앱의 펫을 처음 누르면 macOS가 busypets가 그 앱을 제어해도 되는지 묻습니다. 거부하면 클릭은 그 앱을 앞으로 가져오기만 합니다.
- VS Code와 Cursor는 창까지만 가져오고 터미널 패널은 고르지 못합니다.

## 만들기, 기여, 라이선스

소스에서 만들려면 Rust stable(`rust-toolchain.toml` 참고)과 Xcode 명령행 도구가 필요합니다.

```sh
cargo test --workspace                       # 테스트
sh scripts/build-app.sh 0.1.0                # 유니버설 dist/busypets.app (Rust macOS 타깃 둘과 Node 필요)
sh scripts/build-dmg.sh 0.1.0                # dist/busypets-0.1.0.dmg와 .sha256
```

만든 앱도 내려받은 것과 같은 방법으로 설치합니다: `dist/busypets.app`을 Finder로 `응용 프로그램` 폴더에 끌어 옮깁니다.

이슈와 풀 리퀘스트를 환영합니다. 풀 리퀘스트 전에 `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `sh scripts/check-core-deps.sh`를 돌려 주세요. 설계 문서와 계획은 `docs/`에 있습니다(한국어).

busypets는 [MIT 라이선스](LICENSE)로 배포합니다. 픽셀아트는 [pixelfx](https://github.com/patch-gg/pixelfx)(MIT)로 만들었고 Sprite Fusion 이펙트(MIT)를 각색했으며, 글자는 [Galmuri](https://github.com/quiple/galmuri) 글꼴(SIL Open Font License 1.1)을 씁니다. 전체 고지는 [NOTICE](NOTICE)에 있습니다.
