// slime/idle-hop — 연출: 몸을 낮췄다가 제자리에서 통 튀어 오르고, 착지할 때 납작해졌다 돌아온다. 30fps 한 번(계획 3 Task 3).
//
// pixelfx src/fx/critters/slime.js(MIT, Copyright (c) 2026 Patch)의 깡충 뛰기(웅크림 → 늘어남 → 공중에서 둥글어짐 →
// 철퍽 → 출렁임), 튀는 물방울, 바닥에서 떨어지는 끈적이 줄을 가져와 고쳤다. 몸·얼굴·웅덩이·포자는 art/fx/pets/slime/idle.js와
// 같은 코드다. 웅덩이(빛이 미끄러지는 젖은 면, 부풀었다 터지는 거품)는 Sprite Fusion의 poison puddle
// (https://www.spritefusion.com/pixel-art-vfx/poison, MIT License, Copyright (c) 2026 Hugo Duprez)을 각색한 것이다.
//
// 끝(t = duration) 프레임은 idle 첫 프레임(t = 0)과 같은 그림이다: 숨쉬기·웅덩이 빛·포자는 idle 시간 wrap(t - D, 2.5)를
// 따라가고, 뛰기로 더한 것(납작함, 기울기, 물방울, 착지 빛)은 끝 0.3초 동안 0으로 줄어든다. 그래서 이 상태 다음에 idle을
// 처음부터 틀면 이음매가 없다. pixelfx check.mjs는 "one-shot은 비어서 끝난다"고 알려 주지만, 이 상태는 펫이 사라지지 않고
// idle로 이어지는 것이라 일부러 그린다.
//
// 몸 색은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다(계획 3 Global Constraints).
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-slime/에 복사해 굽는다. import는 그 자리 기준이다.
import { fit, seg, ease, lerp, cycle, wrap, smooth, clamp, rng, sparkle, TAU } from "../../core/index.js";
import { Grid, lnoise, curve, spring, toss } from "../critters/_lib.js";

export const meta = {
  name: "Slime idle hop",
  desc: "The slime sinks down, springs straight up out of its puddle, rounds out in the air and splats back down flinging droplets, then wobbles back into its idle pose.",
  tags: ["busypets", "slime", "hop", "one-shot"],
  size: [96, 80],
  origin: [48, 72],
  duration: 1.5,
  loop: false,
  fps: 30,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], hop: 16, seed: 1 },
  anchors: { head: [0, -31] },
};

const D = meta.duration, DI = 2.5; // DI = idle 반복 길이
const T_SQ = 0.12, T_UP = 0.4, T_LIFT = 0.47, T_LAND = 0.9, SNAP = 0.54, SETTLE = 0.32;
const W0 = 34, H0 = 26, VC = 0.4, G = 900, NDROP = 8;
const GRID = new Grid(-34, -70, 68, 72);

const isEnd = (t) => t >= D - 1e-6;
/** 이 프레임의 idle 시간: 끝에서 0이 된다. */
const idleT = (t) => (isEnd(t) ? 0 : wrap(t - D, DI));
/** 뛰기로 더한 것을 끝으로 갈수록 0으로 줄이는 값(끝에서 정확히 0). */
const settle = (t) => (isEnd(t) ? 0 : 1 - smooth(D - SETTLE, D, t));

// idle.js의 숨쉬기
function breath(ti) {
  const ph = (ti / DI) * TAU;
  return { s: 0.055 * Math.sin(ph) + 0.012 * Math.sin(ph * 2 + 0.6), lean: 0.035 * Math.sin(ph + 1.1) };
}

// s > 0 길쭉, s < 0 납작. q는 공중에서 0..1(아니면 -1), age는 착지 뒤 시간(아니면 -1)
function pose(t, hop) {
  const b = breath(idleT(t));
  let s = 0, by = 0, lean = 0, round = 0.1, q = -1, age = -1;
  if (t >= T_LIFT && t < T_LAND) {
    q = (t - T_LIFT) / (T_LAND - T_LIFT);
    by = -hop * 4 * q * (1 - q);
    s = curve(q, [[0, 0.34], [0.4, 0.02], [0.55, -0.05], [0.85, 0.08], [1, 0.16]]);
    round = 0.1 + 0.8 * smooth(0, 0.16, q) * (1 - smooth(0.86, 1, q));
  } else if (t >= T_UP && t < T_LIFT) s = lerp(-0.3, 0.34, ease.outCubic(seg(t, T_UP, T_LIFT)));
  else if (t >= T_SQ && t < T_UP) {
    const u = seg(t, T_SQ, T_UP);
    s = -0.3 * ease.inOutSine(u) + 0.02 * Math.sin(t * TAU * 16) * smooth(0.55, 1, u);
  } else if (t >= T_LAND) {
    // 철퍽: 잠깐 납작하게 버틴 뒤 출렁이며 idle 모양으로 돌아온다
    age = t - T_LAND;
    const k = settle(t);
    s = (age < 0.05 ? -0.46 : -0.46 * spring(age - 0.05, 2.3, 4.2)) * k;
    lean = 0.08 * Math.exp(-age * 4) * Math.sin(age * TAU * 1.9) * k;
  }
  s += b.s;
  lean += b.lean;
  return { s, by, lean, round, q, age, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s), Wr: W0 / Math.sqrt(1 + b.s) };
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
  return hw >= 0 && Math.abs(x - P.lean * v * P.H) <= hw;
};

// 젤리 음영(idle.js와 같다)
function body(g, C, P) {
  const yb = P.by - 1, half = P.W / 2 + 3;
  const cx = P.lean * 0.45 * P.H, cy = yb - P.H * 0.5, lx = cx - P.W * 0.24, ly = cy - P.H * 0.36;
  const lit = (x, y, k) => ((x - lx) / (P.W * 0.5 * k)) ** 2 + ((y - ly) / (P.H * 0.62 * k)) ** 2 <= 1 && inside(P, x, y);
  g.clear();
  g.shade(-half, yb - P.H - 1, half, yb, (x, y, o) => {
    if (!inside(P, x, y)) return 0;
    o.t = 1;
    o.a = 0.92;
    let i = lit(x, y, 0.42) ? 5 : lit(x, y, 0.8) ? 4 : 3;
    const v = (yb - y) / P.H;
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

// 눈: 웅크릴 때 가늘게, 공중에서 크게 뜨고 위를 본다, 철퍽 순간 질끈 감는다. 출렁임이 끝나면 idle 눈
function face(g, C, P, t) {
  const yb = P.by - 1, ev = 0.47, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.16)), xc = Math.round(P.lean * ev * P.H);
  const air = P.q >= 0, shut = P.age >= 0 && P.age < 0.16;
  const wind = t >= T_SQ && t < T_LIFT ? seg(t, T_SQ, T_UP) : 0;
  const look = air && P.q < 0.5 ? -1 : 0;
  const eh = t >= T_SQ && t < T_LAND ? clamp(Math.round(4 * (1 + P.s * 0.8) - wind * 2 + (air && P.q < 0.6 ? 1 : 0)), 1, 5) : 4;
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0);
    if (shut) {
      // > < 모양으로 질끈
      const a = side < 0 ? 0 : 1, b = 1 - a;
      g.set(x + a, ey - 1, C[0]); g.set(x + b, ey, C[0]); g.set(x + a, ey + 1, C[0]);
      continue;
    }
    const top = ey + 2 - eh + look;
    for (let k = 0; k < eh; k++) g.set(x, top + k, C[0]), g.set(x + 1, top + k, C[0]);
    g.set(x, top, C[6]);
    if (eh >= 4) g.set(x + 1, top + eh - 1, C[2]);
  }
  const my = Math.round(yb - P.H * 0.31);
  // 공중에서 "오!" 하고 입을 벌린다
  if (air && P.q < 0.75) g.set(xc, my, C[0]), g.set(xc - 1, my, C[0]), g.set(xc, my + 1, C[1]), g.set(xc - 1, my + 1, C[1]);
  else if (!shut) g.set(xc, my, C[1]), g.set(xc - 1, my, C[1]);
}

// 철퍽 때 튀는 물방울: 포물선으로 날아가 떨어지고, 작게 퍼졌다가 몸 쪽으로 기어 돌아온다. 끝 전에 모두 돌아온다
function droplet(i, o, age) {
  const side = i % 2 ? 1 : -1, r = rng(o.seed, i, 7), a = -Math.PI / 2 + side * r.range(0.5, 1.05), sp = r.range(120, 165), size = r.chance(0.3) ? 1 : 2;
  // 납작해진 몸의 윗면에서 떨어져 나간다
  const x0 = side * r.range(5, 17), y0 = -9 - r.range(0, 2);
  const f = toss(x0, y0, Math.cos(a) * sp * 0.8, Math.sin(a) * sp, age, G, -1);
  f.size = size;
  if (f.landed) {
    const home = Math.sign(f.lx || 1) * (W0 / 2 - 2), left = D - SETTLE * 0.3 - T_LAND - f.at - 0.1;
    const dur = clamp(Math.min(0.24, 0.12 + Math.abs(f.lx - home) / 90), 0.05, Math.max(0.05, left)), u = seg(age - f.at - 0.1, 0, dur);
    f.x = lerp(f.lx, home, ease.inOutSine(u));
    f.k = 1 - u;
    f.gone = u >= 1;
    f.splat = clamp(1 - (age - f.at) / 0.1);
  }
  return f;
}

// Grid.draw와 같지만, 반투명 몸 칸 아래에 이미 그린 것(웅덩이, 물방울)이 있으면 불투명하게 덮는다.
// 반투명으로 섞으면 color 층에 팔레트 밖 색이 생긴다(palette_purity)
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

const puddleR = (t, P) => P.Wr / 2 + 7 + (P.age >= 0 ? 8 * Math.exp(-P.age * 6) * (1 - Math.exp(-P.age * 40)) * settle(t) : 0);

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t, o.hop), yb = P.by - 1, ti = idleT(t);
  const g = GRID;
  body(g, C, P);
  face(g, C, P, t);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  putGrid(p, g);

  // 날아가는 물방울
  if (P.age >= 0)
    for (let i = 0; i < NDROP; i++) {
      const f = droplet(i, o, P.age);
      if (f.landed || (P.age < 0.03 && inside(P, f.x, f.y))) continue;
      // 둥근 방울: 빠를 때만 뒤로 한 칸 꼬리
      const sv = Math.hypot(f.vx, f.vy) || 1, x = Math.round(f.x), y = Math.round(f.y);
      if (sv > 110) p.px(Math.round(f.x - (f.vx / sv) * 2), Math.round(f.y - (f.vy / sv) * 2), C[3]);
      // 밝은 배경에서도 보이게 아랫면에 어두운 테두리
      if (f.size >= 2) p.px(x + 1, y, C[4]), p.px(x, y + 1, C[3]), p.px(x + 1, y + 1, C[2]), p.px(x, y + 2, C[1]), p.px(x + 1, y + 2, C[1]);
      else p.px(x, y + 1, C[1]);
      p.px(x, y, f.size >= 2 ? C[6] : C[5]);
      p.glow(f.x, f.y, 5 + f.size, C[4], 0.3);
    }
  // 꼭대기에서 반짝
  if (P.q > 0.38 && P.q < 0.66) {
    const k = Math.sin(Math.PI * seg(P.q, 0.38, 0.66));
    sparkle(p, P.lean * 0.8 * P.H - P.W * 0.21, yb - P.H * 0.8, 1 + 2.5 * k, C[6], C[5], 0.5 * k);
  }
  // 웅덩이에서 피어오르는 포자(idle.js와 같다, idle 시간으로)
  cycle(ti, DI, 4, o.seed * 13 + 1, (r) => r.range(1.4, 2.1), (ag, L, r, i) => {
    const side = i % 2 ? 1 : -1, k = ag / L;
    const x = side * (P.Wr / 2 + r.range(2, 7) + r.range(2, 5) * ag) + Math.sin(ag * 1.8 + i * 1.7) * 1.5, y = -2 - r.range(6, 11) * ag - 2.5 * ag * ag;
    if (inside(P, x, y) || inside(P, x + 1, y)) return;
    const a = Math.min(1, k * 4) * Math.min(1, (1 - k) * 2.5), tw = 0.6 + 0.4 * Math.sin(ag * 6 + i * 2.3), big = r.chance(0.3);
    p.dot(x, y, tw > 0.8 ? C[6] : C[5], a);
    if (big) p.dot(x + 1, y, C[5], a), p.dot(x, y + 1, C[4], a);
    p.glow(x, y, big ? 7 : 5, C[5], (big ? 0.36 : 0.26) * a * tw);
  });
  // 빛(idle.js와 같다). 공중에서는 바닥 빛이 조금 옅어지고, 철퍽 순간 번쩍인다
  const cx = P.lean * P.H * 0.4, cy = yb - P.H * 0.45, br = 0.92 + 0.08 * Math.sin((ti / DI) * TAU);
  const near = P.q >= 0 ? 1 - 0.35 * Math.sin(Math.PI * P.q) : 1;
  p.glow(cx * 0.5, -13 + P.by * 0.5, 38, C[3], 0.2 * br);
  p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.14 * br);
  p.glow(cx, cy + 3, 12, C[5], 0.12);
  p.glow(0, -2, puddleR(t, P) * 1.3 + 5, C[4], 0.16 * near);
  const flash = P.age >= 0 ? 0.42 * Math.exp(-P.age * 9) * settle(t) : 0;
  if (flash > 0.004) p.glow(0, -9, 26, C[5], flash);
}

export function drawBack(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t, o.hop), ti = idleT(t);
  // 웅덩이(idle.js와 같다). 뛰는 동안 제자리에 남고, 철퍽 때 넓게 튀었다가 돌아온다
  const R = puddleR(t, P), hp = Math.min(2.4, 0.9 + R * 0.06);
  for (let x = Math.floor(-R); x <= Math.ceil(R); x++) {
    const d = Math.abs(x + 0.5) / R;
    if (d > 1) continue;
    const top = -1 - Math.round(Math.sqrt(1 - d * d) * hp);
    for (let y = top; y <= 0; y++) {
      let c = y === top ? C[5] : y === 0 ? C[2] : C[4];
      if (d > 0.88) c = y === top ? C[4] : C[3];
      if (y === top && d < 0.88) {
        const n = lnoise(ti, DI, 3, x * 0.18, 3) + lnoise(ti, DI, 2, x * 0.07, 4) * 0.6;
        if (n > 0.55) c = C[6];
      } else if (y === top + 1 && d < 0.8 && lnoise(ti, DI, 2, x * 0.12, 5) > 0.3) c = C[5];
      p.px(x, y, c);
    }
    if (d > 0.96) p.px(x, top - 1, C[1]);
  }
  // 웅덩이 가장자리 거품(idle.js와 같다, idle 시간으로)
  cycle(ti, DI, 2, o.seed * 17 + 3, (r) => r.range(0.7, 1.0), (ag, L, r) => {
    const side = r.chance(0.5) ? 1 : -1, x = side * r.range(P.Wr / 2 + 0.5, P.Wr / 2 + 6), k = ag / L, rb = r.range(1.2, 1.8) * (0.3 + 0.7 * ease.outCubic(Math.min(1, k * 1.25)));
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
  // 떨어진 물방울: 납작하게 퍼졌다가 젖은 자국을 남기며 몸 쪽으로 기어 온다
  if (P.age >= 0)
    for (let i = 0; i < NDROP; i++) {
      const f = droplet(i, o, P.age);
      if (!f.landed || f.gone) continue;
      const x = Math.round(f.x), w = f.size + (f.splat > 0 ? 1 : 0);
      for (let j = 0; j < w; j++) p.px(x - (w >> 1) + j, -1, j === 0 ? C[5] : C[4]);
      p.px(x, 0, C[3]);
      const dir = Math.sign(f.lx - f.x);
      for (let j = 1; j < Math.min(6, Math.abs(f.lx - f.x)); j++) p.dot(x + dir * j, 0, C[2], 0.7 - j * 0.1);
      p.glow(x, -1, 5, C[4], 0.22 * f.k + 0.08);
    }
  // 뜰 때 바닥에서 끌려 올라가는 끈적이 줄. 끊어지면 방울 하나가 웅덩이로 떨어진다
  if (t >= T_LIFT && t < SNAP) {
    const bot = P.by - 1, u = (t - T_LIFT) / (SNAP - T_LIFT);
    for (let y = Math.floor(bot); y < 0; y++) {
      const m = Math.sin(((y - bot) / -bot) * Math.PI);
      p.px(-1, y, C[4]);
      if (m * u < 0.45) p.px(0, y, C[3]);
    }
  } else if (t >= SNAP && t < SNAP + 0.3) {
    const a2 = t - SNAP, ys = pose(SNAP, o.hop).by - 1, f = toss(-1, ys * 0.45, 0, 0, a2, G * 1.2, -2);
    if (!f.landed) p.px(-1, f.y, C[5]), p.px(-1, f.y - 1, C[3]);
  }
}
