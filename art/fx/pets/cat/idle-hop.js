// cat/idle-hop — 연출: 몸을 낮췄다가 제자리에서 통 뛰어올라 네 발을 뻗고, 착지할 때 눌렸다가 앉은 자세로 돌아온다. 30fps 한 번(마지막 프레임 = idle 첫 프레임).
// 초안(사용자 승인 전). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "idle-hop"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-cat/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "idle-hop");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
