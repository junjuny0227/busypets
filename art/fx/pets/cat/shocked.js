// cat/shocked — 연출: 번개를 맞아 감전된다: 뼈가 비치게 두 번 번쩍이고(밝은 몸에 검은 뼈, 어두운 몸에 흰 뼈), 털이 곤두선 채 떨다가 그을려 연기가 오른다. 24fps 반복.
// 초안(사용자 승인 전). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "shocked"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-cat/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "shocked");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
