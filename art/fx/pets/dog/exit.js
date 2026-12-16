// dog/exit — 연출: 앉은 채 몸을 부르르 떨며 털이 부풀고 눈을 질끈 감았다가 펑 하고 사라진다(poof 이펙트와 함께). 30fps 한 번.
// 초안(사용자 승인 전). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "exit"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-dog/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "exit");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
