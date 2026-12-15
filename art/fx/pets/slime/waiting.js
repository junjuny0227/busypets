// slime/waiting — 연출: 앞(사용자 쪽)을 보며 살짝 들썩이고, 머리 위 느낌표가 통통 튄다. 12fps 반복(계획 3 Task 6).
// 가장 중요한 알림 상태라 멀리서도 눈에 띄어야 한다: 느낌표가 1초에 한 번 튀고, 내려앉을 때 속이 하얗게 번쩍이고
// 놀람 선이 튀어나오며, 몸은 그 박자에 맞춰 웅크렸다 늘어난다. 커서 쪽으로 걸을 때는 렌더러가 walk와 exclaim을 함께 쓴다.
//
// 몸·웅덩이·포자는 slime/idle(art/fx/pets/slime/idle.js)과 같다. idle은 pixelfx src/fx/critters/slime.js(MIT,
// Copyright (c) 2026 Patch)를 고친 것이고, 웅덩이는 Sprite Fusion의 poison puddle
// (https://www.spritefusion.com/pixel-art-vfx/poison, MIT License, Copyright (c) 2026 Hugo Duprez)을 각색한 것이다.
// 느낌표는 공용 이펙트 exclaim(art/fx/effects/exclaim.js)과 모양·색·박자가 같다(pixelfx src/fx/ui/exclamation.js 각색).
//
// 몸 색은 모두 options.palette(7색)에서, 느낌표 색은 pet.toml prop_colors(#14151b, #d62f45, #ff6b7d, #ffffff, #ffe14d)에서
// 가져온다. 빛은 glow()로 light 버퍼에만 넣는다(계획 3 Global Constraints).
import { fit, seg, ease, lerp, cycle, hex, TAU } from "../../core/index.js";
import { Grid, lnoise } from "../critters/_lib.js";

export const meta = {
  name: "Slime waiting",
  desc: "The slime faces you and bobs in time with a bold red ! that hops above its head, flashing white with surprise ticks on every landing.",
  tags: ["busypets", "slime", "waiting", "alert", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 2,
  loop: true,
  fps: 12,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  anchors: { head: [0, -31] },
};

const D = meta.duration, HOP = 1; // 느낌표 한 번 튀는 주기(초). exclaim과 같다
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-32, -48, 64, 50);
// 느낌표 색: 외곽선, 진한 빨강, 밝은 빨강, 흰색, 놀람 선(prop_colors)
const BANG = ["#14151b", "#d62f45", "#ff6b7d", "#ffffff", "#ffe14d"].map(hex);

// 들썩임: 느낌표가 튀기 직전에 함께 웅크렸다가(s < 0) 솟을 때 늘어나고(s > 0), 내려앉을 때 한 번 더 눌린다
function pose(t) {
  const u = ((t % HOP) + HOP) % HOP;
  let s;
  if (u < 0.12) s = -0.1 * ease.inOutQuad(seg(u, 0, 0.12));
  else if (u < 0.4) s = lerp(-0.1, 0.12, ease.outCubic(seg(u, 0.12, 0.4)));
  else if (u < 0.62) s = lerp(0.12, 0, ease.inOutQuad(seg(u, 0.4, 0.62)));
  else s = -0.09 * Math.exp(-seg(u, 0.62, 1) * 6) * Math.cos(seg(u, 0.62, 1) * 9);
  return { s, by: 0, lean: 0, round: 0.1, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s) };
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

// 눈: 앞을 보고 동그랗게 크게 뜬다(idle의 2×4보다 큰 3×5, 왼쪽 위에 큰 빛 점). 입은 놀라 동그랗게 벌린다
function face(g, C, P) {
  const yb = P.by - 1, ey = Math.round(yb - P.H * 0.5), ex = Math.max(4, Math.round(P.W * 0.18));
  for (const side of [-1, 1]) {
    const x0 = side * ex - 1, top = ey - 3;
    for (let dy = 0; dy < 5; dy++)
      for (let dx = 0; dx < 3; dx++) if (!((dy === 0 || dy === 4) && dx !== 1)) g.set(x0 + dx, top + dy, C[0]);
    g.set(x0, top + 1, C[6]), g.set(x0 + 1, top + 1, C[6]), g.set(x0, top + 2, C[5]);
    g.set(x0 + 2, top + 3, C[2]);
  }
  const my = Math.round(yb - P.H * 0.25);
  g.set(0, my, C[1]), g.set(-1, my, C[1]), g.set(0, my - 1, C[0]), g.set(-1, my - 1, C[0]);
}

// ---- 느낌표(exclaim.js의 bangPose·bang·ticks와 같다)
function bangPose(t) {
  const u = ((t % HOP) + HOP) % HOP;
  let y = 0, sx = 1, sy = 1;
  if (u < 0.12) {
    const k = ease.inOutQuad(seg(u, 0, 0.12));
    (sx = 1 + 0.18 * k), (sy = 1 - 0.18 * k);
  } else if (u < 0.62) {
    const k = seg(u, 0.12, 0.62), h = 4 * k * (1 - k);
    y = -7 * h;
    const up = k < 0.5 ? 1 - k * 2 : 0, down = k >= 0.5 ? (k - 0.5) * 2 : 0;
    (sx = 1 - 0.22 * up - 0.12 * down), (sy = 1 + 0.32 * up + 0.2 * down);
  } else {
    const k = seg(u, 0.62, 1), sq = Math.exp(-k * 7) * Math.cos(k * 11);
    (sx = 1 + 0.3 * sq), (sy = 1 - 0.3 * sq);
  }
  const tk = u >= 0.62 && u < 0.9 ? seg(u, 0.62, 0.9) : -1;
  return { y, sx, sy, tick: tk, flash: u >= 0.62 && u < 0.7 };
}
function bang(p, C, x, y, sx, sy, flash) {
  const hw = (V) => 1.85 + (-V - 6.5) * 0.09;
  const inBar = (U, V) => V > -19 && V < -7.2 && Math.abs(U) < hw(V);
  const inDot = (U, V) => (U / 2.05) ** 4 + ((V + 2.3) / 2.05) ** 4 < 1; // 모서리가 둥근 네모 점
  const inside = (U, V) => inBar(U, V) || inDot(U, V);
  p.shade(x - 10, y - 27, x + 10, y + 4, (px, py) => {
    const u = (px - x) / sx, v = (py - y) / sy, ex = 1 / sx, ey = 1 / sy;
    if (!inside(u, v)) {
      if (inside(u - ex, v) || inside(u + ex, v) || inside(u, v - ey) || inside(u, v + ey)) return C[0];
      // 외곽선 밖 흰 테두리 1px(스티커처럼): 어두운 배경과 빨강·분홍 몸 위에서도 느낌표가 떨어져 보인다.
      // 밝은 배경에서는 안쪽의 어두운 외곽선이 보인다(계획 3 Task 8)
      const ring = [[2, 0], [-2, 0], [0, 2], [0, -2], [1, 1], [1, -1], [-1, 1], [-1, -1]];
      return ring.some(([a, b]) => inside(u + a * ex, v + b * ey)) ? C[3] : undefined;
    }
    // 착지 순간에는 속이 하얗게 번쩍인다(외곽선은 그대로라 밝은 배경에서도 보인다)
    if (inDot(u, v)) return flash ? (u < 0.6 ? C[3] : C[2]) : Math.hypot(u + 0.9, v + 3.1) < 0.9 ? C[3] : u < 0.3 ? C[2] : C[1];
    const q = (u + hw(v)) / (2 * hw(v));
    if (flash) return q < 0.7 ? C[3] : C[2];
    if (q < 0.34) return v < -14.5 ? C[3] : C[2];
    return C[1];
  });
}

/** 놀람 선: 착지할 때 느낌표 양옆 위로 세 줄씩 튀어나왔다가 짧아진다. */
function ticks(p, c, cx, cy, k) {
  if (k < 0) return;
  const len = 3.2 * Math.sin(Math.PI * Math.min(1, k * 1.25)), r0 = 9 + 3 * ease.outCubic(k);
  if (len < 0.9) return;
  for (const s of [-1, 1])
    for (let i = 0; i < 3; i++) {
      const an = -Math.PI / 2 + s * (0.62 + i * 0.5), L = len * (i === 1 ? 1 : 0.7);
      const ca = Math.cos(an), sa = Math.sin(an);
      p.line(cx + ca * r0, cy + sa * r0 * 0.9, cx + ca * (r0 + L), cy + sa * (r0 + L) * 0.9, c);
    }
}


export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1;
  const g = GRID;
  body(g, C, P);
  face(g, C, P);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);

  // 느낌표: head 자리(meta.anchors.head) 바로 위에서 튄다. 몸이 늘어나면 같이 올라간다
  const B = bangPose(t), top = yb - P.H, fy = Math.min(meta.anchors.head[1], top - 4) - 3 + B.y;
  ticks(p, BANG[4], 0, fy - 9, B.tick);
  bang(p, BANG, 0, fy, B.sx, B.sy, B.flash);
  const pulse = B.tick >= 0 ? 1 - B.tick : 0;
  p.glow(0, fy - 9, 16, BANG[1], 0.45 + 0.3 * pulse);
  p.glow(0, fy - 9, 6, BANG[2], 0.28 + 0.2 * pulse);

  // 웅덩이에서 피어오르는 포자(idle과 같다)
  cycle(t, D, 4, o.seed * 13 + 1, (r) => r.range(1.4, 2.1), (ag, L, r, i) => {
    const side = i % 2 ? 1 : -1, k = ag / L;
    const x = side * (P.W / 2 + r.range(2, 7) + r.range(2, 5) * ag) + Math.sin(ag * 1.8 + i * 1.7) * 1.5, y = -2 - r.range(6, 11) * ag - 2.5 * ag * ag;
    if (inside(P, x, y) || inside(P, x + 1, y)) return;
    const a = Math.min(1, k * 4) * Math.min(1, (1 - k) * 2.5), tw = 0.6 + 0.4 * Math.sin(ag * 6 + i * 2.3), big = r.chance(0.3);
    p.dot(x, y, tw > 0.8 ? C[6] : C[5], a);
    if (big) p.dot(x + 1, y, C[5], a), p.dot(x, y + 1, C[4], a);
    p.glow(x, y, big ? 7 : 5, C[5], (big ? 0.36 : 0.26) * a * tw);
  });
  // 빛: 몸이 비쳐 둘레를 물들이고, 느낌표가 내려앉을 때 함께 조금 밝아진다
  const cx = 0, cy = yb - P.H * 0.45, br = 0.95 + 0.15 * pulse;
  p.glow(cx, -13, 38, C[3], 0.2 * br);
  p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.14 * br);
  p.glow(cx, cy + 3, 12, C[5], 0.12);
  p.glow(0, -2, puddleR(P) * 1.3 + 5, C[4], 0.16);
}

const puddleR = (P) => P.W / 2 + 7;

export function drawBack(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t);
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
