// 두 발 펫이 같이 쓰는 상태 연출. 상태 파일(<pet>/<state>.js)이 makeState로 meta·draw를 만든다.
// 길이·fps·반복은 슬라임 상태(art/fx/pets/slime/*.js, 계획 3 Task 3–7 표)와 같다. 몸은 <pet>/_body.js가 그린다.
// _body.js: PINCH(선택. held에서 집힌 정수리 색. 털색이 고정인 펫만), NAME, CREST(설명에 쓰는 머리 장식 이름), PAL0, layout, drawBody, 그리고 선택으로
// TWEAK = { <state>: { pose(P, t) → P, front(p, t, C, A) } }(그 펫만의 연출. front는 공용 연출 위에 더 그린다).
// 소품(노트북, 망치, 구름, 지휘봉)은 커밋 5b70010의 _states.js에서, 느낌표·별 고리·화난 표시는 pixelfx
// src/fx/ui/exclamation.js, src/fx/status/{stunned,rage}.js 각색(MIT, Copyright (c) 2026 Patch)에서 가져왔다.
import { fit, seg, ease, lerp, hex, rand, sparkle, TAU } from "../../core/index.js";
import { icon, bitmap } from "../status/_lib.js";
import { Grid } from "../critters/_lib.js";
import { bigGrid, topOf, K0, K1, K2, K3, K4, K5, WHITE, SCREEN, RED, PINK } from "./_rig.js";
import * as body from "./_body.js";

const W_D = hex("#4a2c1a"), W_M = hex("#7a4a2a"), W_L = hex("#b07a44");
const F_R = hex("#ff7a1f"), F_O = hex("#ffb42e"), F_Y = hex("#ffe14d"), SOOT = hex("#2a2420"), BOLT = hex("#3b7bd4");
const clamp01 = (x) => Math.max(0, Math.min(1, x));
const sm = (x) => {
  const u = clamp01(x);
  return u * u * (3 - 2 * u);
};

const HOP = 1;
const BANG = ["#14151b", "#d62f45", "#ff6b7d", "#ffffff", "#ffe14d"].map(hex);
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
  return { y, sx, sy, tick: tk, flash: u >= 0.62 && u < 0.7, u };
}
function bang(p, C, x, y, sx, sy, flash) {
  const hw = (V) => 1.85 + (-V - 6.5) * 0.09;
  const inBar = (U, V) => V > -19 && V < -7.2 && Math.abs(U) < hw(V);
  const inDot = (U, V) => (U / 2.05) ** 4 + ((V + 2.3) / 2.05) ** 4 < 1;
  const inside = (U, V) => inBar(U, V) || inDot(U, V);
  p.shade(x - 10, y - 27, x + 10, y + 4, (px, py) => {
    const u = (px - x) / sx, v = (py - y) / sy, ex = 1 / sx, ey = 1 / sy;
    if (!inside(u, v)) {
      if (inside(u - ex, v) || inside(u + ex, v) || inside(u, v - ey) || inside(u, v + ey)) return C[0];
      const ring = [[2, 0], [-2, 0], [0, 2], [0, -2], [1, 1], [1, -1], [-1, 1], [-1, -1]];
      return ring.some(([a, b]) => inside(u + a * ex, v + b * ey)) ? C[3] : undefined;
    }
    if (inDot(u, v)) return flash ? (u < 0.6 ? C[3] : C[2]) : Math.hypot(u + 0.9, v + 3.1) < 0.9 ? C[3] : u < 0.3 ? C[2] : C[1];
    const q = (u + hw(v)) / (2 * hw(v));
    if (flash) return q < 0.7 ? C[3] : C[2];
    if (q < 0.34) return v < -14.5 ? C[3] : C[2];
    return C[1];
  });
}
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

// 별 고리(slime/error.js의 ring과 같다)
const STARC = ["#ff7a1f", "#ffb42e", "#ffe14d", "#ffffff", "#7a4a2a"].map(hex);
const STAR7 = ["...#...", "..###..", "#######", ".#####.", "..###..", ".##.##.", ".#...#."];
const STAR5 = ["..#..", ".###.", "#####", ".###.", ".#.#."];
function starRing(p, t, D, cx, cy, rx, ry, layer, seed = 1) {
  const far = layer === "back", N = 3, C = STARC;
  for (let i = 0; i < N; i++) {
    const th = TAU * (t / D + i / N), s = Math.sin(th), near = s >= 0;
    if (near === far) continue;
    const x = cx + Math.cos(th) * rx, y = cy + s * ry, depth = 0.5 + 0.5 * s;
    for (let k = 1; k <= 7; k++) {
      const tk = th - k * 0.14, sk = Math.sin(tk);
      if (sk >= 0 === far || rand(seed, i, k, Math.floor((t / D) * 24)) < 0.3) continue;
      p.dot(cx + Math.cos(tk) * rx, cy + sk * ry, k < 3 ? C[2] : C[1], (1.15 - k / 8) * (far ? 0.6 : 1));
    }
    if (depth > 0.5) icon(p, x, y - 1, 5, bitmap(STAR7), [C[4], C[1], C[2], C[2]]), p.px(x, y - 1, C[3]);
    else icon(p, x, y - 1, 4, bitmap(STAR5), [0, C[0], C[1], C[2]]);
    p.glow(x, y - 1, 10 + 4 * depth, C[1], 0.08 + 0.14 * depth);
    if (!far && depth > 0.92) sparkle(p, x, y - 1, 1, C[3], C[2], 0.2);
  }
}

// 화난 표시(slime/glare.js의 vein과 같다)
const MARK = [
  ["...#.#...", "...#.#...", "..##.##..", "###...###", ".........", "###...###", "..##.##..", "...#.#...", "...#.#..."],
  ["....#.#....", "....#.#....", "...##.##...", "..##...##..", "###.....###", "...........", "###.....###", "..##...##..", "...##.##...", "....#.#....", "....#.#...."],
];
function vein(p, mx, my, big) {
  const m = MARK[big ? 1 : 0], n = m.length, x0 = mx - (n >> 1), y0 = my - (n >> 1);
  for (let r = 0; r < n; r++)
    for (let q = 0; q < n; q++) {
      if (m[r][q] !== "#") continue;
      const dx = q - (n >> 1), dy = r - (n >> 1), inner = Math.abs(dx) + Math.abs(dy) <= (big ? 4 : 3);
      p.px(x0 + q, y0 + r, inner ? PINK : RED);
    }
  if (big) p.px(x0 + 3, y0 + 3, WHITE), p.px(x0 + 4, y0 + 2, WHITE);
  const isMark = (q, r) => r >= 0 && r < n && q >= 0 && q < n && m[r][q] === "#", hole = big ? 3 : 2;
  for (let r = -1; r <= n; r++)
    for (let q = -1; q <= n; q++) {
      const dx = q - (n >> 1), dy = r - (n >> 1);
      if (isMark(q, r) || dx === 0 || dy === 0 || Math.abs(dx) + Math.abs(dy) <= hole) continue;
      let near = false;
      for (let b = -1; b <= 1 && !near; b++) for (let a = -1; a <= 1; a++) if (isMark(q + a, r + b)) near = true;
      if (near) p.px(x0 + q, y0 + r, WHITE);
    }
  p.glow(mx, my, big ? 9 : 6, PINK, big ? 0.4 : 0.2);
}

/** 작은 김·연기 덩이(꽉 찬 픽셀, 위가 밝다). */
function puff(p, x, y, r, c0, c1) {
  const R = Math.max(0.6, r);
  for (let yy = Math.floor(y - R); yy <= Math.ceil(y + R); yy++)
    for (let xx = Math.floor(x - R); xx <= Math.ceil(x + R); xx++) {
      const d = Math.hypot(xx + 0.5 - x, yy + 0.5 - y);
      if (d <= R) p.px(xx, yy, yy + 0.5 < y - R * 0.2 ? c0 : c1);
    }
}

/** 하트 반짝(완료): 금빛 별 폭발. */
const GOLD = ["#ff7a1f", "#ffb42e", "#ffe14d", "#ffffff"].map(hex);

// ------------------------------------------------------------------ 상태

// 생각 거품(thinking): 속은 밝은 회색, 테는 진한 회색, 왼쪽 위 흰 점
function bubble(p, x, y, r) {
  const R = r + 0.5;
  for (let yy = Math.floor(y - R - 1); yy <= Math.ceil(y + R + 1); yy++)
    for (let xx = Math.floor(x - R - 1); xx <= Math.ceil(x + R + 1); xx++) {
      const d = Math.hypot(xx + 0.5 - x, yy + 0.5 - y);
      if (d <= R - 0.2) p.px(xx, yy, d < R - 1 && xx + 0.5 < x && yy + 0.5 < y ? WHITE : yy + 0.5 > y + R * 0.4 ? K4 : K5);
      else if (d <= R + 0.8) p.px(xx, yy, K2);
    }
  p.glow(x, y, r * 2 + 4, SCREEN, 0.12);
}

// 생각 구름: 둥근 덩이 여럿을 합친 한 덩어리(덩이 사이에 테가 생기지 않게 테를 먼저, 속을 나중에)
function cloud(p, lumps) {
  const inside = (x, y, e) => lumps.some(([cx, cy, r]) => Math.hypot(x - cx, y - cy) <= r + 0.5 + e);
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
  for (const [cx, cy, r] of lumps) (x0 = Math.min(x0, cx - r - 2)), (x1 = Math.max(x1, cx + r + 2)), (y0 = Math.min(y0, cy - r - 2)), (y1 = Math.max(y1, cy + r + 2));
  const [lx, ly, lr] = lumps.reduce((a, b) => (b[2] > a[2] ? b : a));
  for (let y = Math.floor(y0); y <= Math.ceil(y1); y++)
    for (let x = Math.floor(x0); x <= Math.ceil(x1); x++) {
      const X = x + 0.5, Y = y + 0.5;
      if (inside(X, Y, -0.7)) p.px(x, y, Math.hypot(X - (lx - lr * 0.4), Y - (ly - lr * 0.4)) < 1.2 ? WHITE : inside(X, Y - 1.6, -0.7) ? K5 : K4);
      else if (inside(X, Y, 0.6)) p.px(x, y, K2);
    }
  p.glow(lx, ly, lr * 2 + 6, SCREEN, 0.12);
}

const DECK = [8, 19], KEYS = [10, 13];
const TAPS = [0, 0.25, 0.5, 0.75, 1, 1.25];
const LINES = [5, 3, 6, 4, 2, 5];
function laptop(p, ox, typed, hit) {
  const xr = (y) => ox + 21 + Math.round((-5 - y) * 0.25);
  for (let y = -5; y >= -16; y--) {
    const r = xr(y);
    p.px(r + 1, y, K0);
    p.px(r, y, K1);
    const edge = y === -5 || y === -16;
    for (let x = r - 6; x < r; x++) p.px(x, y, edge || x === r - 6 ? K2 : SCREEN);
  }
  for (let j = 0; j < 5; j++) {
    const i = (((typed - 1 - j) % LINES.length) + LINES.length) % LINES.length, y = -7 - j * 2, l = xr(y) - 5;
    for (let k = 0; k < Math.min(4, LINES[i]); k++) p.px(l + k, y, K3);
  }
  for (let x = ox + DECK[0]; x <= ox + DECK[1] + 1; x++) p.px(x, 0, K0);
  for (let x = ox + DECK[0]; x <= ox + DECK[1]; x++) p.px(x, -1, K1);
  for (let x = ox + DECK[0]; x <= ox + DECK[1]; x++) p.px(x, -2, x === ox + DECK[0] ? K4 : x % 2 ? K2 : K3);
  for (let x = ox + DECK[0] + 1; x <= ox + DECK[1] + 1; x++) p.px(x, -3, x === ox + DECK[0] + 1 ? K5 : x % 2 === 0 ? K2 : K4);
  if (hit !== null) p.px(ox + hit, -3, WHITE), p.px(ox + hit, -2, K5), p.glow(ox + hit + 0.5, -3.5, 4, WHITE, 0.35);
  p.glow(ox + 17, -11, 14, SCREEN, 0.12 + (hit !== null ? 0.04 : 0));
}

// 나무 블록과 망치(building)
const BLOCK = [14, 21], BTOP = -6;
function block(p, ox) {
  for (let y = BTOP; y <= -1; y++)
    for (let x = ox + BLOCK[0]; x <= ox + BLOCK[1]; x++) {
      const top = y === BTOP, left = x === ox + BLOCK[0], right = x === ox + BLOCK[1];
      p.px(x, y, top ? W_L : right || y === -1 ? W_D : left ? W_L : (x + y * 3) % 7 === 0 ? W_D : W_M);
    }
  for (let x = ox + BLOCK[0] - 1; x <= ox + BLOCK[1] + 1; x++) p.px(x, BTOP - 1, K0), p.px(x, 0, K0);
  for (let y = BTOP; y <= -1; y++) p.px(ox + BLOCK[0] - 1, y, K0), p.px(ox + BLOCK[1] + 1, y, K0);
}
function hammer(p, gx, gy, a) {
  const L = 8, ca = Math.cos(a), sa = Math.sin(a);
  for (let d = -1; d <= L; d += 0.5) p.px(Math.round(gx + ca * d), Math.round(gy + sa * d), d < 1 ? W_D : W_M);
  // 머리: 자루 끝에 가로지른 쇠뭉치(5×3)
  const hx = gx + ca * L, hy = gy + sa * L, nx = -sa, ny = ca;
  for (let s = -2.5; s <= 2.5; s += 0.5)
    for (let w = -1.2; w <= 1.2; w += 0.5) {
      const x = Math.round(hx + nx * s + ca * w), y = Math.round(hy + ny * s + sa * w);
      p.px(x, y, Math.abs(s) > 2 || Math.abs(w) > 0.9 ? K1 : w < 0 ? K4 : K3);
    }
  return [hx, hy];
}
const SPARK_DIRS = [[-0.8, -0.6], [0.15, -1], [0.9, -0.45]];
function sparks(p, cx, cy, f, strike) {
  if (f > 1) return;
  if (f === 0) {
    for (const sd of [-1, 1]) p.px(Math.round(cx) + sd * 3, Math.round(cy), WHITE), p.px(Math.round(cx) + sd * 4, Math.round(cy), F_Y), p.px(Math.round(cx) + sd * 5, Math.round(cy), F_R);
    p.glow(cx, cy + 1, 14, F_O, 0.32);
  } else p.glow(cx, cy - 2, 10, F_O, 0.2);
  SPARK_DIRS.forEach(([ux, uy], i) => {
    const jit = ((strike * 7 + i * 3) % 5) * 0.12, d = f === 0 ? 5 + jit * 4 : 9 + jit * 6, fall = f === 0 ? 0 : 1.5;
    const x = cx + ux * d, y = cy - 1 + uy * d + fall;
    p.px(Math.round(x), Math.round(y), f === 0 ? F_Y : F_O);
    p.px(Math.round(x - ux * 1.5), Math.round(y - uy * 1.5), f === 0 ? F_O : F_R);
    p.px(Math.round(x - ux * 3), Math.round(y - uy * 3), F_R);
    p.glow(x, y, 4, F_O, f === 0 ? 0.4 : 0.25);
  });
}

// 지휘봉(conducting): 손에서 위로 뻗은 흰 막대, 나무 손잡이, 빛나는 끝
function baton(p, hx, hy, a) {
  const L = 9, ca = Math.cos(a), sa = Math.sin(a);
  // 밝은 배경에서도 보이게 막대 아래쪽에 진한 그림자 줄
  for (let d = 1; d <= L - 1; d += 0.5) p.px(Math.round(hx + ca * d + 0.6), Math.round(hy + sa * d + 0.9), K2);
  for (let d = -1.5; d <= L; d += 0.5) p.px(Math.round(hx + ca * d), Math.round(hy + sa * d), d < 1 ? W_M : d > L - 1 ? WHITE : K5);
  p.px(Math.round(hx - ca * 2), Math.round(hy - sa * 2), W_D);
  p.glow(hx + ca * L, hy + sa * L, 6, WHITE, 0.35);
}


// ------------------------------------------------------------------ 상태

const HEAD_Y = -45; // 머리 위 이펙트와 이름표 자리: 아가미 끝 바로 위
const jitter = (f) => ((f * 7) % 3) - 1;
const wave = (t, D, n = 1, lag = 0) => Math.sin((t / D) * TAU * n - lag);

/** 숨쉬기. 머리와 아가미는 몸보다 조금 늦게 따라온다. */
const calm = (t, D = 2.5) => ({
  sy: 1 + 0.025 * wave(t, D), sx: 1 - 0.015 * wave(t, D), hy: 0.6 * wave(t, D, 1, 0.9),
  gill: 0.35 * wave(t, D, 1, 1.4), flutter: wave(t, D, 2), tail: wave(t, D, 1, 0.5),
});

const T_LAND = 0.4, FALL = 23, T_POP = 0.5;
const ICTUS = [[17, -14], [15, -17], [21, -16], [18, -21]];
const conduct = (t) => {
  const b = Math.floor(t / 0.5) % 4, u = (t % 0.5) / 0.5, a = ICTUS[b], c = ICTUS[(b + 1) % 4], k = ease.inOutQuad(u);
  return { pos: [lerp(a[0], c[0], k), lerp(a[1], c[1], k) - 3 * Math.sin(Math.PI * Math.min(1, u * 1.3))], beat: u < 1 / 6 + 1e-6, b };
};
const tap = (t) => {
  for (let i = TAPS.length - 1; i >= 0; i--) if (t >= TAPS[i]) return { i, hit: t < 1.5 && t - TAPS[i] < 1 / 12 + 1e-6 };
};
const swing = (t) => {
  const u = t % 1;
  if (u < 0.1) return { a: 0.45, g: [15, -10.5], f: Math.round(u * 12) };
  if (u < 0.6) {
    const k = ease.inOutQuad(seg(u, 0.1, 0.6));
    return { a: lerp(0.45, -1.2, k), g: [lerp(15, 20, k), lerp(-10.5, -14, k)], f: 9 };
  }
  return u < 11 / 12 ? { a: -1.2, g: [20, -14], f: 9 } : { a: -0.45, g: [18, -13], f: 11 };
};
const LAP = 3, BENCH = 6; // 노트북과 나무 블록을 큰 머리 밖으로 옮기는 px

function ball(p, C, x, y, sq) {
  const g = new Grid(Math.floor(x) - 8, Math.floor(y) - 8, 16, 16), r = 3.8;
  g.shade(x - 6, y - 6, x + 6, y + 6, (px, py) => {
    const u = (px - x) / (r * (1 + sq)), v = (py - y) / (r * (1 - sq));
    if (u * u + v * v > 1) return 0;
    if (Math.abs(v + u * 0.3) < 0.24) return C[6];
    return -0.6 * u - 0.8 * v > 0.5 ? C[4] : 0.4 * u + 0.9 * v > 0.5 ? C[1] : C[2];
  });
  g.outline(C[0]);
  g.draw(p);
  p.glow(x, y, 8, C[5], 0.18);
}
const juggle = (t) => {
  const u = t % 1, air = u >= 0.25 ? (u - 0.25) / 0.75 : 0;
  return { h: 4 * air * (1 - air), press: u < 0.25 ? Math.sin((u / 0.25) * Math.PI) : 0, air };
};
const lunge = (t) => {
  const u = (t % 0.5) / 0.5, s = t >= 0.5 ? 0.75 : 1;
  if (u < 0.3) return { x: -3 * sm(u / 0.3) * s, sx: 1 - 0.06 * sm(u / 0.3), sy: 1 - 0.08 * sm(u / 0.3) };
  if (u < 0.45) {
    const k = sm(seg(u, 0.3, 0.45));
    return { x: lerp(-3, 8, k) * s, sx: 1 + 0.08 * k, sy: 1 - 0.03 * k, armR: [lerp(9, 16, k), -13], armL: [lerp(-9, -2, k), -12] };
  }
  if (u < 0.6) return { x: 8 * s, sx: 0.88, sy: 1.07, armR: [15, -13], armL: [0, -12], hit: true };
  const k = sm(seg(u, 0.6, 1));
  return { x: lerp(8, 0, k) * s, sx: 1 + 0.05 * Math.sin(k * Math.PI), sy: 1 };
};
const S0 = 8, S1 = 12; // shocked: 번쩍임 두 번이 시작되는 프레임(24fps)

export const STATES = {
  idle: { desc: "The axolotl breathes slowly, its feathery gills rippling and its tail swaying; it blinks once.", duration: 2.5, fps: 12, loop: true, pose: (t) => ({ ...calm(t), eye: t >= 1.62 && t < 1.8 ? "blink" : "open" }) },

  "idle-hop": {
    desc: "The axolotl crouches, hops with its arms and gills thrown up, lands squashed and settles.", duration: 1.5, fps: 30, loop: false,
    pose: (t) => {
      if (t < 0.14) return { sy: 1 - 0.14 * sm(t / 0.14), sx: 1 + 0.08 * sm(t / 0.14), gill: -0.6 };
      if (t < 0.7) {
        const u = seg(t, 0.14, 0.7), st = 1 + 0.08 * (1 - sm(u * 3));
        return { y: -14 * 4 * u * (1 - u), sy: st, sx: 1 / Math.sqrt(st), armL: [-13, -15], armR: [13, -15], footL: [-1, 0.6], footR: [1, 0.6], gill: lerp(-1, 1.2, u), eye: u > 0.25 && u < 0.85 ? "happy" : "open", mouth: "open", tail: Math.sin(u * 6) };
      }
      if (t >= 1.25) return calm(0);
      const a = t - 0.7, k = Math.exp(-a * 7) * Math.cos(a * 20);
      return { sy: 1 - 0.15 * k, sx: 1 + 0.1 * k, gill: 0.8 * k, eye: t < 0.86 ? "happy" : "open", hy: lerp(1, calm(0).hy, sm(seg(t, 0.7, 1.2))) };
    },
  },

  walk: {
    desc: "The axolotl waddles to the right: feet step in turn, arms swing, head and gills bob a beat behind.", duration: 0.75, fps: 24, loop: true, sheet: { stride_px: 12 },
    pose: (t) => {
      const a = (t / 0.75) * TAU, foot = (o) => [2.6 * Math.cos(a + o), -2.4 * Math.max(0, -Math.sin(a + o))];
      return { turn: 4, x: 0.7 * Math.sin(a), y: -1.2 * Math.abs(Math.sin(a)), hx: 0.5 * Math.sin(a - 0.6), hy: 0.6 * Math.cos(a * 2), footL: foot(0), footR: foot(Math.PI), armL: [-9.5 - 1.5 * Math.cos(a), -8], armR: [9.5 - 1.5 * Math.cos(a), -8], gill: 0.5 * Math.cos(a * 2 - 1), flutter: Math.sin(a * 2), tail: Math.sin(a) };
    },
  },

  enter: {
    desc: "The axolotl drops in with its gills streaming up, lands squashed in a puff of dust, shakes its head and smiles.", duration: 1.6, fps: 30, loop: false, sheet: { feet_frame: Math.round(T_LAND * 30) },
    pose: (t) => {
      if (t < T_LAND) return { y: -FALL * (1 - (t / T_LAND) ** 2), sy: 1.04, sx: 0.97, armL: [-13, -15], armR: [13, -15], gill: 1.1, eye: "wide", mouth: "o" };
      if (t >= 1.4) return calm(0);
      const a = t - T_LAND, k = Math.exp(-a * 8) * Math.cos(a * 22), sh = t > 0.75 && t < 1.05 ? Math.sin((t - 0.75) * 62) : 0;
      return { sy: 1 - 0.2 * k, sx: 1 + 0.13 * k, hx: sh * 1.4, gill: k - 0.2 * Math.abs(sh), flutter: sh * 3, tail: sh, eye: t < 0.62 ? "shut" : sh ? "blink" : t < 1.3 ? "happy" : "open", mouth: t < 0.62 ? "wavy" : "smile", hy: lerp(0, calm(0).hy, sm(seg(t, 1.1, 1.4))) };
    },
    front: (p, t) => {
      const a = t - T_LAND;
      if (a < 0 || a >= 0.35) return;
      const u = a / 0.35;
      for (const s of [-1, 1]) for (const i of [0, 1]) puff(p, s * (13 + u * 9 + i * 4), -1.5 - u * 3 - i, (2 - i * 0.5) * (1 - u * 0.6), K5, K4);
    },
  },

  exit: {
    desc: "The axolotl waves goodbye, squeezes its eyes shut and pops away.", duration: 0.9, fps: 30, loop: false, sheet: { pop_frame: Math.round(T_POP * 30) },
    pose: (t) => {
      const u = t / T_POP, puffUp = sm(seg(u, 0.55, 1));
      return { armR: [18 + 1.6 * Math.sin(t * 38), -17], sx: 1 + 0.1 * puffUp, sy: 1 + 0.07 * puffUp, x: u > 0.6 ? jitter(Math.round(t * 30)) : 0, gill: 0.4 + puffUp * 0.6, eye: u > 0.55 ? "shut" : "happy", mouth: u > 0.55 ? "o" : "open" };
    },
    hide: (t) => t >= T_POP,
    front: (p, t, C) => {
      if (t < T_POP) return p.glow(0, -20, 22, C[5], 0.25 * (t / T_POP));
      const a = t - T_POP;
      for (let i = 0; i < 9; i++) {
        const an = (i / 9) * TAU + 0.3, v = 46 + (i % 3) * 10, x = Math.cos(an) * v * a, y = Math.min(-1, -20 + Math.sin(an) * v * a + 40 * a * a);
        if (a < 0.32) p.dot(x, y, C[[2, 4, 5][i % 3]], 1.7 - a * 5);
      }
    },
  },

  thinking: {
    desc: "The axolotl holds a hand to its chin and gazes up while bubbles rise into a thought cloud with three dots.", duration: 3, fps: 12, loop: true,
    pose: (t) => ({ ...calm(t, 3), look: [[-1, -1], [0, -1], [1, -1], [0, -1]][Math.floor(t / 0.75) % 4], hx: 0.6 * wave(t, 3), armR: [4.5, -13], eye: t >= 1.92 && t < 2.08 ? "blink" : "open", mouth: "o" }),
    front: (p, t) => {
      const on = (a) => t >= a && t < 2.5, cx = 17, cy = -58;
      if (on(0.25)) bubble(p, 3, -41, 1);
      if (on(0.5)) bubble(p, 7, -46, 1.8);
      if (on(0.8)) {
        const k = sm(seg(t, 0.8, 1));
        cloud(p, [[-5, 1, 4], [0, -1.5, 5], [5, 1, 4], [0, 2.5, 4]].map(([x, y, r]) => [cx + x * k, cy + y * k, r * k]));
        [1.08, 1.33, 1.58].forEach((d, i) => t >= d && (p.px(cx - 4 + i * 4, cy, K1), p.px(cx - 3 + i * 4, cy, K1), p.px(cx - 4 + i * 4, cy + 1, K1), p.px(cx - 3 + i * 4, cy + 1, K1)));
      }
      if (t >= 2.5 && t < 2.67) for (let a = 0; a < TAU; a += 0.6) p.dot(cx + Math.cos(a) * (6 + (t - 2.5) * 24), cy + Math.sin(a) * (4 + (t - 2.5) * 18), K4, 1.2 - (t - 2.5) * 6);
    },
  },

  typing: {
    desc: "The axolotl types on a small laptop, hands tapping in turn, pausing once to read the screen.", duration: 2, fps: 12, loop: true,
    pose: (t) => {
      const { i, hit } = tap(t), up = (on) => (t < 1.5 && on && hit ? -4 : -7);
      return { ...calm(t, 2), turn: 4, look: [1, 1], hy: hit ? 1 : 0.3, armL: [LAP + 7, up(i % 2 === 0)], armR: [LAP + 12, up(i % 2 === 1)], eye: t >= 1.6 && t < 1.75 ? "blink" : "open" };
    },
    front: (p, t) => {
      const { i, hit } = tap(t);
      laptop(p, LAP, i + 1, hit ? KEYS[i % 2] : null);
    },
  },

  building: {
    desc: "The axolotl hammers a wooden block once a second; each hit throws sparks and makes it squeeze its eyes shut.", duration: 2, fps: 12, loop: true,
    pose: (t) => {
      const w = swing(t), hit = w.f < 2;
      return { ...calm(t, 2), turn: 4, look: [1, 1], armR: w.g, armL: [-10, -9], hx: hit ? 1 : 0, hy: hit ? 1.2 : 0, gill: hit ? 0.9 : -0.1, eye: hit ? "shut" : "open", mouth: hit ? "open" : "smile" };
    },
    back: (p) => block(p, BENCH),
    front: (p, t, C, A) => {
      const w = swing(t), [gx, gy] = A.handR, [hx] = hammer(p, gx, gy, w.a);
      p.dot(gx, gy, C[5], 1.6);
      if (w.f < 2) sparks(p, hx, BTOP - 0.5, Math.round((t % 1) * 12), Math.floor(t));
    },
  },

  juggling: {
    desc: "The axolotl bounces a ball on top of its head, dipping under each catch, arms out for balance.", duration: 2, fps: 12, loop: true,
    pose: (t) => {
      const { h, press } = juggle(t);
      return { ...calm(t, 2), hy: press * 2, sy: 1 - 0.04 * press, sx: 1 + 0.03 * press, armL: [-13, -12 - h * 2], armR: [13, -12 - h * 2], gill: 0.5 * h - 0.5 * press, look: [0, -1], eye: "open", mouth: press > 0.5 ? "o" : "open" };
    },
    front: (p, t, C, A) => {
      const { h, press } = juggle(t);
      ball(p, C, 0, topOf(A) - 3.6 - 25 * h, press * 0.25);
    },
  },

  conducting: {
    desc: "The axolotl conducts in four with a baton, nodding on every beat (the renderer draws the small ones beside it).", duration: 2, fps: 12, loop: true, sheet: { beat_frames: [0, 6, 12, 18] },
    pose: (t) => {
      const H = conduct(t);
      return { ...calm(t, 2), armR: H.pos, armL: [-12, -12 + (H.beat ? 1.5 : 0)], turn: 2, hy: H.beat ? 1.3 : 0, gill: H.beat ? -0.4 : 0.4, eye: H.b % 2 === 0 ? "happy" : "open", mouth: H.beat ? "open" : "smile", tail: Math.sin((t / 0.5) * Math.PI) };
    },
    front: (p, t, C, A) => {
      const H = conduct(t), [x, y] = A.handR;
      baton(p, x, y - 1, -1.0 + (H.pos[0] - 17) * 0.06 - (H.beat ? 0.25 : 0));
      p.dot(x, y, C[5], 1.4);
    },
  },

  mini: {
    desc: "A half-size axolotl hops on every beat, in time with conducting's beat_frames.", duration: 2, fps: 12, loop: true, size: [48, 44], origin: [24, 38], head: -26, sheet: { beat_frames: [0, 6, 12, 18] },
    pose: (t) => {
      const u = (t % 0.5) / 0.5;
      if (u < 1 / 6) return { k: 0.55, sy: 0.88, sx: 1.08, eye: "happy", gill: -0.5 };
      const a = (u - 1 / 6) / (5 / 6);
      return { k: 0.55, y: -6 * 4 * a * (1 - a), gill: 0.8 - a, tail: Math.sin(a * Math.PI), armL: [-13, -15], armR: [13, -15] };
    },
  },

  waiting: {
    desc: "The axolotl faces you and waves while an exclamation mark bounces over its head.", duration: 2, fps: 12, loop: true,
    pose: (t) => {
      const B = bangPose(t), k = B.tick >= 0 ? Math.exp(-B.tick * 4) * Math.cos(B.tick * 9) : 0;
      return { sy: 1 - 0.06 * k, sx: 1 + 0.04 * k, armR: [18 + 1.6 * wave(t, 2, 4), -17 - 1.5 * Math.abs(wave(t, 2, 4))], gill: 0.6 + 0.4 * wave(t, 2, 2), flutter: wave(t, 2, 4), tail: wave(t, 2, 4), mouth: "open" };
    },
    front: (p, t) => {
      const B = bangPose(t), y = -40 + B.y * 0.4;
      ticks(p, BANG[4], 0, y - 9, B.tick);
      bang(p, BANG, 0, y, B.sx, B.sy, B.flash);
      const k = B.tick >= 0 ? 1 - B.tick : 0;
      p.glow(0, y - 9, 16, BANG[1], 0.4 + 0.25 * k);
    },
  },

  done: {
    desc: "The axolotl crouches, leaps with both arms up, gold sparkles burst at the top, and it lands beaming.", duration: 1, fps: 30, loop: false,
    pose: (t) => {
      if (t < 0.1) return { sy: 1 - 0.16 * sm(t / 0.1), sx: 1 + 0.1 * sm(t / 0.1), gill: -0.6 };
      if (t < 0.52) {
        const u = seg(t, 0.1, 0.52), st = 1 + 0.08 * (1 - sm(u * 3));
        return { y: -18 * 4 * u * (1 - u), sy: st, sx: 1 / Math.sqrt(st), armL: [-14, -20], armR: [14, -20], footL: [-1.2, 0.6], footR: [1.2, 0.6], gill: lerp(-0.8, 1.2, u), tail: Math.sin(u * 8), eye: "happy", mouth: "open" };
      }
      if (t >= 0.94) return calm(0);
      const a = t - 0.52, k = Math.exp(-a * 8) * Math.cos(a * 20);
      return { sy: 1 - 0.16 * k, sx: 1 + 0.11 * k, gill: 0.7 * k, eye: t < 0.84 ? "happy" : "open", mouth: t < 0.84 ? "open" : "smile", hy: lerp(1, calm(0).hy, sm(seg(t, 0.52, 0.94))) };
    },
    front: (p, t) => {
      const a = t - 0.3;
      if (a < 0 || t > 0.8) return;
      for (let i = 0; i < 8; i++) {
        const an = (i / 8) * TAU - 1.2, d = 20 + ease.outCubic(Math.min(1, a * 2.4)) * 12, x = Math.cos(an) * d * 1.15, y = -38 + Math.sin(an) * d * 0.8 + a * a * 40, arm = 3.4 - a * 7;
        if (arm >= 1) sparkle(p, x, y, arm, GOLD[2], GOLD[i % 2], 0.35);
        else p.dot(x, y, GOLD[i % 2 ? 1 : 2], 1.4 - a * 2);
      }
    },
  },

  error: {
    desc: "The axolotl slumps and sways with X eyes and drooping gills while stars circle its head.", duration: 1.5, fps: 24, loop: true,
    pose: (t) => ({ sy: 0.86 + 0.02 * wave(t, 1.5, 2), sx: 1.07 - 0.015 * wave(t, 1.5, 2), hx: 1.6 * wave(t, 1.5), hy: 2, gill: -1.5, flutter: wave(t, 1.5, 2), tail: 0.5 * wave(t, 1.5), armL: [-10, -4], armR: [10, -4], eye: "x", mouth: "wavy" }),
    back: (p, t, C, A) => starRing(p, t, 1.5, A.head[0], topOf(A) - 4, 14, 3, "back"),
    front: (p, t, C, A) => {
      starRing(p, t, 1.5, A.head[0], topOf(A) - 4, 14, 3, "front");
      p.glow(A.head[0], topOf(A) - 4, 18, STARC[1], 0.12);
    },
  },

  glare: {
    desc: "The axolotl glares to the right with bristling gills and clenched teeth, snorting as an anger mark throbs.", duration: 2, fps: 12, loop: true,
    pose: (t) => {
      const k = t < 1.25 ? sm(t / 1.25) : 1 - sm((t - 1.25) / 0.4);
      return { turn: 4, hx: 1.5, sy: 1 + 0.035 * k, sx: 1 + 0.02 * k, armL: [-10.5, -10], armR: [10.5, -10], gill: 0.7 + 0.5 * k, flutter: wave(t, 2, 4), tail: wave(t, 2, 2), eye: "squint", mouth: "teeth" };
    },
    front: (p, t, C, A) => {
      vein(p, Math.round(A.head[0] + 1), Math.round(topOf(A) - 5), [0.1, 1.3].some((b) => t >= b && t < b + 0.17));
      const u = (t - 1.25) / 0.55;
      if (u >= 0 && u < 1) for (const s of [0, 1]) puff(p, A.head[0] + 18 + u * 8 + s * 2, A.head[1] + 5 + (s ? 1 : -1) * (1 + u * 2) - u * 2, (2 - s * 0.4) * (1 - u * 0.7), K5, K4);
    },
  },

  fight: {
    desc: "The axolotl draws back, lunges right with both hands out, squashes on contact and bounces back, twice a second.", duration: 1, fps: 24, loop: true,
    pose: (t) => {
      const { hit, ...L } = lunge(t);
      return { ...L, turn: 4, gill: hit ? -0.6 : 0.9, flutter: wave(t, 1, 4), eye: hit ? "shut" : "squint", mouth: "teeth", tail: hit ? 1 : -0.4 };
    },
  },

  shocked: {
    desc: "Lightning strikes: the axolotl's skeleton flashes twice, then it shivers, sooty and smoking.", duration: 1.5, fps: 24, loop: true,
    pose: (t) => {
      const f = Math.round(t * 24);
      if (f < S0) return { look: [0, -1], mouth: "o", gill: 0.3 };
      const a = f - S0, flash = [0, 1, 4].includes(a) ? "bright" : [2, 3, 5].includes(a) ? "dark" : null;
      const after = f - S1 - 2, rest = after > 14 ? sm((after - 14) / 8) : 0;
      return { flash, x: after >= 0 ? jitter(f) * Math.max(0, 1 - after / 14) : 0, armL: [-13, -14 + 5 * rest], armR: [13, -14 + 5 * rest], gill: 1.2 - 1.9 * rest, eye: after > 14 ? "x" : "wide", mouth: after > 14 ? "wavy" : "o" };
    },
    over: (g, t, A) => {
      if (Math.round(t * 24) < S1 + 2) return;
      const X = Math.round(A.head[0]), Y = Math.round(topOf(A));
      for (const [x, y] of [[-5, 2], [-4, 2], [-4, 3], [2, 1], [3, 1], [3, 2], [8, 4], [9, 4], [-10, 7], [11, 9]]) if (g.get(X + x, Y + y)) g.set(X + x, Y + y, SOOT);
    },
    front: (p, t, C, A) => {
      const f = Math.round(t * 24);
      if (f >= S0 && f <= S1 + 1) {
        for (let i = 0; i < 8; i++) {
          const an = (i / 8) * TAU + f, r = 24 + (i % 2) * 3, x = Math.round(Math.cos(an) * r), y = Math.round(-22 + Math.sin(an) * r * 0.8);
          p.px(x, y, WHITE), p.px(x + 1, y, SCREEN), p.px(x + 1, y + 1, SCREEN), p.px(x + 2, y + 1, BOLT), p.px(x + 1, y + 2, BOLT);
        }
        p.glow(0, -22, 30, SCREEN, 0.35);
      }
      if (f > S1 + 2)
        for (let i = 0; i < 4; i++) {
          const age = (((t - (S1 + 3) / 24 + i * 0.22) % 0.9) + 0.9) % 0.9, u = age / 0.9;
          puff(p, A.head[0] + (i % 2 ? 5 : -5) + Math.sin(age * 9 + i) * 1.5, topOf(A) - 2 - age * 24, 2 * (1 - u * 0.5), u < 0.5 ? K3 : K4, u < 0.5 ? K2 : K3);
        }
    },
  },

  held: {
    desc: "Picked up by the top of its head, the axolotl dangles and sways, looking up with a small o mouth.", duration: 2.5, fps: 12, loop: true, head: -53, grab: [0, -46],
    pose: (t) => {
      const b = 2 * wave(t, 2.5), l = 1.4 * wave(t, 2.5, 1, 0.8) + 1; // 첫 프레임의 발이 가운데에 온다
      return { y: -8, x: b, hx: -b, long: 3.2, footL: [1.2 + l, 7.6], footR: [-1.2 + l, 7.6], armL: [-9 + l * 0.6, -4], armR: [9 + l * 0.6, -4], gill: -0.7 + 0.3 * wave(t, 2.5, 2), flutter: wave(t, 2.5, 2), tail: 1.4 * wave(t, 2.5, 1, 1.2), look: [0, -1], eye: t >= 1.62 && t < 1.8 ? "blink" : "open", mouth: "o" };
    },
    over: (g, t, A, C) => {
      const x = Math.round(A.head[0]), y = Math.round(topOf(A));
      ["..00..", ".0540.", "054430"].forEach((r, j) => [...r].forEach((c, i) => c !== "." && g.set(x - 3 + i, y - 2 + j, (body.PINCH ?? C)[+c])));
    },
  },
};

export function makeState(name) {
  const def = STATES[name], g = bigGrid(), { layout, drawBody, NAME, CREST } = body, tweak = body.TWEAK?.[name] ?? {};
  const pose = (t) => (tweak.pose ? tweak.pose(def.pose(t), t) : def.pose(t));
  const desc = def.desc.replace(/\baxolotl\b/g, NAME.toLowerCase()).replace(/\bgills\b/g, CREST);
  const meta = {
    name: `${NAME} ${name}`, desc, tags: ["busypets", NAME.toLowerCase(), name, def.loop ? "loop" : "oneshot"],
    size: def.size ?? [96, 80], origin: def.origin ?? [48, 72], duration: def.duration, loop: def.loop, fps: def.fps, bg: "ground",
    options: { palette: body.PAL0, seed: 1 },
    anchors: { head: [0, def.head ?? HEAD_Y], ...(def.grab ? { grab: def.grab } : {}) },
    ...(def.sheet ? { sheet: def.sheet } : {}),
  };
  const draw = (p, t, o) => {
    const C = fit(o.palette, 7), P = pose(t), A = layout(P);
    if (!def.hide?.(t)) {
      g.clear();
      drawBody(g, C, P);
      def.over?.(g, t, A, C);
      g.draw(p);
    }
    def.front?.(p, t, C, A);
    tweak.front?.(p, t, C, A);
  };
  const drawBack = def.back && ((p, t, o) => def.back(p, t, fit(o.palette, 7), layout(pose(t))));
  return { meta, draw, drawBack };
}
