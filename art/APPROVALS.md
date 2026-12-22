# 승인 기록

애니메이션마다 사용자 확인을 받은 것만 적는다(계획 3 Task 2 절차 6번). 승인은 애니메이션마다 따로 받는다.

| id | 날짜 | 커밋 해시 | 사용자 한마디 |
|---|---|---|---|
| slime/idle | 2026-12-16 | 043be6b | 통과 |
| slime/idle-hop | 2026-12-16 | 043be6b | 통과 |
| slime/walk | 2026-12-16 | 043be6b | 통과 |
| slime/enter | 2026-12-16 | 043be6b | 통과 |
| slime/exit | 2026-12-16 | 043be6b | 통과 |
| slime/thinking | 2026-12-16 | 043be6b | 통과 |
| slime/typing | 2026-12-16 | 043be6b | 통과 |
| slime/building | 2026-12-16 | 043be6b | 통과 |
| slime/juggling | 2026-12-16 | 043be6b | 통과 |
| slime/conducting | 2026-12-16 | 043be6b | 통과 |
| slime/mini | 2026-12-16 | 043be6b | 통과 |
| slime/waiting | 2026-12-16 | 043be6b | 통과 |
| slime/done | 2026-12-16 | 043be6b | 통과 |
| slime/error | 2026-12-16 | 043be6b | 통과 |
| slime/glare | 2026-12-16 | 043be6b | 통과 |
| slime/fight | 2026-12-16 | 043be6b | 통과 |
| slime/shocked | 2026-12-16 | 043be6b | 통과 |
| poof | 2026-12-16 | 043be6b | 통과 |
| think-bubble | 2026-12-16 | 043be6b | 통과 |
| exclaim | 2026-12-16 | 043be6b | 통과 |
| sparkle | 2026-12-16 | 043be6b | 통과 |
| dizzy | 2026-12-16 | 043be6b | 통과 |
| vein | 2026-12-16 | 043be6b | 통과 |
| fight-cloud | 2026-12-16 | 043be6b | 통과 |
| lightning | 2026-12-16 | 043be6b | 통과 |
| palettes | 2026-12-16 | 043be6b | 통과 |
| axolotl/*(18개) | 2026-12-22 | 이 행을 더한 커밋 | 진행해(내장 펫으로 넣기) |
| redpanda/*(18개) | 2026-12-22 | 이 행을 더한 커밋 | 승인 |
| penguin/*(18개) | 2026-12-22 | 이 행을 더한 커밋 | 승인 |
| dragon/*(18개) | 2026-12-22 | 이 행을 더한 커밋 | 승인 |
| icons | 2026-12-16 | 043be6b | 통과 |

## 승인 대기(초안)

아래는 사용자 확인 전이다. 승인되면 위 표에 `| <id> | <날짜> | <커밋 해시> | <사용자 한마디> |` 행을 옮겨 적는다.

| id | 만든 날 | 확인 이미지 | 연출 |
|---|---|---|---|
| slime/held | 2026-12-17 | `art/review/slime/held/` | 정수리를 집혀 물방울처럼 매달려 좌우로 천천히 흔들린다. 동그란 눈, 올라간 눈썹, 작은 o 입, 식은땀, 바닥에 맺혔다 돌아가는 물방울 |

고양이·강아지 초안(`cat/*`, `dog/*`, `held` 포함)은 승인 전에 뺐다(2026-12-17 사용자 결정, 전준연: "펫은 일단 슬라임만 있는거로 하자"). 마지막 전체 판은 커밋 `5b70010`에 있다(`git checkout 5b70010 -- assets/pets/cat assets/pets/dog art/fx/pets/cat art/fx/pets/dog art/fx/pets/_animal.js art/fx/pets/_states.js`).
