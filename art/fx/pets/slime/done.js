// slime/done — 연출: 몸을 낮췄다가 위로 통 점프하고, 꼭대기에서 반짝임이 터지며 눈을 웃듯 감고, 떨어져 납작하게
// 착지한 뒤 출렁이다 idle 자세로 돌아온다. 30fps 한 번(1초, 계획 3 Task 6). 렌더러가 3초 동안 보여주므로
// 마지막 프레임은 slime/idle의 첫 프레임과 같다(몸·얼굴·웅덩이·포자·빛 모두 idle의 t = 0 값으로 그린다).
//
// 몸·웅덩이·포자는 slime/idle(art/fx/pets/slime/idle.js)과 같다. idle은 pixelfx src/fx/critters/slime.js(MIT,
// Copyright (c) 2026 Patch)를 고친 것이고, 웅덩이는 Sprite Fusion의 poison puddle
// (https://www.spritefusion.com/pixel-art-vfx/poison, MIT License, Copyright (c) 2026 Hugo Duprez)을 각색한 것이다.
// 반짝임은 공용 이펙트 sparkle(art/fx/effects/sparkle.js)과 박자가 같고, pixelfx src/core/sim.js의 flare·sparkle을 쓴다.
//
// 몸 색은 모두 options.palette(7색)에서, 반짝임 색은 pet.toml prop_colors(#ff7a1f, #ffb42e, #ffe14d, #ffffff)에서
// 가져온다. 빛은 glow()로 light 버퍼에만 넣는다(계획 3 Global Constraints).
import { fit, seg, ease, lerp, cycle, hex, rand, sparkle, flare, TAU } from "../../core/index.js";
import { Grid, lnoise } from "../critters/_lib.js";

export const meta = {
  name: "Slime done",
  desc: "The slime crouches, springs straight up with a happy face as a burst of golden sparkles pops above it, lands with a squash and wobbles back into its idle pose.",
  tags: ["busypets", "slime", "done", "celebrate", "one-shot"],
  size: [96, 80],
  origin: [48, 72],
  duration: 1,
  loop: false,
  fps: 30,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  anchors: { head: [0, -31] },
};

const T = meta.duration;
const D = 2.5; // slime/idle의 주기. 웅덩이·포자·빛은 idle 시간 τ = t - T로 그려, 마지막 프레임이 idle의 t = 0과 같다
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-34, -72, 68, 74); // 점프하면 몸이 idle 격자(-48)보다 높이 올라간다
// 반짝임 색: 진한 주황, 주황, 노랑, 흰색(prop_colors)
const GOLD = ["#ff7a1f", "#ffb42e", "#ffe14d", "#ffffff"].map(hex);

// 박자(초): 웅크림 → 도약 → 꼭대기(반짝임) → 떨어짐 → 착지 → 출렁임 → idle 자세
const CROUCH = 0.1, LIFT = 0.16, APEX = 0.34, LAND = 0.52, SETTLE = 0.9, JUMP = 20;

function idlePose(t) {
  const ph = (t / D) * TAU;
  const s = 0.055 * Math.sin(ph) + 0.012 * Math.sin(ph * 2 + 0.6);
  const lean = 0.035 * Math.sin(ph + 1.1);
  return { s, lean };
}
function pose(t) {
  const I = idlePose(0);
  let s, by = 0, lean = I.lean;
  if (t < CROUCH) s = lerp(I.s, -0.24, ease.inOutQuad(seg(t, 0, CROUCH)));
  else if (t < LIFT) s = lerp(-0.24, 0.26, ease.outQuad(seg(t, CROUCH, LIFT)));
  else if (t < LAND) {
    const k = seg(t, LIFT, LAND), up = seg(t, LIFT, APEX), down = seg(t, APEX, LAND);
    // 오를 때 늘어났다가 꼭대기에서 둥글어지고, 떨어질 때 다시 늘어난다
    s = t < APEX ? lerp(0.26, 0.02, ease.outQuad(up)) : lerp(0.02, 0.16, ease.inQuad(down));
    by = -JUMP * (t < APEX ? ease.outQuad(up) : 1 - ease.inQuad(down));
    if (k >= 1) by = 0;
  } else if (t < SETTLE) {
    const k = seg(t, LAND, SETTLE);
    s = lerp(-0.32 * Math.exp(-k * 4.2) * Math.cos(k * 13), I.s, ease.inQuad(k));
  } else s = I.s;
  by = Math.round(by);
  return { s, by, lean, round: 0.1, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s) };
}

// 높이 v(0 바닥 .. 1 꼭대기)에서 몸 너비의 절반: 둥근 발 위의 돔, 모서리는 둥글게
function halfW(v, P) {
  if (v < 0 || v > 1) return -1;
  const { W, H, round } = P;
  if (v >= VC) {
    const q = (v - VC) / (1 - VC);
    return (W / 2) * Math.sqrt(1 - q * q);
  }
  const q = (VC - v) / VC, hb = v * H, rc = 3;
  let hw = (W / 2) * Math.sqrt(Math.max(0, 1 - round * q * q));
  if (hb < rc) hw -= rc - Math.sqrt(rc * rc - (rc - hb) ** 2);
  return hw;
}
const inside = (P, x, y) => {
  const v = (P.by - 1 - y) / P.H, hw = halfW(v, P);
  return hw >= 0 && Math.abs(x - P.lean * v * P.H) <= hw;
};

// 젤리 음영: 어두운 돔, 바닥 쪽에 고인 빛, 그림자 초승달, 왼쪽 위 윤곽을 따라가는 광택 줄과 그 아래 반사점
function body(g, C, P) {
  const yb = P.by - 1, half = P.W / 2 + 3;
  const cx = P.lean * 0.45 * P.H, cy = yb - P.H * 0.5, lx = cx - P.W * 0.24, ly = cy - P.H * 0.36;
  // 밝은 면은 왼쪽 위 광원 둘레의 타원이다. critters/slime처럼 몸 모양을 줄여 쓰면 큰 몸에서는 아래가 평평한
  // 띠가 얼굴을 가로지른다
  const lit = (x, y, k) => ((x - lx) / (P.W * 0.5 * k)) ** 2 + ((y - ly) / (P.H * 0.62 * k)) ** 2 <= 1 && inside(P, x, y);
  g.clear();
  g.shade(-half, yb - P.H - 1, half, yb, (x, y, o) => {
    if (!inside(P, x, y)) return 0;
    o.t = 1;
    o.a = 0.92;
    let i = lit(x, y, 0.42) ? 5 : lit(x, y, 0.8) ? 4 : 3;
    const v = (yb - y) / P.H;
    // 바닥에 고인 빛: 가운데가 가장 넓고 양 끝은 둥글게 줄인다(몸 너비 전체의 띠는 줄무늬로 보인다)
    const pool = Math.abs(x - P.lean * 0.1 * P.H) < (P.W / 2) * (0.82 - v * 1.2);
    if (v < 0.3 && pool && inside(P, x, y + 1.4)) i = !inside(P, x, y + 2.4) ? 5 : v < 0.2 ? 4 : i;
    if (!inside(P, x + 2, y + 2.4)) (i = 2), (o.a = 1);
    const ang = Math.atan2(y - cy, (x - cx) * (P.H / P.W));
    if (!inside(P, x - 1.6, y - 1.6) && inside(P, x - 0.7, y - 0.7) && ang > -2.75 && ang < -1.55) (i = ang > -2.45 && ang < -1.8 ? 6 : 5), (o.a = 1);
    if (i === 2 && inside(P, x + 1, y + 1.2) && !inside(P, x + 2, y + 2.4) && ang > 0.3 && ang < 1.5) i = 4;
    return C[i];
  });
  const hx = Math.round(cx - P.W * 0.27), hy = Math.round(cy - P.H * 0.14);
  if (inside(P, hx - 1, hy) && inside(P, hx + 1, hy + 1)) g.set(hx, hy, C[6]), g.set(hx, hy + 1, C[5]);
}

// 눈과 입: slime/idle의 뜬 눈과 같다(깜빡임 없음)
function face(g, C, P) {
  const yb = P.by - 1, ev = 0.47, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.16)), xc = Math.round(P.lean * ev * P.H);
  const eh = 4;
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0), top = ey + 2 - eh;
    for (let k = 0; k < eh; k++) g.set(x, top + k, C[0]), g.set(x + 1, top + k, C[0]);
    g.set(x, top, C[6]);
    g.set(x + 1, top + eh - 1, C[2]);
  }
  const my = Math.round(yb - P.H * 0.31);
  g.set(xc, my, C[1]), g.set(xc - 1, my, C[1]);
}

// 웃는 눈(^ ^)과 벌린 입: 꼭대기 앞뒤에서
function happyFace(g, C, P) {
  const yb = P.by - 1, ey = Math.round(yb - P.H * 0.5), ex = Math.max(3, Math.round(P.W * 0.17));
  for (const side of [-1, 1]) {
    const x = side * ex - (side > 0 ? 1 : 0);
    g.set(x - 1, ey + 1, C[0]), g.set(x, ey, C[0]), g.set(x + 1, ey, C[0]), g.set(x + 2, ey + 1, C[0]);
  }
  const my = Math.round(yb - P.H * 0.3);
  g.set(-2, my, C[0]), g.set(1, my, C[0]);
  for (let x = -1; x <= 0; x++) g.set(x, my + 1, C[0]), g.set(x, my, C[1]);
}

// ---- 반짝임(sparkle.js의 star와 같고, 캔버스에 들어가게 조금 작다). 터지는 자리는 꼭대기에서의 머리 위
const N = 8;
function star(i, t, seed, t0) {
  const life = 0.4 + 0.12 * rand(seed, i, 1), u = (t - t0) / life;
  if (u < 0 || u >= 1) return null;
  const an = -Math.PI / 2 + ((i + 0.5) / N - 0.5) * TAU * 0.68 + (rand(seed, i, 2) - 0.5) * 0.3;
  const R = (i % 2 ? 13 : 19) + 4 * rand(seed, i, 3), r = R * ease.outCubic(Math.min(1, u * 2.4));
  const x = Math.cos(an) * r, y = Math.sin(an) * r * 0.85 + 4 * u * u;
  const tw = 0.55 + 0.45 * Math.cos(u * TAU * 2 + rand(seed, i, 4) * 2);
  const arm = (i % 2 ? 2.8 : 4.2) * (1 - u * 0.75) * tw * Math.min(1, u * 8);
  return { x, y, arm, u };
}
function burst(p, t, seed, bx, by) {
  const t0 = APEX - 0.03, dt = t - t0;
  if (dt < 0) return;
  if (dt < 0.09) {
    const k = dt < 0.03 ? 0.5 + 0.5 * (dt / 0.03) : 1 - seg(dt, 0.03, 0.09);
    flare(p, bx, by, 13 * k, k, [GOLD[0], GOLD[1], GOLD[2], GOLD[3]]);
    p.glow(bx, by, 26, GOLD[2], 0.85 * k);
    p.glow(bx, by, 9, GOLD[3], 0.6 * k);
  }
  for (let i = 0; i < N; i++) {
    const s = star(i, t, seed, t0 + 0.02);
    if (!s) continue;
    const n = Math.round(s.arm), x = bx + s.x, y = by + s.y;
    if (n >= 1) sparkle(p, x, y, n, i % 3 ? GOLD[1] : GOLD[2], GOLD[0], 0.45 * (1 - s.u));
    else p.dot(x, y, GOLD[1], (1 - s.u) * 1.6);
  }
  for (let j = 0; j < 14; j++) {
    const s0 = t0 + 0.04 + 0.08 * rand(seed, j, 5), life = 0.3 + 0.2 * rand(seed, j, 6), u = (t - s0) / life;
    if (u < 0 || u >= 1 || Math.floor(t * 30 + j) % 3 === 0) continue;
    const an = -Math.PI / 2 + (rand(seed, j, 7) - 0.5) * TAU * 0.75, r = (8 + 14 * rand(seed, j, 8)) * ease.outQuad(Math.min(1, u * 1.5));
    const x = bx + Math.cos(an) * r, y = by + Math.sin(an) * r * 0.7 + 8 * u * u;
    p.dot(x, y, j % 2 ? GOLD[2] : GOLD[1], (1 - u) * 1.5);
    p.glow(x, y, 4, GOLD[2], 0.25 * (1 - u));
  }
  if (dt < 0.45) p.glow(bx, by, 26, GOLD[1], 0.22 * (1 - seg(dt, 0.03, 0.45)));
}

// 도약할 때 웅덩이에서 튀는 물방울: 위로 튀었다 떨어진다
function splash(p, C, t, seed) {
  for (let i = 0; i < 6; i++) {
    const t0 = CROUCH + 0.02 + 0.03 * rand(seed, i, 11), u = (t - t0) / 0.32;
    if (u < 0 || u >= 1) continue;
    const side = i % 2 ? 1 : -1, vx = side * (14 + 18 * rand(seed, i, 12)), vy = -(40 + 30 * rand(seed, i, 13)), tt = u * 0.32;
    const x = side * (6 + 6 * rand(seed, i, 14)) + vx * tt, y = -2 + vy * tt + 260 * tt * tt;
    if (y > 0) continue;
    p.dot(x, y, i % 3 ? C[5] : C[6], 1.2 - u * 0.6);
    if (u < 0.5) p.dot(x - Math.sign(vx), y + 1, C[4], 1 - u);
  }
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1, tau = t - T;
  const g = GRID;
  body(g, C, P);
  if (t > LIFT && t < LAND + 0.08) happyFace(g, C, P);
  else face(g, C, P);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);

  splash(p, C, t, o.seed);
  burst(p, t, o.seed, 0, -JUMP - H0 - 4);

  // 웅덩이에서 피어오르는 포자(idle과 같고, 시간은 τ)
  cycle(tau, D, 4, o.seed * 13 + 1, (r) => r.range(1.4, 2.1), (ag, L, r, i) => {
    const side = i % 2 ? 1 : -1, k = ag / L;
    const x = side * (P.W / 2 + r.range(2, 7) + r.range(2, 5) * ag) + Math.sin(ag * 1.8 + i * 1.7) * 1.5, y = -2 - r.range(6, 11) * ag - 2.5 * ag * ag;
    if (inside(P, x, y) || inside(P, x + 1, y)) return;
    const a = Math.min(1, k * 4) * Math.min(1, (1 - k) * 2.5), tw = 0.6 + 0.4 * Math.sin(ag * 6 + i * 2.3), big = r.chance(0.3);
    p.dot(x, y, tw > 0.8 ? C[6] : C[5], a);
    if (big) p.dot(x + 1, y, C[5], a), p.dot(x, y + 1, C[4], a);
    p.glow(x, y, big ? 7 : 5, C[5], (big ? 0.36 : 0.26) * a * tw);
  });
  // 빛(idle과 같다): 몸을 따라 올라가고, 웅덩이 빛은 바닥에 남는다
  const cx = P.lean * P.H * 0.4, cy = yb - P.H * 0.45, br = 0.92 + 0.08 * Math.sin((tau / D) * TAU);
  p.glow(cx * 0.5, -13 + P.by * 0.6, 38, C[3], 0.2 * br);
  p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.14 * br);
  p.glow(cx, cy + 3, 12, C[5], 0.12);
  p.glow(0, -2, puddleR(P) * 1.3 + 5, C[4], 0.16);
}

const puddleR = (P) => P.W / 2 + 7;

export function drawBack(p, t0, o) {
  // 웅덩이는 idle 시간 τ로 그리고, 크기는 몸이 바닥에 있을 때만 따라간다(뛰어오르면 idle 크기로 남는다)
  const t = t0 - T, Q = pose(t0), P = Q.by < 0 ? { ...Q, W: W0 / Math.sqrt(1 + idlePose(0).s) } : Q, C = fit(o.palette, 7);
  // 웅덩이: 낮은 젤리 돔. 윗면에 빛이 미끄러지고, 바닥과 닿는 곳은 어둡다
  const R = puddleR(P), hp = Math.min(2.4, 0.9 + R * 0.06);
  for (let x = Math.floor(-R); x <= Math.ceil(R); x++) {
    const d = Math.abs(x + 0.5) / R;
    if (d > 1) continue;
    const top = -1 - Math.round(Math.sqrt(1 - d * d) * hp);
    for (let y = top; y <= 0; y++) {
      let c = y === top ? C[5] : y === 0 ? C[2] : C[4];
      if (d > 0.88) c = y === top ? C[4] : C[3];
      if (y === top && d < 0.88) {
        const n = lnoise(t, D, 3, x * 0.18, 3) + lnoise(t, D, 2, x * 0.07, 4) * 0.6;
        if (n > 0.55) c = C[6];
      } else if (y === top + 1 && d < 0.8 && lnoise(t, D, 2, x * 0.12, 5) > 0.3) c = C[5];
      p.px(x, y, c);
    }
    if (d > 0.96) p.px(x, top - 1, C[1]);
  }
  // 웅덩이 가장자리에서 거품이 부풀었다 터진다(몸 밑은 건너뛴다)
  cycle(t, D, 2, o.seed * 17 + 3, (r) => r.range(0.7, 1.0), (ag, L, r) => {
    const side = r.chance(0.5) ? 1 : -1, x = side * r.range(P.W / 2 + 0.5, R - 1), k = ag / L, rb = r.range(1.2, 1.8) * (0.3 + 0.7 * ease.outCubic(Math.min(1, k * 1.25)));
    const sy = -1 - Math.round(Math.sqrt(Math.max(0, 1 - (x / R) ** 2)) * hp);
    if (k < 0.8) {
      for (let y = Math.floor(sy - rb); y <= sy; y++)
        for (let xx = Math.floor(x - rb - 1); xx <= Math.ceil(x + rb + 1); xx++) {
          const dx = xx + 0.5 - x, dy = y + 0.5 - sy, dd = Math.hypot(dx, dy);
          if (dd > rb + 0.5) continue;
          if (dd > rb - 0.7) p.px(xx, y, dx < 0 && dy < -rb * 0.3 ? C[6] : C[4]);
        }
      p.glow(x, sy - rb * 0.5, rb * 2 + 3, C[5], 0.18);
    } else {
      const q = (k - 0.8) / 0.2;
      for (const [dx, dy] of [[1, 0], [-1, 0], [0, -1]]) p.dot(x + dx * (2 + 2 * q), sy + dy * (2 + 2 * q), C[6], 1.2 - q);
    }
  });
}
