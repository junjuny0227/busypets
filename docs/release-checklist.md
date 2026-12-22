# 릴리스 체크리스트

계획 5 Task 6에서 만들었다. 릴리스마다 위에서부터 차례로 한다.

1. `gh secret list --repo junjuny0227/busypets`에 `BUSYPETS_UPDATE_KEY`가 있다. 없으면 릴리스 작업이 업데이트 서명 단계에서 실패한다.
2. 루트 `Cargo.toml`의 `version`을 올리고 `cargo build`로 `Cargo.lock`을 맞춘다.
3. `node scripts/check-version.mjs v<버전>`이 통과한다.
4. 게이트(`cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && sh scripts/check-core-deps.sh`)가 통과한다.
5. `feat/app`을 `main`에 합쳐 push하고 CI가 통과한다.
6. (사용자 확인 후) `git tag -a v<버전> -m "busypets <버전>"`을 push한다.
7. 릴리스 작업(`check`, `build`)이 통과하고 draft에 `.dmg`, `.dmg.sha256`, `….app.tar.gz`, `.sig`, `latest.json`이 있다.
8. draft 본문을 다듬는다.
9. 큰 변경이면 아래 "사용자 경로 확인"을 다시 한다.
10. (사용자 확인 후) draft를 공개하고 Latest로 둔다. 공개 뒤 `https://github.com/junjuny0227/busypets/releases/latest/download/latest.json`의 `version`이 새 버전이다.

## 사용자 경로 확인

계획 5 Task 6 Step 3의 1–7번이다. 브라우저로 받은 dmg를 Finder로 옮겨 설치하고 Gatekeeper 승인, translocation, 첫 실행, 로그인 항목, 체크섬, 자동 업데이트, 연결 해제와 삭제를 본다.

## 리허설 기록

### 2026-12-17: v0.1.0 → v0.1.1

- 릴리스: `v0.1.0`(`44b3729`, run 50013679864)과 `v0.1.1`(`9188e86`, 버전만 올림, run 50072712662). 두 릴리스 모두 `check`, `build`가 통과했고, 확인한 뒤 공개했다.
- 1. 설치와 Gatekeeper: 사용자가 브라우저(Aside)로 dmg를 받았다. dmg와 설치한 앱에 `com.apple.quarantine`이 있었다. 앱이 막혔고 "그래도 열기" 뒤 실행됐다. 창 캡처는 남기지 않았다. 그래서 README 문구와 비교하지 않았다.
- 2. translocation: 실행 경로는 `/Applications/busypets.app/Contents/MacOS/busypets`였고 `/AppTranslocation/`가 아니었다.
- 3. 첫 실행: 연결 알림창이 뜨지 않았다. 앱만 지웠고 데이터 폴더(`config.toml`의 `onboarded = true`)와 에이전트 hook이 남아 있었기 때문이다(정상). 새 사용자 첫 실행 알림창은 이 리허설에서 보지 않았다(계획 4에서 임시 HOME으로 확인). 펫은 정상으로 떴다.
- 4. 로그인 항목(로그아웃 후 다시 로그인): 하지 않았다.
- 5. 체크섬: `shasum -a 256 -c busypets-0.1.0.dmg.sha256`이 OK였다. `latest.json`의 `signature`는 `.sig`와 같았다. CI는 서명한 뒤 앱 공개 키(`6C7094A5AFB7C7C1`)로 다시 확인했다.
- 6. 연결 해제와 삭제: 하지 않았다.
- 7. 자동 업데이트: `v0.1.1`을 공개한 뒤 사용자가 앱을 다시 열었다. 메뉴의 "새 버전 0.1.1 설치 후 다시 시작"을 누르자 앱이 다시 떴다. 확인한 결과는 다음과 같다.
  - `CFBundleShortVersionString`이 0.1.1이었다.
  - `com.apple.quarantine`이 없었다(`com.apple.provenance`만 있었다).
  - `/Applications`에 백업이 남지 않았다.
  - `install.log`에 `busypets: updated to 0.1.1`이 있었다.
  - `codesign --verify --deep --strict`가 통과했다.
  - 새 프로세스가 `/Applications`의 경로에서 돌았다.
  - 사용자가 Gatekeeper 창이나 권한 요청을 보고하지 않았다.
  - 펫 클릭 자동화 허용을 다시 묻는지는 펫을 클릭해 봐야 알 수 있다. 확인하지 않았다.

### 2026-12-22: v0.1.3

- 릴리스: `v0.1.3`(`f23f035`, Draft release run 50942469893). 내려받은 dmg의 체크섬이 맞았고, dmg와 업데이트 tar.gz의 앱이 같았으며, `codesign --verify --deep --strict`가 통과했다(유니버설, 버전 0.1.3).
- 그 앱의 `serve`를 임시 HOME에서 돌려 두 브랜치를 머지한 뒤 2단계 충돌이 풀리는 것을 확인했다.
- 공개 뒤 `latest.json`의 `version`이 0.1.3이고 업데이트 파일이 검증한 것과 같았다. 사이트(Pages run 50943671076)가 태그 `v0.1.3`에서 배포됐다.
- "사용자 경로 확인"(Finder 설치, Gatekeeper, 앱 안에서 0.1.2 → 0.1.3 업데이트)은 하지 않았다.

### 2026-12-22: v0.1.4

- 릴리스: `v0.1.4`(`6bcc673`, Draft release run 50945212633). dmg 체크섬, dmg와 업데이트 tar.gz의 앱이 같음, `codesign --verify --deep --strict`, 버전 0.1.4를 확인했다.
- 공개 뒤 `latest.json`이 0.1.4이고 업데이트 파일이 검증한 것과 같았다. 사이트(Pages run 50946054296)가 배포됐다.
- 다시 켤 때 펫이 남는 것은 엔진 테스트로만 확인했다. 실제 앱에서는 0.1.4를 설치한 뒤 종료하고 다시 열어 확인한다(0.1.4로 올리는 업데이트에서는 옛 앱이 세션을 저장하지 않는다). 아직 하지 않았다.

### 2026-12-22: v0.1.5

- 릴리스: `v0.1.5`(`e11c611`, Draft release run 50953287631). dmg 체크섬, dmg와 업데이트 tar.gz의 앱이 같음, `codesign --verify --deep --strict`, 버전 0.1.5, 앱 안의 `axolotl` 팩이 저장소와 같음을 확인했다.
- 공개 뒤 `latest.json`이 0.1.5이고 업데이트 파일이 검증한 것과 같았다. 사이트(Pages run 50954493304)가 배포됐다.
- 우파루파와 이름표 높이는 `overlay_demo`로 화면에서 봤다. 배포된 앱에서 설정 창으로 고르는 것은 확인하지 않았다.

### 2026-12-22: v0.1.6

- 릴리스: `v0.1.6`(`a71d1b6`, Draft release run 50969479031). dmg 체크섬, dmg와 업데이트 tar.gz의 앱이 같음, `codesign --verify --deep --strict`, 버전 0.1.6, 앱 안의 펫 팩 다섯이 저장소와 같음을 확인했다.
- 공개 뒤 `latest.json`이 0.1.6이고 업데이트 파일이 검증한 것과 같았다. 사이트(Pages run 50970482285)가 배포됐다.
- 릴리스 설명의 "What's changed"는 공개 직후에 넣었다(초안에 그 절이 없었다).
- 레서판다·목도리 펭귄·꼬마 용은 `overlay_demo`로 화면에서 봤다(배율 1). 배포된 앱에서 설정 창으로 고르는 것과 앱 안의 0.1.5 → 0.1.6 업데이트는 확인하지 않았다.

### 2026-12-22: v0.1.7

- 릴리스: `v0.1.7`(`0ddc3a5`, Draft release run 50973876911). dmg 체크섬, dmg와 업데이트 tar.gz의 앱이 같음, `codesign --verify --deep --strict`, 버전 0.1.7, 앱 안의 펫 팩이 저장소와 같음을 확인했다.
- 공개 뒤 `latest.json`이 0.1.7이고 업데이트 파일이 검증한 것과 같았다. 사이트(Pages run 50974817132)가 배포됐다.
- 앱 안의 0.1.6 → 0.1.7 업데이트는 확인하지 않았다.

### 2026-12-22: v0.2.0

- 릴리스: `v0.2.0`(`74409c0`, Draft release run 50999984819). dmg 체크섬, dmg와 업데이트 tar.gz의 앱이 같음, `codesign --verify --deep --strict`, 버전 0.2.0, 앱 안의 펫 팩이 저장소와 같음을 확인했다.
- 공개 뒤 `latest.json`이 0.2.0이고 업데이트 파일이 검증한 것과 같았다. 사이트(Pages run 51000852440)가 배포됐다.
- 새 기능이라 마이너를 올렸다(`AGENTS.md` 버전 규칙). 마이너를 처음 올리며 `crates/app`의 `pet-render` 버전 요구(`0.1.0`)가 빌드를 막아 경로만 남겼다.
- 앱 안의 0.1.7 → 0.2.0 업데이트와 ⇧⌥⌘P를 눌러 창을 가져오는 것은 확인하지 않았다.

### 2026-12-22: v0.3.0

- 릴리스: `v0.3.0`(`7ca5b6e`, Draft release run 51002713479). dmg 체크섬, dmg와 업데이트 tar.gz의 앱이 같음, `codesign --verify --deep --strict`, 버전 0.3.0, 앱 안의 펫 팩이 저장소와 같음을 확인했다. 공개 뒤 `latest.json`과 업데이트 파일이 검증한 것과 같았고 사이트(Pages run 51003830644)가 배포됐다.
- **CI(run 51002241983)의 `linux` 작업이 실패했는데 모르고 태그를 올리고 공개했다.** 확인 스크립트의 `set -e`가 듣지 않아 실패한 CI 확인을 지나쳤다. 다음부터 단계마다 `|| exit 1`을 쓰고, 공개하기 전에 CI 작업이 모두 success인지 따로 본다.
- 실패한 테스트는 `pet-git`의 `merge_temp_objects_removed`다. 임시 index 복사본의 수정 시각이 새로 찍히면 git이 같은 초에 같은 크기로 고친 파일을 안 바뀐 것으로 본다. macOS의 `std::fs::copy`는 시각을 유지해 앱에는 영향이 없다(같은 조건 8번: 새 시각이면 8번 놓침, macOS 복사는 0번).
- 앱 안의 0.2.0 → 0.3.0 업데이트는 확인하지 않았다.
