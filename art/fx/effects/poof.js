// poof — 연출: 연기 고리와 작은 별 부스러기. 30fps 한 번(계획 3 Task 3). slime/exit가 터지는 프레임(exit.json
// meta.pixelfx.pop_frame)에 발 자리(effects.toml anchor = "feet")에 얹는다.
//
// 흰 점이 한 번 번쩍이고, 둥근 연기 덩어리들이 바닥에 비스듬히 누운 고리 모양으로 퍼져 나가며 부풀었다가 하나씩
// 작아져 사라진다(뒤쪽 반은 한 단계 어둡게 먼저 그려 깊이를 준다). 가운데에서는 큰 덩어리 몇 개가 위로 떠오르고,
// 바닥에는 먼지가 양옆으로 밀려나며, 별 부스러기가 튀어 올랐다 떨어지며 반짝인다. 연기는 p.disc(반투명)로 그리고
// 체크무늬 디더를 쓰지 않는다.
//
// 위에서 빛을 받는 둥근 연기(그림자 → 몸 → 밝은 윗면 세 겹)는 Sprite Fusion의 explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion, MIT License, Copyright (c) 2026 Hugo Duprez)의 기법이다.
// pixelfx src/fx/spawn/poof.js(MIT, Copyright (c) 2026 Patch)를 참고했지만 코드는 새로 썼다(바닥에 누운 고리, 순수 함수).
//
// 공용 이펙트는 에이전트 색이 없다. bake.mjs가 합성 시트(premultiplied)로 assets/effects/poof.png에 굽는다.
import { fit, seg, clamp, ease, lerp, rng, sparkle, flare, TAU, WHITE } from "../../core/index.js";

export const meta = {
  name: "Poof",
  desc: "A white pop, then a flat ring of soft round smoke puffs rolls out along the floor, swells and goes out puff by puff while a few lift from the middle and little stars spin off.",
  tags: ["busypets", "poof", "smoke", "despawn", "one-shot"],
  size: [96, 80],
  origin: [48, 72],
  duration: 1.0,
  loop: false,
  fps: 30,
  bg: "ground",
  options: {
    palette: ["#2e2a40", "#5c5778", "#948eae", "#c9c5dc", "#efedf7"],
    stars: ["#ffcf3f", "#fff0a0", "#ffffff"],
    seed: 5,
  },
};

const D = meta.duration, CY = -16, NRING = 14, NMID = 3;

// 고리의 연기 덩어리 i: 고리 위 각도 a, 퍼지는 거리, 크기, 수명
function ringPuff(i, o) {
  const r = rng(o.seed, i, 3), a = (i / NRING) * TAU + r.range(-0.18, 0.18);
  return { a, R: r.range(25, 31), r1: r.range(3.6, 5.2), life: r.range(0.55, 0.85), delay: r.range(0, 0.04), lift: r.range(3, 7) };
}
function midPuff(i, o) {
  const r = rng(o.seed, i, 4);
  return { x: r.range(-5, 5), r1: r.range(4, 5.5), life: r.range(0.6, 0.85), delay: r.range(0.04, 0.1), lift: r.range(14, 22) };
}
// 덩어리 반지름: 빠르게 부풀어 숨 쉬듯 흔들리다가, 끝에서 오그라들며 사라진다(흐려지지 않고 하나씩 꺼진다)
function radius(age, life, r1) {
  const u = age / life;
  if (u <= 0 || u >= 1) return 0;
  const grow = r1 * (0.45 + 0.55 * ease.outBack(clamp(age / 0.2), 1.8)), breathe = 1 + 0.05 * Math.sin(age * 15 + r1);
  return grow * breathe * (u < 0.6 ? 1 : 1 - ease.inBack(clamp((u - 0.6) / 0.4), 1.3));
}
// 위에서 빛을 받는 연기 덩어리 한 겹씩: shade(아래 오른쪽 그림자), body, cap(위 왼쪽 밝은 면)
function puff(p, C, x, y, r, age, layer, back) {
  if (r < 0.7) return;
  // 뒤쪽 반은 밝은 윗면 없이 조금 더 투명하게(어두운 색으로 낮추면 탁한 회색 덩어리로 보인다)
  const a = Math.min(1, age * 18) * (back ? 0.8 : 1), hot = age < 0.1;
  if (layer === 0) p.disc(x + r * 0.15, y + r * 0.2, r, hot ? C[3] : C[1], 0.78 * a);
  else if (layer === 1) p.disc(x - r * 0.06, y - r * 0.08, r * 0.86, hot ? C[4] : C[2], 0.86 * a);
  else if (!back || hot) {
    p.disc(x - r * 0.28, y - r * 0.34, r * 0.44, hot ? WHITE : C[3], 0.85 * a);
    if (age < 0.22) p.disc(x - r * 0.32, y - r * 0.38, r * 0.2, WHITE, 0.9 * a * (1 - age / 0.22));
  }
}

function ringPos(q, age) {
  const k = ease.outExpo(clamp(age / 0.5)), R = lerp(6, q.R, k);
  return [Math.cos(q.a) * R, CY + 5 + Math.sin(q.a) * R * 0.42 - q.lift * ease.inOutSine(clamp(age / q.life))];
}

function drawRing(p, C, t, o, back) {
  for (const layer of [0, 1, 2])
    for (let i = 0; i < NRING; i++) {
      const q = ringPuff(i, o), age = t - q.delay;
      if (age <= 0 || (Math.sin(q.a) < 0) !== back) continue;
      const [x, y] = ringPos(q, age), r = radius(age, q.life, q.r1) * (back ? 0.9 : 1);
      // 바닥 밑으로 내려가지 않게
      puff(p, C, x, Math.min(y, -r * 0.75), r, age, layer, back);
    }
}

export function drawBack(p, t, o) {
  const C = fit(o.palette, 5);
  if (t >= D) return;
  // 뒤쪽 반 고리(한 단계 어둡게)
  drawRing(p, C, t, o, true);
  // 바닥에 비친 터짐 빛
  const s = 1 - seg(t, 0.05, 0.7);
  if (s > 0) p.glow(0, -2, 30, C[3], 0.28 * s);
}

export function draw(p, t, o) {
  const C = fit(o.palette, 5), S = fit(o.stars, 3);
  if (t >= D) return;
  // 바닥 먼지: 양옆으로 밀려나며 납작하게 퍼졌다 사라진다
  for (let i = 0; i < 6; i++) {
    const r = rng(o.seed, i, 6), side = i % 2 ? 1 : -1, life = r.range(0.4, 0.62), age = t - r.range(0.06, 0.1);
    if (age <= 0 || age >= life) continue;
    const k = age / life, x = side * (r.range(10, 14) + r.range(16, 26) * ease.outCubic(clamp(age / 0.35)));
    p.disc(x, -1.5 - k * 2, r.range(1.8, 3) * (0.7 + k * 0.8), C[2], 0.65 * (1 - k));
  }
  // 고리 앞쪽 반
  drawRing(p, C, t, o, false);
  // 가운데에서 떠오르는 큰 덩어리
  for (const layer of [0, 1, 2])
    for (let i = 0; i < NMID; i++) {
      const q = midPuff(i, o), age = t - q.delay;
      if (age <= 0) continue;
      const r = radius(age, q.life, q.r1);
      puff(p, C, q.x * (1 + age), CY - 2 - q.lift * ease.outCubic(clamp(age / q.life)), r, age, layer, false);
    }
  // 펑: 흰 원과 8갈래 빛살 두 프레임, 그리고 빛
  if (t < 0.07) {
    const k = t / 0.07;
    // 밝은 바탕에서도 보이게 바깥에 한 단계 어두운 테
    p.circle(0, CY, 9 + 3 * k, C[2]);
    p.circle(0, CY, 8 + 3 * k, C[4]);
    p.circle(0, CY, 6 + 3 * k, WHITE);
    flare(p, 0, CY, 18 * (1 - k * 0.5), 1 - k, [C[2], C[3], C[4], WHITE]);
  }
  const fl = Math.exp(-t * 10);
  p.glow(0, CY, 40, C[3], 0.55 * fl);
  p.glow(0, CY, 16, WHITE, 0.5 * Math.exp(-t * 30));
  // 별 부스러기: 위로 튀어 올라 포물선으로 떨어지며 반짝이다 꺼진다
  for (let i = 0; i < 8; i++) {
    const r = rng(o.seed, i, 8), a = -Math.PI / 2 + r.range(-1.25, 1.25), sp = r.range(70, 120), life = r.range(0.5, 0.85), age = t - r.range(0.03, 0.1);
    if (age <= 0 || age >= life) continue;
    const k = age / life, x = Math.cos(a) * (6 + sp * 0.32 * ease.outCubic(clamp(age / 0.6))), y = Math.min(-2, CY + Math.sin(a) * (6 + sp * age) + 260 * age * age);
    const tw = 0.55 + 0.45 * Math.sin(age * 26 + i * 1.9), arm = (r.chance(0.4) ? 2.6 : 1.7) * (1 - k * 0.6) * tw;
    const c = i % 3 === 0 ? S[2] : i % 3 === 1 ? S[1] : S[0];
    sparkle(p, x, y, arm, c, S[0], 0.7 * (1 - k));
    p.px(x, y, c);
    p.glow(x, y, 6, S[0], 0.3 * (1 - k) * tw);
  }
}
