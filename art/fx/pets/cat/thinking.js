// cat/thinking — 연출: 앉아서 위를 올려다보며 눈을 굴리고, 머리 위에 생각 거품 세 개가 차례로 떠올랐다 터진다. 12fps 반복.
// 초안(사용자 승인 전). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "thinking"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-cat/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "thinking");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
