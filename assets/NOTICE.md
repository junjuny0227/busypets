# 고지 (assets)

`assets/`의 그림(펫 시트, 공용 이펙트 시트, 아이콘)과 그것을 만든 `art/` 소스에 대한 고지다(계획 3 Task 8). 앱 배포본의 `NOTICE`는 계획 5가 이 내용을 포함해 만든다.

## 이 저장소에서 만든 그림

`assets/pets/`, `assets/effects/`, `assets/icons/`의 그림과 `art/`의 소스는 이 저장소에서 만들었고, 저장소 라이선스(MIT, 루트 `LICENSE`, Copyright (c) 2026 전준연)를 따른다. 아래의 각색 부분은 원저작자의 MIT 고지를 함께 지닌다.

## 고양이·강아지·헬로키티·쿠로미 펫 (초안)

`assets/pets/cat`, `assets/pets/dog`, `assets/pets/hello-kitty`, `assets/pets/kuromi`와 그 소스(`art/fx/pets/_animal.js`, `art/fx/pets/_states.js`, `art/fx/pets/<pet>/`)는 2026-12-17에 만든 초안이고 아직 사용자 승인 전이다(`art/APPROVALS.md`에 행이 없다). pixelfx 코어와 `src/fx/critters/_lib.js`의 `Grid`·`spring`, `src/fx/status/_lib.js`의 `icon`·`bitmap`, `src/core/sim.js`의 `sparkle`로 그렸고, 느낌표·별 고리·화난 표시는 슬라임 상태 소스(아래 pixelfx 절의 각색)에서 옮겨 왔다.

- 고양이와 강아지는 이 저장소의 MIT 라이선스를 따른다.
- **Hello Kitty / Kuromi © Sanrio; not covered by this repo's MIT license.** 헬로키티와 쿠로미는 산리오(Sanrio Co., Ltd.)의 캐릭터다. 사용자 결정(2026-12-16)으로 공식 그림을 베끼지 않고 특징만 보고 새로 그린 팬 그림이며, 캐릭터에 대한 권리는 산리오에 있다. 이 저장소의 MIT 라이선스는 이 두 펫의 그림(`assets/pets/hello-kitty/`, `assets/pets/kuromi/`)과 소스(`art/fx/pets/hello-kitty/`, `art/fx/pets/kuromi/`)에 적용되지 않는다.

## pixelfx

그림은 [pixelfx](https://github.com/patch-gg/pixelfx)(커밋 `5294518ce7c72e48b6100a744596e0acf57f2826`)로 구웠고, `art/fx/`의 소스는 pixelfx 코어(`src/core/`)와 도우미(`src/fx/critters/_lib.js`, `src/fx/lightning/_lib.js`, `src/fx/status/_lib.js`)를 쓰며 다음 이펙트를 각색했다. 각 소스 파일 머리 주석에 출처가 있다.

- `src/fx/critters/slime.js` → 슬라임 몸·얼굴(`art/fx/pets/slime/*.js`)
- `src/fx/spawn/poof.js` → `poof`
- `src/fx/ui/exclamation.js` → `exclaim`, `slime/waiting`의 느낌표
- `src/fx/pickups/collect-burst.js` → `sparkle`(`slime/done`의 반짝임은 같은 박자로 `src/core/sim.js`의 `sparkle`·`flare`를 쓴다)
- `src/fx/status/stunned.js` → `dizzy`, `slime/error`의 별 고리
- `src/fx/status/rage.js` → `vein`, `slime/glare`의 화난 표시
- `src/fx/explosions/cartoon-pow.js` → `fight-cloud`
- `src/fx/lightning/_lib.js` → `lightning`(`slime/shocked`는 몸만 `critters/slime.js` 각색이다)

```
MIT License

Copyright (c) 2026 Patch
Copyright (c) 2026 Hugo Duprez

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Sprite Fusion (Hugo Duprez)

슬라임 웅덩이는 Sprite Fusion의 poison puddle(https://www.spritefusion.com/pixel-art-vfx/poison)을, 번개의 모양과 칠하는 법(`lightning`, pixelfx `src/fx/lightning/_lib.js`를 거쳐)은 Sprite Fusion의 lightning(https://www.spritefusion.com/pixel-art-vfx/lightning)을, 반짝임·불꽃 입자(pixelfx `src/core/sim.js`의 `sparkle`, `flare`)는 Sprite Fusion의 오픈소스 픽셀아트 VFX(https://www.spritefusion.com/pixel-art-vfx)를 각색한 것이다. Copyright (c) 2026 Hugo Duprez, MIT License(전문은 위 pixelfx 절과 같다).

## Galmuri 글꼴

`assets/fonts/Galmuri11.bdf`는 Galmuri11 Regular **v2.40.4**의 비트맵 글꼴(BDF)이다(https://github.com/quiple/galmuri, 내려받은 곳 https://github.com/quiple/galmuri/releases/download/v2.40.4/Galmuri-v2.40.4.zip). 고치지 않고 그대로 넣었으며 출처와 해시는 `assets/fonts/SOURCE.md`에 있다.

```
Copyright (c) 2019–2025 Lee Minseo (quiple@quiple.dev)

This font software is licensed under the SIL Open Font License, Version 1.1.
```

라이선스 전문은 `assets/fonts/OFL.txt`(SIL Open Font License 1.1, https://openfontlicense.org)에 있다. 글꼴은 이 저장소의 MIT 라이선스가 아니라 OFL을 따르며, 배포본에도 `OFL.txt`를 함께 넣는다.
