// slime/walk — 연출: 오른쪽으로 깡충깡충 이동하는 한 주기(제자리 기준. 실제 이동은 렌더러가 한다). 24fps 반복(계획 3 Task 3).
//
// 렌더러는 펫을 한 주기에 meta.sheet.stride_px(1배율 px)만큼 고르게 옮긴다. 그래서 이 그림은 그 고른 이동을 빼고
// 그린다: 바닥에 붙어 있는 동안 몸은 프레임 안에서 왼쪽으로 v = stride/주기로 밀려(= 화면에서는 제자리에 서 있고),
// 공중에서 stride만큼 앞으로 날아간다. 바닥에 남은 젖은 자국, 튄 방울, 포자도 화면에 고정되도록 같은 속도로 밀린다.
// 그러면 렌더러가 고른 속도로 옮겨도 발이 미끄러지지 않는다.
//
// 몸·얼굴은 art/fx/pets/slime/idle.js, 깡충 뛰기(웅크림 → 늘어남 → 공중에서 둥글어짐 → 철퍽)는 pixelfx
// src/fx/critters/slime.js(MIT, Copyright (c) 2026 Patch)를 가져와 고쳤다. 젖은 자국은 Sprite Fusion의 poison puddle
// (https://www.spritefusion.com/pixel-art-vfx/poison, MIT License, Copyright (c) 2026 Hugo Duprez)을 각색한 idle 웅덩이를
// 얇게 줄인 것이다.
//
// 몸 색은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다(계획 3 Global Constraints).
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-slime/에 복사해 굽는다. import는 그 자리 기준이다.
import { fit, seg, ease, lerp, cycle, smooth, clamp, rng, TAU } from "../../core/index.js";
import { Grid, lnoise, curve, toss } from "../critters/_lib.js";

const STRIDE = 14; // 한 주기에 앞으로 가는 거리(1배율 px)

export const meta = {
  name: "Slime walk",
  desc: "One hop of the slime travelling right: it lands with a squash on a wet splat, gathers itself and springs forward. Drawn in place for a renderer moving it at a steady speed.",
  tags: ["busypets", "slime", "walk", "hop", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 0.75,
  loop: true,
  fps: 24,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], hop: 10, seed: 1 },
  anchors: { head: [0, -31] },
  sheet: { stride_px: STRIDE },
};

const D = meta.duration, V = STRIDE / D; // 화면에 고정된 것이 프레임 안에서 왼쪽으로 밀리는 속도(px/s)
const U_LIFT = 0.4;
const W0 = 34, H0 = 26, VC = 0.4, G = 900;
const GRID = new Grid(-36, -52, 72, 54);

// u = t / D. 0에서 막 착지했고, U_LIFT에 뜨고, 1에 다음 자리에 내린다
function pose(t, hop) {
  const u = t / D;
  let s, by = 0, round = 0.1, q = -1, X;
  if (u < U_LIFT) {
    // 철퍽 → 출렁 → 다시 웅크림 → 늘어나며 출발
    s = curve(u, [[0, -0.3], [0.08, -0.08], [0.16, 0.06], [0.23, 0], [0.34, -0.2], [0.4, 0.24]]);
    X = 0;
  } else {
    q = (u - U_LIFT) / (1 - U_LIFT);
    by = -hop * 4 * q * (1 - q);
    s = curve(q, [[0, 0.24], [0.4, 0.0], [0.75, -0.02], [1, 0.12]]);
    round = 0.1 + 0.7 * smooth(0, 0.2, q) * (1 - smooth(0.8, 1, q));
    X = STRIDE * q;
  }
  // 앞쪽(오른쪽)으로의 기울기: 내려앉을 때 꼭대기가 앞으로 쏠렸다 돌아오고, 웅크릴 때 뒤로, 뛸 때 앞으로
  const lean = curve(u, [[0, 0.14], [0.1, 0.0], [0.17, -0.03], [0.23, 0], [0.35, -0.08], [0.42, 0.13], [0.6, 0.09], [0.85, 0.02], [1, 0.08]]);
  return { s, by, lean, round, q, u, ox: X - STRIDE * u, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s) };
}

// 높이 v(0 바닥 .. 1 꼭대기)에서 몸 너비의 절반(idle.js와 같다)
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
  return hw >= 0 && Math.abs(x - P.ox - P.lean * v * P.H) <= hw;
};

// 젤리 음영(idle.js와 같고, 몸이 ox만큼 옮겨져 있다)
function body(g, C, P) {
  const yb = P.by - 1, half = P.W / 2 + 3;
  const cx = P.ox + P.lean * 0.45 * P.H, cy = yb - P.H * 0.5, lx = cx - P.W * 0.24, ly = cy - P.H * 0.36;
  const lit = (x, y, k) => ((x - lx) / (P.W * 0.5 * k)) ** 2 + ((y - ly) / (P.H * 0.62 * k)) ** 2 <= 1 && inside(P, x, y);
  g.clear();
  g.shade(P.ox - half, yb - P.H - 1, P.ox + half + P.H * 0.2, yb, (x, y, o) => {
    if (!inside(P, x, y)) return 0;
    o.t = 1;
    o.a = 0.92;
    let i = lit(x, y, 0.42) ? 5 : lit(x, y, 0.8) ? 4 : 3;
    const v = (yb - y) / P.H;
    const pool = Math.abs(x - P.ox - P.lean * 0.1 * P.H) < (P.W / 2) * (0.82 - v * 1.2);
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

// 눈은 가는 쪽(오른쪽)을 본다: 얼굴이 2px 앞으로, 반사점은 오른쪽 위. 내려앉을 때 가늘게, 뛰어오를 때 크게
function face(g, C, P) {
  const yb = P.by - 1, ev = 0.47, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.15));
  const xc = Math.round(P.ox + P.lean * ev * P.H) + 2;
  const eh = clamp(Math.round(4 * (1 + P.s * 0.9) + (P.q >= 0 && P.q < 0.5 ? 1 : 0)), 2, 5);
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0), top = ey + 2 - eh;
    for (let k = 0; k < eh; k++) g.set(x, top + k, C[0]), g.set(x + 1, top + k, C[0]);
    g.set(x + 1, top, C[6]);
    if (eh >= 4) g.set(x, top + eh - 1, C[2]);
  }
  const my = Math.round(yb - P.H * 0.31);
  g.set(xc, my, C[1]), g.set(xc + 1, my, C[1]);
}

// Grid.draw와 같지만, 반투명 몸 칸 아래에 이미 그린 것(자국, 방울)이 있으면 불투명하게 덮는다(palette_purity)
function putGrid(p, g) {
  for (let y = 0; y < g.h; y++)
    for (let x = 0; x < g.w; x++) {
      const i = y * g.w + x, c = g.c[i];
      if (!c) continue;
      const X = g.x0 + x, Y = g.y0 + y;
      if (g.a[i] >= 0.999 || p.get(X, Y)) p.px(X, Y, c);
      else p.blend(X, Y, c, g.a[i]);
    }
}

// 착지 때 튀는 작은 방울(화면에 고정된 자리 기준으로 날아가 떨어져 스며든다)
function fleck(i, o, t) {
  const r = rng(o.seed, i, 9), side = i % 2 ? 1 : -1, a = -Math.PI / 2 + side * r.range(0.5, 1.1), sp = r.range(70, 105);
  const f = toss(side * r.range(8, 13), -3, Math.cos(a) * sp, Math.sin(a) * sp, t, G, -1);
  f.x -= V * t;
  f.size = r.chance(0.5) ? 2 : 1;
  return f;
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t, o.hop), yb = P.by - 1;
  const g = GRID;
  body(g, C, P);
  face(g, C, P);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  putGrid(p, g);

  // 착지 때 튄 방울
  for (let i = 0; i < 4; i++) {
    const f = fleck(i, o, t);
    if (f.landed || (t < 0.03 && inside(P, f.x, f.y))) continue;
    const x = Math.round(f.x), y = Math.round(f.y);
    if (f.size >= 2) p.px(x + 1, y, C[4]), p.px(x, y + 1, C[3]), p.px(x + 1, y + 1, C[1]);
    else p.px(x, y + 1, C[1]);
    p.px(x, y, f.size >= 2 ? C[6] : C[5]);
    p.glow(x, y, 5, C[4], 0.28);
  }
  // 젖은 자국에서 피어오르는 포자(화면에 고정, 프레임 안에서는 왼쪽으로 밀린다)
  cycle(t, D, 3, o.seed * 13 + 1, (r) => r.range(0.9, 1.4), (ag, L, r, i) => {
    const k = ag / L, x = r.range(-14, 6) - V * ag + Math.sin(ag * 2.2 + i * 1.7) * 1.2, y = -2 - r.range(8, 12) * ag - 3 * ag * ag;
    if (inside(P, x, y) || inside(P, x + 1, y)) return;
    const a = Math.min(1, k * 4) * Math.min(1, (1 - k) * 2.5), tw = 0.6 + 0.4 * Math.sin(ag * 6 + i * 2.3);
    p.dot(x, y, tw > 0.8 ? C[6] : C[5], a);
    p.glow(x, y, 5, C[5], 0.26 * a * tw);
  });
  // 빛: 몸이 비쳐 둘레를 물들이고, 바닥 가까이 있을 때 바닥을 비춘다. 착지 순간 살짝 번쩍
  const cx = P.ox + P.lean * P.H * 0.4, cy = yb - P.H * 0.45, near = 1 - 0.4 * (P.q >= 0 ? Math.sin(Math.PI * P.q) : 0);
  p.glow(cx * 0.8, -13 + P.by * 0.6, 36, C[3], 0.2);
  p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.14);
  p.glow(cx, cy + 3, 12, C[5], 0.12);
  p.glow(P.ox, -2, (W0 / 2 + 6) * 1.3, C[4], 0.14 * near);
  const flash = 0.3 * Math.exp(-t * 14);
  if (flash > 0.004) p.glow(P.ox, -8, 24, C[5], flash);
}

export function drawBack(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t, o.hop);
  // 젖은 자국: 착지한 자리(프레임 안에서 x = -V·t)에 생긴 얇은 웅덩이. 몸이 뜬 뒤 가장자리부터 마른다
  const x0 = -V * t, R = (W0 / 2 + 4) * (1 - 0.8 * smooth(0.42, 1, P.u)) + 4 * Math.exp(-t * 18) * (1 - Math.exp(-t * 60));
  const hp = Math.min(1.6, 0.6 + R * 0.05);
  if (R >= 1.5)
    for (let x = Math.floor(x0 - R); x <= Math.ceil(x0 + R); x++) {
      const d = Math.abs(x + 0.5 - x0) / R;
      if (d > 1) continue;
      const top = -1 - Math.round(Math.sqrt(1 - d * d) * hp);
      for (let y = top; y <= 0; y++) {
        let c = y === top ? C[5] : y === 0 ? C[2] : C[4];
        if (d > 0.85) c = y === top ? C[4] : C[3];
        if (y === top && d < 0.85 && lnoise(t, D, 2, (x - x0) * 0.2, 3) > 0.45) c = C[6];
        p.px(x, y, c);
      }
    }
  // 앞으로 뛰어오를 때 자국에서 끌려 올라가는 짧은 끈적이 줄
  if (P.q >= 0 && P.q < 0.12) {
    const bot = P.by - 1, k = P.q / 0.12;
    for (let y = Math.floor(bot); y < -1; y++) {
      const v = (y - bot) / (-1 - bot), x = lerp(P.ox - 2, x0 + 1, v);
      if (v < 1 - k * 0.6) p.px(x, y, C[4]);
    }
  }
  // 떨어진 방울: 납작하게 퍼졌다가 스며든다
  for (let i = 0; i < 4; i++) {
    const f = fleck(i, o, t);
    if (!f.landed) continue;
    const age = t - f.at;
    if (age > 0.2) continue;
    const x = Math.round(f.x), w = f.size + (age < 0.08 ? 1 : 0);
    for (let j = 0; j < w; j++) p.px(x - (w >> 1) + j, -1, j === 0 ? C[5] : C[4]);
    p.px(x, 0, C[3]);
    p.glow(x, -1, 4, C[4], 0.2 * (1 - age / 0.2));
  }
}
