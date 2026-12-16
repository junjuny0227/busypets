// cat/glare — 연출: 선 채 오른쪽을 노려본다: 눈을 가늘게 뜨고 귀를 젖히고 등 털과 꼬리를 부풀리며, 콧김을 훅 내뿜고 화난 표시가 두 번 욱신거린다. 12fps 반복.
// 초안(사용자 승인 전). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "glare"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-cat/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "glare");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
