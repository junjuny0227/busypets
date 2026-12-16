// cat/conducting — 연출: 앉아서 앞발로 쥔 지휘봉을 4박자로 흔들고, 박자마다 고개를 끄덕인다(작은 펫은 렌더러가 옆에 그린다). 12fps 반복.
// 초안(사용자 승인 전). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "conducting"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-cat/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "conducting");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
