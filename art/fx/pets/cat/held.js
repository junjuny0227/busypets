// cat/held — 연출: 마우스가 목덜미(정수리)를 집어 들어 올린 동안: 머리는 집힌 자리에 있고 몸은 아래로 늘어져 좌우로 천천히 흔들린다(다리·꼬리는 한 박자 늦게). 동그란 눈, 작은 o 입, 식은땀 한 방울 — 놀랐지만 괜찮은 얼굴. 12fps 반복.
// 초안(사용자 승인 전, 2026-12-17 사용자 결정: 드래그하는 동안 보이는 상태). 몸은 art/fx/pets/_animal.js, 연출은 art/fx/pets/_states.js의 "held"가 그린다(pixelfx 코어와
// src/fx/critters/_lib.js를 쓴다, MIT, Copyright (c) 2026 Patch). 종 설정은 ./_species.js.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-cat/에 복사해 굽는다. import는 그 자리 기준이다.
import { SPECIES } from "./_species.js";
import { makeState } from "./_states.js";

const fx = makeState(SPECIES, "held");
export const meta = fx.meta;
export const draw = fx.draw;
export const drawBack = fx.drawBack;
