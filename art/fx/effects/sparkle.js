// sparkle — 연출: 반짝임만. 머리 위(head 자리)에서 빛이 번쩍 터지고, 네 갈래 별 여덟 개가 빠르게 퍼졌다가
// 느려지며 반짝이고, 작은 반짝이 가루가 천천히 떨어지며 사라진다. 30fps 한 번(약 1초, 계획 3 Task 6).
// done 상태의 대체 규칙(idle-hop + sparkle)에 렌더러가 얹는다. slime/done의 반짝임과 박자·색이 같다.
//
// 번쩍임(flare)과 네 갈래 별(sparkle)은 pixelfx src/core/sim.js의 도우미를 쓰고, 터진 뒤 퍼졌다 느려지며 반짝이는
// 박자는 pixelfx src/fx/pickups/collect-burst.js(MIT, Copyright (c) 2026 Patch)를 참고했다.
// 마지막 프레임은 비어 있다.
import { fit, seg, ease, sparkle, flare, rand, TAU } from "../../core/index.js";

export const meta = {
  name: "Sparkle",
  desc: "A celebratory burst above the head: a white flash, eight four-pointed stars fly out, slow down and twinkle, and a little glitter drifts down and fades.",
  tags: ["busypets", "celebrate", "sparkle", "one-shot"],
  size: [72, 64],
  origin: [36, 58], // pivot = head 자리
  duration: 1,
  loop: false,
  fps: 30,
  bg: "ground",
  // 어두운 금빛 → 흰빛(밝은 배경에서도 보이게 가장 어두운 단계는 진한 주황)
  options: { palette: ["#ff7a1f", "#ffb42e", "#ffe14d", "#fff6c8", "#ffffff"], seed: 3 },
};

/** 터지는 자리(pivot 기준). done 시트와 같다 */
export const BURST = [0, -9];
const N = 8;

/** 별 i의 시간 t에서의 자리·크기(없으면 null). 빠르게 퍼졌다가 느려지고, 살짝 떨어지며 반짝이다 사라진다. */
export function star(i, t, seed, t0 = 0.04) {
  const life = 0.58 + 0.3 * rand(seed, i, 1), u = (t - t0) / life;
  if (u < 0 || u >= 1) return null;
  // 위쪽 2/3 둘레로만 퍼진다(아래로 퍼지면 펫 얼굴을 가린다)
  const an = -Math.PI / 2 + ((i + 0.5) / N - 0.5) * TAU * 0.68 + (rand(seed, i, 2) - 0.5) * 0.3;
  const R = (i % 2 ? 15 : 23) + 4 * rand(seed, i, 3), r = R * ease.outCubic(Math.min(1, u * 2.4));
  const x = BURST[0] + Math.cos(an) * r, y = BURST[1] + Math.sin(an) * r * 0.85 + 4 * u * u;
  // 크기: 처음에 크고, 반짝이며(두 번) 줄어든다
  const tw = 0.55 + 0.45 * Math.cos(u * TAU * 2 + rand(seed, i, 4) * 2);
  const arm = (i % 2 ? 2.8 : 4.2) * (1 - u * 0.75) * tw * Math.min(1, u * 8);
  return { x, y, arm, u };
}

export function draw(p, t, o) {
  const C = fit(o.palette, 5), [bx, by] = BURST;
  // 번쩍임: 2–3프레임 동안 흰 빛
  if (t < 0.13) {
    const k = t < 0.04 ? 0.5 + 0.5 * (t / 0.04) : 1 - seg(t, 0.04, 0.13); // 첫 프레임부터 보인다
    flare(p, bx, by, 13 * k, k, [C[0], C[1], C[2], C[3]]);
    sparkle(p, bx, by, Math.round(5 * k), C[3], C[2], 0);
    p.glow(bx, by, 26, C[2], 0.85 * k);
    p.glow(bx, by, 9, C[4], 0.6 * k);
  }
  // 별 여덟 개
  for (let i = 0; i < N; i++) {
    const s = star(i, t, o.seed);
    if (!s) continue;
    const n = Math.round(s.arm);
    if (n >= 1) sparkle(p, s.x, s.y, n, i % 3 ? C[1] : C[2], C[0], 0.45 * (1 - s.u));
    else p.dot(s.x, s.y, C[1], (1 - s.u) * 1.6);
  }
  // 반짝이 가루: 터질 때 흩어져 천천히 떨어지며 깜빡인다
  for (let j = 0; j < 14; j++) {
    const t0 = 0.06 + 0.1 * rand(o.seed, j, 5), life = 0.5 + 0.3 * rand(o.seed, j, 6), u = (t - t0) / life;
    if (u < 0 || u >= 1) continue;
    const an = -Math.PI / 2 + (rand(o.seed, j, 7) - 0.5) * TAU * 0.75, sp = 8 + 14 * rand(o.seed, j, 8), r = sp * ease.outQuad(Math.min(1, u * 1.5));
    const x = bx + Math.cos(an) * r, y = by + Math.sin(an) * r * 0.7 + 8 * u * u;
    if (Math.floor(t * 30 + j) % 3 === 0) continue; // 깜빡임
    p.dot(x, y, j % 2 ? C[2] : C[1], (1 - u) * 1.5);
    p.glow(x, y, 4, C[2], 0.25 * (1 - u));
  }
  // 남은 빛이 천천히 꺼진다
  if (t < 0.7) p.glow(bx, by, 26, C[1], 0.22 * (1 - seg(t, 0.05, 0.7)));
}
