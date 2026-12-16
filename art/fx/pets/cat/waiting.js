// cat/waiting — 연출: 앉아서 앞(사용자 쪽)을 보며 귀를 쫑긋 세우고 박자마다 들썩이고, 머리 위 느낌표가 통통 튄다. 12fps 반복.
// 초안(사용자 승인 전). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "waiting"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-cat/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "waiting");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
