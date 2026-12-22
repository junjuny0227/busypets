# art — 펫과 공용 이펙트 굽기

계획: `docs/superpowers/plans/2026-12-15-03-art.md`. 스펙: `docs/superpowers/specs/2026-12-15-agent-pet-design.md` 6.5절.

이펙트 소스(JS)는 `art/fx/`에 두고, 고정한 커밋의 [pixelfx](https://github.com/patch-gg/pixelfx)(MIT)로 구워 `assets/`에 쓴다. 앱은 `assets/`만 읽고 Node가 필요 없다. 개발에는 Node 22 이상과 GIF용 `ffmpeg`가 필요하다(npm install 없음).

## pixelfx

- 커밋: `5294518ce7c72e48b6100a744596e0acf57f2826` (`art/fetch-pixelfx.sh`의 `PIXELFX_COMMIT=5294518`). 계획 1(`eff3f4f:spikes/assets.sh`)이 층 굽기를 확인한 커밋이다.
- `sh art/fetch-pixelfx.sh`가 `art/.pixelfx/`에 clone하고 그 커밋으로 맞춘다. `art/.pixelfx/`와 `art/review/`는 커밋하지 않는다(`.gitignore`).
- 커밋을 바꾸면 먼저 `tools/lib/fxlib.mjs`의 `renderFrames`가 프레임마다 `raw`(color)와 `light` 버퍼를 따로 돌려주는지, `spriteSheet`가 `rgb*a`로 얹는지 확인하고, `node art/fixtures/composite/make.mjs`가 0 차이로 통과하는지 본다.

## 파일

| 경로 | 내용 |
|---|---|
| `art/fx/pets/<pet>/<state>.js` | 펫 상태 소스. `bake.mjs`가 `art/.pixelfx/src/fx/busypets-<pet>/<state>.js`에 복사한다(pixelfx id `busypets-<pet>/<state>`) |
| `art/fx/effects/<name>.js` | 공용 이펙트 소스. `art/.pixelfx/src/fx/busypets/<name>.js`에 복사한다(pixelfx id `busypets/<name>`) |
| `art/fx/…/_*.js` | 같은 폴더의 도우미. 소스와 함께 복사된다 |
| `art/fx/pets/_*.js` | 펫끼리 같이 쓰는 도우미. `bake.mjs`가 모든 펫 폴더에 함께 복사한다(펫 폴더의 같은 이름 파일이 이긴다). 지금은 두 발 펫용 `_rig.js`·`_states.js`가 있다. 고양이·강아지용이던 `_animal.js`(네 발 몸)·`_states.js`(상태 연출)는 두 펫과 함께 뺐다(커밋 `5b70010`에 있다) |
| `art/lib/common.mjs` | 세 스크립트가 같이 쓰는 것(toml·PNG 읽기, 앱과 같은 층 합성 `compositeLayers`, premultiplied 얹기) |
| `art/fixtures/composite/` | 층 합성 fixture(계획 4 Task 2). `make.mjs`가 만들고 비교한다 |
| `assets/pets/<pet>/pet.toml` | 펫 목록: 팔레트, 소품 색, `[states]`, `[fallback]` |
| `assets/effects/effects.toml` | 공용 이펙트 목록: 시트 이름과 붙는 자리(`head`, `feet`, `between`) |
| `art/APPROVALS.md` | 사용자가 승인한 애니메이션 |
| `art/icons.mjs` | 앱 아이콘과 메뉴바 템플릿 아이콘(`assets/icons/`)을 만든다(Task 8) |
| `assets/icons/` | `app-icon-1024.png`(계획 5가 `.icns`로 바꾼다), `menubar-template.png`(18px), `menubar-template@2x.png`(36px) |
| `assets/NOTICE.md` | pixelfx·Sprite Fusion(MIT) 고지와 그림의 라이선스(Task 8) |

`pet.toml`과 `effects.toml`에는 계획 3의 상태와 이펙트가 모두 들어 있다. 애니메이션 Task(3–7)는 이 두 파일을 고치지 않는다. 바꿔야 하면 계획의 "변경 기록"에 적고 한 번에 고친다.

## 명령

모두 레포 루트에서 실행한다.

```sh
sh art/fetch-pixelfx.sh                 # 처음 한 번
node art/bake.mjs <id>                  # 굽기. 인자가 없으면 목록 전부
node art/review.mjs <id>                # 확인 이미지(art/review/<id>/)
node art/validate.mjs --only <id>       # 검사. 인자가 없으면 목록 전부(Task 8)
node art/icons.mjs [--review]           # 아이콘(idle을 다시 구운 뒤). --review면 art/review/icons/
(cd art/.pixelfx && node tools/check.mjs busypets-<pet>/<state>)   # pixelfx 검사(펫)
(cd art/.pixelfx && node tools/check.mjs busypets/<name>)          # pixelfx 검사(이펙트)
```

`<id>`는 펫 상태면 `<pet>/<state>`(예: `slime/idle`), 공용 이펙트면 이름(예: `poof`)이다. 목록(`pet.toml` `[states]`의 값, `effects.toml`의 `sheet`)에 없는 id는 굽지도 검사하지도 않는다.

### bake.mjs

- 펫 상태 `slime/typing` → `assets/pets/slime/typing.png`(color 층), `typing.glow.p0.png`–`typing.glow.p7.png`(에이전트 색 n의 glow 층), `typing.json`.
  - color 층: `renderFrames`의 `raw` 버퍼 그대로(straight RGBA). RGB는 기준 팔레트 색이나 `prop_colors`.
  - glow 층: `renderFrames(fx, { options: { palette: agent_palettes[n] } })`의 `light` 버퍼. 빛이 있으면 RGB = 빛, A = 255, 없으면 0.
  - JSON: `spriteSheet`의 Aseprite JSON. `meta.pixelfx`에 fps, loop, frames, frameSize, pivot, columns, 그리고 소스 `meta.anchors`(→ `anchors`, `head` 필수)와 소스 `meta.sheet`의 값(예: `stride_px`, `beat_frames`, `feet_frame`)을 더한다.
- 공용 이펙트 `poof` → `assets/effects/poof.png|json`. `node tools/render.mjs busypets/poof --sheet`와 같은 합성 시트다(RGB는 premultiplied).

### 펫 상태 소스 규칙

- `critters/slime`처럼 `meta.options.palette`(7색)를 받고 몸 색은 모두 `fit(o.palette, 7)`에서 가져온다. 기준은 `art/fx/pets/slime/idle.js`다.
- 빛은 `p.glow()`로 light 버퍼에만 넣는다. color 버퍼에 디더로 빛을 그리지 않는다(클릭을 가로채고 색이 치환된다).
- 소품(노트북, 망치, 지휘봉, 몸 밖 표시)은 `pet.toml`의 `prop_colors` 색만 쓴다. `p.blend`나 반투명 `p.disc`처럼 색을 섞는 그리기는 팔레트 밖 색을 만들므로 쓰지 않는다(`palette_purity`). pixelfx `sparkle()`의 가운데 점은 `#ffffff`라 `prop_colors`에 있다.
- 캔버스는 `size: [96, 80]`, `origin: [48, 72]`(pivot = 발바닥 중앙)을 기준으로 한다. 프레임 높이는 80px 이하, 시트 픽셀 수는 552,000 이하.
- `meta.anchors.head`(pivot 기준 [x, y])는 머리 위 이펙트가 붙는 자리다. 모든 펫 상태에 넣는다(Idle은 `[0, -31]`).
- `held`(마우스로 집어 든 동안, 2026-12-17 사용자 결정)는 `meta.anchors.grab`(pivot 기준 [x, y])에 마우스가 집은 점(정수리)을 더 적는다. 이 점은 모든 프레임에서 같은 자리이고, 몸은 그 아래에 매달려 흔들린다. 첫 프레임의 몸 가장 아래 줄(슬라임은 몸 끝)이 다른 상태처럼 pivot에 있다. `slime/held`는 승인 전 초안이다.
- 첫 프레임의 발이 바닥에 없는 상태(예: 위에서 떨어지는 `enter`)는 `meta.sheet.feet_frame`에 발이 바닥에 닿은 프레임 번호를 적는다. `validate.mjs`가 그 프레임으로 발 위치를 본다.
- 머리 주석에 연출 한 줄(Task 3–7 표)과, pixelfx 코드를 가져왔으면 출처(`pixelfx src/fx/…`, MIT)를 적는다. 슬라임 웅덩이는 Sprite Fusion(Hugo Duprez, MIT) 각색이다.
- 내장 펫은 슬라임, 우파루파(`axolotl`), 레서판다(`redpanda`), 목도리 펭귄(`penguin`), 꼬마 용(`dragon`)이다(2026-12-22 사용자 결정). 슬라임 밖의 넷은 두 발 펫 공용 도우미를 쓴다: 상태 파일은 `art/fx/pets/_states.js`의 `makeState`를 부르기만 하고, 자세의 자리·얼굴은 `_rig.js`, 몸과 그 펫만의 연출(`TWEAK`)은 `<pet>/_body.js`가 맡는다. Idle의 head는 `[0, -45]`다. 레서판다와 펭귄은 털색이 고정(`prop_colors`)이고 에이전트 색은 스카프·목도리와 외곽선에만 쓴다. 2026-12-17에 만든 고양이·강아지 초안(`assets/pets/{cat,dog}`, `art/fx/pets/{cat,dog}`, `art/fx/pets/_animal.js`·`_states.js`)은 승인 전에 뺐다. 되살릴 때는 `git checkout 5b70010 -- <그 경로들>`로 가져오고 `settings_model::PETS`·`l10n`의 이름 문구를 다시 더한다.
- 이 폴더와 `assets/`에는 MIT로 낼 수 있는 그림만 둔다. © 캐릭터 팬 그림(헬로키티·쿠로미)은 2026-12-17 사용자 결정으로 저장소 밖에 두고, 구운 팩은 사용자 펫 폴더(`<데이터 폴더>/pets/<id>/`)로만 쓴다(스펙 5.1, 6.5). 그런 팩을 저장소 안에서 굽지 않는다.

### review.mjs

앱과 같은 순서로 그린다: color 층의 기준 팔레트 색을 에이전트 팔레트 n으로 정확 일치 치환 → `glow.p<n>` 층과 pixelfx `composite` 식으로 합성 → premultiplied로 배경 위에 얹기. 이펙트 시트도 premultiplied로 얹는다. 배경은 어두운 `#1e1e1e`, 밝은 `#f5f5f5` 두 벌이다.

| 명령 | 결과(`art/review/…`) |
|---|---|
| `node art/review.mjs <id> [--palette n] [--all]` | `<id>/contact-dark.png`, `contact-light.png`, `anim-dark.gif`, `anim-light.gif`(2배율), `anim-flip-dark.gif`(좌우 뒤집음). `--palette n`(펫, 기본 0)이면 이름 끝에 `.p<n>`. `--all`이면 contact sheet에 모든 프레임 |
| `node art/review.mjs <pet>/<state> --palettes` | `<id>/palettes-dark.png`, `palettes-light.png`(색 0–7을 한 줄씩), `palettes-dark.gif`, `palettes-light.gif`(8마리 나란히). Task 8 |
| `node art/review.mjs <pet>/conducting --with-minis <n>` | `<id>/minis<n>-dark|light.png|gif`: 지휘하는 펫 오른쪽에 `<pet>/mini` n마리(첫 마리 pivot +30px, 간격 20px). Task 5 |
| `node art/review.mjs --scene <glare\|fight\|lightning> [--pet slime] [--gap px]` | `scene-<name>/scene-dark|light.png|gif`: 왼쪽 펫(색 0)과 뒤집은 오른쪽 펫(색 1). glare는 `glare` 두 마리(간격 64), fight는 `fight` 두 마리(44) 위에 `fight-cloud`, lightning은 `shocked` 두 마리(56) 위에 `lightning`. 이펙트 pivot은 두 펫 pivot의 가운데(`between`). Task 7 |
| `node art/review.mjs --light-check [--palette n]` | `light-check/light[.p<n>].png`, `dark[.p<n>].png`: `light_background_check`(Task 8). 목록의 모든 시트를 한 장에 한 줄씩(프레임 7–8개, 2배율). 펫은 색 n, 이펙트는 시트 그대로 |

### validate.mjs

`node art/validate.mjs [--only <id>]...` 어기면 항목을 출력하고 1로 끝난다.

- `files`: 목록의 모든 시트에 PNG와 JSON. 펫 상태는 `<s>.png`, `<s>.json`, `<s>.glow.p0–p7.png` 10개
- `layers`: 펫 상태의 color 층과 glow 층 8장의 크기가 같고 JSON `meta.size`와 같다. glow 픽셀의 A는 0 또는 255
- `palette_purity`: color 층에서 A > 0인 픽셀의 RGB는 `base_palette`나 `prop_colors` 중 하나. `prop_colors`는 `base_palette`와 겹치지 않는다
- `meta`: `meta.pixelfx`에 fps, frames, frameSize, pivot, loop. 펫 상태는 `anchors.head`도
- `pivot`: 첫 프레임(또는 `feet_frame`)의 몸(기준 팔레트 색) 가장 아래 줄이 pivot y와 ±1px, 그 줄 가운데가 pivot x와 ±1px, 발 위치가 기준 Idle과 ±1px
- `size`: 프레임 높이 80px 이하(모든 시트), 펫 상태 시트 픽셀 수 552,000 이하
- `fps`: idle, thinking, typing, building, juggling, conducting, mini, waiting, glare, held와 이펙트 exclaim, think-bubble, vein은 12fps 이하. walk, enter, exit, idle-hop, done, error, fight, shocked와 나머지 이펙트는 24–30fps
- `palettes`: `agent_palettes` 8개가 각각 서로 다른 7색이고, 팔레트끼리 같지 않고, 0번이 `base_palette`와 같고, 어느 색도 `prop_colors`와 겹치지 않는다(Task 8)

### 굽기 결과의 바이트

같은 소스면 같은 픽셀이 나온다. PNG 바이트는 Node가 쓰는 zlib에 따라 달라진다(pixelfx `png.mjs`의 `deflateSync` level 9). 지금 커밋된 시트는 Homebrew Node 26.13.0(zlib 1.2.12)으로 구웠고, 같은 Node로 다시 구우면 바이트까지 같다(2026-12-16, `git status` 변경 없음). nvm Node 24·22나 다른 Node 26 빌드(zlib 1.3.x)로 구우면 픽셀은 같은데 PNG 161개가 모두 바뀐 것으로 보인다. 그럴 때는 `/opt/homebrew/bin/node`로 다시 굽는다.

### pixelfx check.mjs 경고

`(cd art/.pixelfx && node tools/check.mjs …)`는 `slime/idle-hop`, `slime/enter`, `slime/done`에 "px still drawn at t = duration: one-shots should end empty" 경고를 낸다(exit 0). 계획 3 표가 이 세 one-shot의 끝 프레임을 idle 첫 프레임과 이어지게 하라고 정했기 때문에 끝 프레임에 펫이 그려져 있는 것이 맞다. 이 경고는 받아들인다. 다른 경고(loop seam 등)는 고친다.

### 층 합성 확인

`node art/fixtures/composite/make.mjs`: `slime/idle`을 팔레트 1(파랑)로 앱 방식(치환 + `idle.glow.p1.png` 합성)으로 합성한 결과와 pixelfx가 파랑으로 직접 구운 `--sheet` 시트를 모든 프레임에서 비교하고, 프레임 0을 `color.png`, `glow.p1.png`, `baked.p1.png`로 쓴다. 2026-12-16 결과: 230,400픽셀 중 0개 다름, 최대 채널 차 0.

## 애니메이션 작업 절차 (Task 3–7 공통, 계획 3 Task 2)

Task 3–7의 애니메이션마다 다음 단계를 그대로 따른다. 연출, fps, 반복 여부, 확인 포인트는 계획 3 Task 3–7의 표가 정한다.

1. **한 줄 연출**: 표의 연출을 `art/fx/…/<name>.js` 머리 주석에 옮긴다.
2. **참고 찾기**: `(cd art/.pixelfx && node tools/list.mjs <단어>)`로 가까운 이펙트 2–3개를 찾아 읽고 기법을 가져온다. 위 "펫 상태 소스 규칙"(몸 색은 `options.palette`에서, 빛은 `glow()`로 light 버퍼에만, 소품 색은 `prop_colors`)을 지킨다.
3. **초안**: 연출이 열려 있으면 서로 다른 초안 3개를 만들어 모두 굽고 contact sheet를 본 뒤 고른다. 고르지 않은 초안은 지운다.
4. **보기, 판단, 고치기**: `node art/bake.mjs <id> && node art/review.mjs <id>`로 확인 이미지를 만들어 열어 본다. 가장 나쁜 점 하나를 고친다. 최소 3번 반복한다(충돌 장면은 5번). 판단 기준은 `art/.pixelfx/docs/AUTHORING.md`의 점검 항목이다(뭉개짐, 점 노이즈, 힘없는 움직임, 뻣뻣함, 탁한 색, 평평함, 이음매). 밝은 배경에서 외곽선과 glow를 특히 본다.
5. **검사**: `(cd art/.pixelfx && node tools/check.mjs busypets-<pet>/<state>)`(이펙트는 `busypets/<name>`)가 깨끗하게 통과하고, `node art/validate.mjs --only <id>`가 통과한다. 모든 시트가 갖춰진 뒤(Task 8)에는 `node art/validate.mjs`.
6. **사용자 확인**: 실행자는 멈추고 사용자에게 다음을 전달한다.
   - `art/review/<id>/`의 GIF 두 벌(어두운 배경, 밝은 배경)과 contact sheet 경로
   - 연출 한 줄
   - 확인 포인트

   사용자가 승인하면 `art/APPROVALS.md`에 `| <id> | <날짜> | <커밋 해시> | <사용자 한마디> |`를 적는다. 고칠 점을 말하면 4번으로 돌아간다. 여러 애니메이션을 한 번에 보여줘도 되지만, 승인은 애니메이션마다 따로 받는다.
7. **Commit**: 애니메이션 하나 또는 Task 하나 단위로 `feat(art): add the slime <name> animation`.
