// lightning — 연출: 위에서 두 펫 사이로 번개가 떨어지고 바닥에 불꽃이 튄다. 1.5초마다 한 번 치는 반복:
// 하늘 끝에서 잔 전기가 지직거리다, 가는 선도(leader)가 내려오고, 굵은 번개가 바닥을 때려 흰 프레임 두 장으로 번쩍이고,
// 한 번 더 짧게 번쩍인 뒤(재타격) 채널이 식어 사라진다. 바닥에서는 불꽃이 튀어 구르고, 그을린 자국이 식으며 연기가 오른다.
// 30fps 반복(계획 3 Task 7). anchor between: pivot(바닥 가운데)을 두 펫 pivot의 가운데에 맞춘다.
// 밝은 프레임은 두 장 이하로 이어지고 1.5초에 두 번(타격·재타격)만 번쩍인다. slime/shocked가 같은 시각에 맞춰 깜빡인다.
//
// 번개 모양과 칠하기(짙은 테, 옅은 몸, 흰 심, 따라가는 빛), 불꽃 궤적, 그을음은 pixelfx src/fx/lightning/_lib.js(MIT,
// Copyright (c) 2026 Patch)를 쓴다. 그 파일은 Sprite Fusion의 lightning(https://www.spritefusion.com/pixel-art-vfx/lightning),
// MIT License, Copyright (c) 2026 Hugo Duprez를 각색한 것이다.
import { fit, ease, rand, Rng, TAU, hex } from "../../core/index.js";
import { VOLT, PLASMA, zigzag, stroke, crackle, trace, scorch, flight, spark, puff, frameRng } from "../lightning/_lib.js";

export const meta = {
  name: "Lightning between",
  desc: "Every 1.5 s a bolt drops from the top between two pets: a leader steps down, the strike flashes white twice, sparks spray and bounce on the floor, a scorch cools and smokes.",
  tags: ["busypets", "lightning", "strike", "conflict", "loop"],
  size: [96, 80],
  origin: [48, 76],
  duration: 1.5,
  loop: true,
  fps: 30,
  bg: "ground",
  options: { palette: VOLT, seed: 4 },
};

const D = meta.duration;
// 시각(초). slime/shocked와 같은 값을 쓴다(24fps와 30fps 모두 프레임 경계: 1/6초의 배수)
export const STRIKE = 1 / 3, RESTRIKE = 0.5;
const TOP = -72, LEAD = 0.1; // 선도는 타격 0.1초 전에 내려오기 시작한다

function bolts(seed) {
  const R = new Rng(seed * 17 + 3);
  return { strike: zigzag(R, 2, TOP, 0, -1, 0.34, 0.9), again: zigzag(new Rng(seed * 17 + 9), -2, TOP, 0, -1, 0.3, 0.45) };
}
const CACHE = new Map(), SPARKS = PLASMA.map(hex);

export function draw(p, t, o) {
  const C = fit(o.palette, 8), seed = o.seed;
  if (!CACHE.has(seed)) CACHE.set(seed, bolts(seed));
  const B = CACHE.get(seed), f = Math.round(t * meta.fps);

  // 1) 하늘 끝의 잔 전기: 타격 전 0.3초 동안 위 가장자리에서 짧은 가지가 지직거린다(어둡게, 번쩍이지 않게)
  const pre = STRIKE - t;
  if (pre > 0 && pre < 0.3 && f % 2 === 0) {
    const R = frameRng(seed, f, 1), k = 0.22 + 0.2 * (1 - pre / 0.3);
    for (let i = 0; i < 1; i++) {
      const x0 = R.range(-14, 14), a = R.range(0.6, 2.5);
      // 흰 심이 서지 않게 낮은 세기로(k 0.3 아래는 옅은 몸만 그린다)
      crackle(p, zigzag(R, x0, TOP + 1, x0 + Math.cos(a) * R.range(6, 11), TOP + 1 + Math.sin(a) * R.range(3, 7), 0.4, 0.3), k, C, 0.25);
    }
    p.glow(0, TOP + 6, 10, C[4], 0.12 * k);
  }

  // 2) 선도: 가는 선이 계단처럼 내려온다
  const lu = (t - (STRIKE - LEAD)) / LEAD;
  if (lu >= 0 && lu < 1) {
    const pts = B.strike.paths[0].pts, n = Math.max(2, Math.ceil(pts.length * ease.inQuad(lu)));
    trace(p, pts, C[5], 1, 0, n - 1);
    trace(p, pts, C[3], 1, 0, Math.max(0, n - 6));
    p.glow(pts[n - 1][0], pts[n - 1][1], 8, C[5], 0.4);
  }

  // 3) 타격: 흰 프레임 두 장 → 보통 색으로 식는다. 재타격은 흰 프레임 한 장
  // 흰 프레임은 프레임 번호로 정한다(시각 비교는 부동소수 오차로 한 장 늘어난다)
  const age = t - STRIKE, fS = Math.round(STRIKE * meta.fps), fR = Math.round(RESTRIKE * meta.fps);
  if (f >= fS && f < fR) {
    const hero = f < fS + 2, k = hero ? 1 : 0.85 - 0.12 * (f - fS - 2);
    stroke(p, B.strike, k, C, hero ? 1.25 : 1, { hero, light: hero ? 0.75 : 0.45, core: hero ? 0.9 : 0, minY: TOP + 8 });
    if (hero) p.glow(0, -30, 34, C[5], 0.32);
  }
  if (f >= fR && f < fR + 3) {
    const hero = f === fR;
    stroke(p, B.again, hero ? 0.95 : 0.6, C, hero ? 1.15 : 0.9, { hero, light: hero ? 0.6 : 0.35, minY: TOP + 8 });
  }
  // 채널이 식는다: 보라 잔상이 끊기며 사라진다
  const cool = t - (RESTRIKE + 0.1);
  if (cool >= 0 && cool < 0.25) {
    const pts = B.again.paths[0].pts, u = cool / 0.25, R = frameRng(seed, f, 5);
    for (let i = 0; i < pts.length - 1; i++) if (R.next() > u * 1.1) p.line(pts[i][0], pts[i][1], pts[i + 1][0], pts[i + 1][1], u < 0.4 ? C[3] : C[2]);
  }

  // 4) 바닥: 그을린 자국(뜨겁게 시작해 식는다), 바닥 빛, 불꽃, 연기
  if (age >= 0) {
    const heat = Math.max(0, 1 - age / 0.5), fade = Math.min(1, (0.62 - age) / 0.22);
    scorch(p, 0, -0.5, 9, heat, Math.max(0, fade), 2);
    p.glow(0, -3, 22, C[4], (f < fS + 2 ? 0.6 : 0.3) * Math.max(0, 1 - age / 0.4));
    // 불꽃: 두 펫 쪽으로 튀어 바닥에서 튕긴다(순수 반복이라 궤적은 시각만으로 계산한다)
    for (let i = 0; i < 16; i++) {
      const life = 0.35 + 0.35 * rand(seed, i, 2), a = -Math.PI / 2 + (rand(seed, i, 3) - 0.5) * 2.6, sp = 90 + 130 * rand(seed, i, 4);
      const sa = age - 0.012 * (i % 3);
      if (sa < 0 || sa >= life) continue;
      const [x, y, vx, vy] = flight(rand(seed, i, 5) * 4 - 2, -2, Math.cos(a) * sp, Math.sin(a) * sp, sa, { g: 0.55, drag: 2.4, floor: -0.5, bounce: 0.4 });
      if (Math.abs(x) > 44 || y < -72) continue;
      spark(p, x, y, vx, vy, 1 - sa / life, SPARKS);
    }
    // 연기: 식은 자리에서 작은 덩이 둘이 오르며 옅어진다
    for (let i = 0; i < 2; i++) {
      const sa = age - 0.2 - i * 0.12, life = 0.5;
      if (sa < 0 || sa >= life) continue;
      const u = sa / life;
      puff(p, (i ? 2 : -2) + Math.sin(u * TAU) * 1.5, -3 - 14 * ease.outCubic(u), 1.8 + i * 0.4, u, C[2]);
    }
  }
}
