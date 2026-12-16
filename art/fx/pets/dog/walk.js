// dog/walk — 연출: 오른쪽으로 종종걸음 하는 한 주기(제자리 기준, 이동은 렌더러가 한다). 대각선 다리가 번갈아 나가고 몸·귀·꼬리가 통통 튄다. 24fps 반복.
// 초안(사용자 승인 전). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "walk"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-dog/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "walk");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
