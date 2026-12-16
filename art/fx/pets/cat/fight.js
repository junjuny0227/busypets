// cat/fight — 연출: 몸을 뒤로 움츠렸다가 앞(오른쪽)으로 덤벼들어 부딪고 눌렸다가 튕겨 나온다. 1초에 두 번. 24fps 반복.
// 초안(사용자 승인 전). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "fight"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-cat/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "fight");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
