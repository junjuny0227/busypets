// slime/building — 연출: 작은 망치로 앞의 블록을 두드리고, 칠 때마다 짧은 불꽃 2–3개. 12fps 반복(계획 3 Task 4).
//
// 몸·웅덩이·빛은 art/fx/pets/slime/idle.js(pixelfx src/fx/critters/slime.js 각색, MIT, Copyright (c) 2026 Patch)와
// 같고, 웅덩이는 Sprite Fusion의 poison puddle(https://www.spritefusion.com/pixel-art-vfx/poison, MIT License,
// Copyright (c) 2026 Hugo Duprez)을 각색한 것이다. 몸 오른쪽 젤리 촉수가 망치 자루를 쥐고, 몸을 늘이며 머리 위로
// 들어 올렸다가(예비 동작) 빠르게 내려친다. 내려칠 때 몸이 납작하게 눌리고(squash) 눈을 질끈 감으며, 블록이 한 칸
// 눌리고 불꽃 세 개가 두 프레임 동안만 튄다. 1초에 한 번, 2초에 두 번 친다.
//
// 몸 색은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다. 망치·블록·불꽃은 pet.toml
// prop_colors(무채색, 나무, 불꽃)만 쓴다(에이전트 색으로 치환되지 않는다). 이 파일은 bake.mjs가
// art/.pixelfx/src/fx/busypets-slime/에 복사해 굽는다. import는 그 자리 기준이다.
import { fit, lerp, cycle, hex, ease, TAU } from "../../core/index.js";
import { Grid, lnoise } from "../critters/_lib.js";

export const meta = {
  name: "Slime building",
  desc: "The slime holds a little hammer in a jelly tendril, stretches to lift it overhead and slams it on a wooden block: it squashes, the block dips, three sparks fly.",
  tags: ["busypets", "slime", "building", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 2,
  loop: true,
  fps: 12,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  // pivot(발바닥 중앙) 기준 좌표. head = 머리 위 이펙트가 붙는 자리(idle과 같다)
  anchors: { head: [0, -31] },
};

const D = meta.duration;
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-32, -48, 64, 50);

// prop_colors: 무채색(망치 머리), 나무(자루·블록), 불꽃
const K0 = hex("#14151b"), K1 = hex("#2b2d38"), K2 = hex("#4a4e5e"), K3 = hex("#7d8296"), K4 = hex("#b9bdcb"), K5 = hex("#eceef4");
const W_D = hex("#4a2c1a"), W_M = hex("#7a4a2a"), W_L = hex("#b07a44");
const F_R = hex("#ff7a1f"), F_O = hex("#ffb42e"), F_Y = hex("#ffe14d"), WHITE = hex("#ffffff");

// 블록: 웅덩이 오른쪽 바닥. 윗면 y = BTOP
const BX = [27, 37], BTOP = -8;
// 망치: 어깨에서 GRIP(px)만큼 나간 자리를 쥐고, 자루 끝 REACH(px)에 머리(가로 HW, 세로 HL의 절반)가 달렸다
const GRIP = 5, REACH = 15, HW = 2, HL = 4;

// 한 번 치는 1초(12프레임)를 프레임마다 정한다. f = 0이 내려친 순간.
//  ang: 자루 각도 오프셋(0 = 블록에 닿는 각도, 음수 = 위로 든다), s: 몸 늘임(+)·눌림(-), lean: 블록 쪽 기울기
const KEYS = [
  { ang: 0, s: -0.1, lean: 0.11 }, // 0 내려침: 가장 납작
  { ang: -0.05, s: -0.065, lean: 0.1 }, // 1 눌린 채 버팀
  { ang: -0.35, s: -0.02, lean: 0.07 }, // 2 반동
  { ang: -0.7, s: 0.015, lean: 0.04 }, // 3 들어 올림
  { ang: -1.1, s: 0.035, lean: 0.015 },
  { ang: -1.45, s: 0.05, lean: -0.01 },
  { ang: -1.68, s: 0.058, lean: -0.025 }, // 6 머리 위: 가장 길게 늘임
  { ang: -1.76, s: 0.06, lean: -0.03 },
  { ang: -1.78, s: 0.06, lean: -0.03 }, // 8 멈칫(예비 동작)
  { ang: -1.7, s: 0.052, lean: -0.02 },
  { ang: -0.95, s: 0.01, lean: 0.05 }, // 10 빠르게 내려온다(잔상)
  { ang: -0.28, s: -0.05, lean: 0.09 }, // 11 닿기 직전
];
const frameOf = (t) => ((Math.round(t * 12) % 12) + 12) % 12;
const strikeOf = (t) => Math.floor(Math.round(t * 12) / 12) % 2;

function pose(t) {
  const f = frameOf(t), K = KEYS[f], ph = (t / D) * TAU;
  const s = K.s + 0.008 * Math.sin(ph);
  return { s, by: 0, lean: K.lean, round: 0.1, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s), f };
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

// 젤리 음영(idle과 같다)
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

// 어깨(촉수가 나오는 자리)와 망치 각도. 각도 0은 망치 머리 아랫면이 블록 윗면에 닿는 각도다
function rig(P) {
  const v = 0.42, sx = P.lean * v * P.H + halfW(v, P) - 1, sy = P.by - 1 - v * P.H;
  // 머리 가운데 y가 BTOP - HL이 되는 각도(머리 아랫면이 블록 윗면에 닿는다)
  const a0 = Math.asin(Math.max(-1, Math.min(1, (BTOP - HL - 0.5 - sy) / REACH)));
  const a = a0 + KEYS[P.f].ang, dx = Math.cos(a), dy = Math.sin(a);
  return { sx, sy, a, dx, dy, gx: sx + dx * GRIP, gy: sy + dy * GRIP, hx: sx + dx * REACH, hy: sy + dy * REACH };
}

// 촉수: 옆구리에서 나와 망치 자루를 감싼다. 몸과 같은 그리드에 그려 외곽선을 같이 두른다
function tendril(g, C, P, R) {
  const cells = new Set(), x0 = R.sx - 3 * R.dx, y0 = R.sy - 3 * R.dy;
  for (let k = 0; k <= 20; k++) {
    const u = k / 20, x = lerp(x0, R.gx, u), y = lerp(y0, R.gy, u), r = lerp(2.4, 1.7, u);
    for (let yy = Math.floor(y - r); yy <= Math.ceil(y + r); yy++)
      for (let xx = Math.floor(x - r); xx <= Math.ceil(x + r); xx++)
        if ((xx + 0.5 - x) ** 2 + (yy + 0.5 - y) ** 2 <= r * r && !inside(P, xx + 0.5, yy + 0.5)) cells.add(xx + "," + yy);
  }
  for (const key of cells) {
    const [x, y] = key.split(",").map(Number);
    const up = !cells.has(x + "," + (y - 1)) && !inside(P, x + 0.5, y - 0.5), dn = !cells.has(x + "," + (y + 1));
    g.set(x, y, up ? C[5] : dn ? C[2] : C[4], 1, 1);
  }
}

// 눈: 블록을 본다. 내려치는 프레임에는 질끈 감는다(> <). 입은 힘주어 다문다
function face(g, C, P) {
  const yb = P.by - 1, ev = 0.47, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.16)), xc = Math.round(P.lean * ev * P.H) + 2;
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0);
    if (P.f === 0 || P.f === 1) {
      // 질끈: 바깥쪽이 올라간 짧은 사선 두 칸
      g.set(x, ey + (side < 0 ? 0 : 1), C[0]); g.set(x + 1, ey + (side < 0 ? 1 : 0), C[0]);
      g.set(x + (side < 0 ? 0 : 1), ey + 2, C[0]);
      continue;
    }
    const top = ey - 1;
    for (let k = 0; k < 4; k++) g.set(x, top + k, C[0]), g.set(x + 1, top + k, C[0]);
    g.set(x + 1, top, C[6]);
    g.set(x, top + 3, C[2]);
  }
  const my = Math.round(yb - P.H * 0.31);
  if (P.f === 0 || P.f === 1) g.set(xc - 1, my, C[1]), g.set(xc, my, C[1]), g.set(xc + 1, my, C[1]);
  else g.set(xc, my, C[1]), g.set(xc + 1, my, C[1]);
}

// 블록: 나무 상자. 맞는 프레임에는 윗면이 한 칸 눌린다
function block(p, f, R) {
  const top = BTOP + (f === 0 ? 1 : 0);
  // 바닥 그림자는 웅덩이 밖에만 둔다(웅덩이 바닥 줄을 덮으면 발 위치 검사의 가운데가 틀어진다)
  for (let x = BX[0] - 1; x <= BX[1] + 2; x++) if (x > Math.ceil(R)) p.px(x, 0, K0);
  for (let y = top; y <= -1; y++)
    for (let x = BX[0]; x <= BX[1]; x++) {
      const edge = x === BX[0] || x === BX[1] || y === top || y === -1;
      let c = W_M;
      if (edge) c = K1;
      else if (y === top + 1) c = W_L; // 윗면
      else if (y === top + 3 || x === BX[0] + 4) c = W_D; // 널빤지 줄
      p.px(x, y, c);
    }
  // 오른쪽 옆면(두께)
  for (let y = top + 1; y <= -1; y++) p.px(BX[1] + 1, y, K0);
  // 블록에 박히는 못: 맞을 때마다 조금씩 들어간다
  p.px(35, top - 1, K4), p.px(35, top - 2 + (f === 0 ? 1 : 0), K5);
}

// 망치: 자루(나무 2칸 두께)와 머리(쇠). 머리는 자루와 수직이다. 둘레를 어두운 외곽선으로 감싼다
function hammer(p, R) {
  const { sx, sy, dx, dy } = R, nx = -dy, ny = dx;
  const cells = new Map();
  const put = (x, y, c) => cells.set(Math.floor(x) + "," + Math.floor(y), c);
  // 자루: 어깨 쪽 끝에서 머리까지
  for (let d = GRIP - 2; d <= REACH - HW; d += 0.35) {
    put(sx + dx * d, sy + dy * d, W_L);
    put(sx + dx * d + nx * 0.8, sy + dy * d + ny * 0.8, W_M);
  }
  // 머리: 자루 방향으로 ±HW, 수직으로 ±HL
  const hx = sx + dx * REACH, hy = sy + dy * REACH;
  for (let y = Math.floor(hy - 6); y <= Math.ceil(hy + 6); y++)
    for (let x = Math.floor(hx - 6); x <= Math.ceil(hx + 6); x++) {
      const u = (x + 0.5 - hx) * dx + (y + 0.5 - hy) * dy, v = (x + 0.5 - hx) * nx + (y + 0.5 - hy) * ny;
      if (Math.abs(u) > HW || Math.abs(v) > HL) continue;
      // 위쪽(u가 어깨에서 먼 쪽) 면이 밝고, 치는 면(v 끝)은 어둡다
      put(x, y, Math.abs(v) > HL - 0.9 ? K2 : u < -0.3 ? K5 : u > 0.6 ? K3 : K4);
    }
  // 외곽선
  for (const key of [...cells.keys()]) {
    const [x, y] = key.split(",").map(Number);
    for (const [ox, oy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
      const k2 = x + ox + "," + (y + oy);
      if (!cells.has(k2)) cells.set(k2, -1);
    }
  }
  for (const [key, c] of cells) {
    const [x, y] = key.split(",").map(Number);
    p.px(x, y, c === -1 ? K0 : c);
  }
}

// 촉수 끝(쥔 자리)이 자루를 감싼다: 망치 위에 몸 색 덩어리를 한 번 더 얹는다
function fist(p, C, R) {
  const x = Math.round(R.gx), y = Math.round(R.gy);
  for (const [ox, oy, c] of [[0, -1, 5], [-1, 0, 4], [0, 0, 4], [1, 0, 4], [0, 1, 2], [-1, -1, 0], [1, -1, 0], [-2, 0, 0], [2, 0, 0], [-1, 1, 0], [1, 1, 0], [0, 2, 0], [0, -2, 0]])
    p.px(x + ox, y + oy, C[c]);
}

// 잔상: 빠르게 내려오는 프레임에 망치 머리가 지나온 호를 옅은 쇳빛 점으로
function smear(p, R, P) {
  if (P.f !== 10) return;
  const a1 = R.a, a9 = R.a - KEYS[10].ang + KEYS[9].ang;
  for (let k = 1; k <= 6; k++) {
    const a = lerp(a1, a9, k / 7), r = REACH + (k % 2 ? 1 : -1) * 2;
    p.dot(R.sx + Math.cos(a) * r, R.sy + Math.sin(a) * r, k < 3 ? K4 : K3, 1 - k / 8);
  }
}

// 불꽃: 맞은 자리에서 세 개가 위·양옆으로 튄다. 두 프레임(0, 1)만
const SPARK_DIRS = [[-0.8, -0.6], [0.15, -1], [0.9, -0.45]];
function sparks(p, R, P, strike) {
  if (P.f > 1) return;
  const cx = R.hx, cy = BTOP - 0.5;
  const x0 = Math.round(cx), y0 = Math.round(cy);
  if (P.f === 0) {
    // 부딪힌 순간: 머리 양옆 블록 윗면에서 섬광 한 줄(망치 머리는 가리지 않는다)
    for (const sd of [-1, 1]) {
      p.px(x0 + sd * 3, y0, WHITE), p.px(x0 + sd * 4, y0, F_Y), p.px(x0 + sd * 5, y0, F_R), p.px(x0 + sd * 3, y0 - 1, F_O);
    }
    // 빛은 블록 윗면 높이에 두고 세기를 낮춘다(망치 머리가 빛에 묻히지 않게)
    p.glow(cx, cy + 1, 14, F_O, 0.32);
    for (const sd of [-1, 1]) p.glow(cx + sd * 3.5, cy, 4, F_Y, 0.4);
  } else p.glow(cx, cy - 2, 10, F_O, 0.2);
  SPARK_DIRS.forEach(([ux, uy], i) => {
    const jit = ((strike * 7 + i * 3) % 5) * 0.12, d = P.f === 0 ? 5 + jit * 4 : 9 + jit * 6, fall = P.f === 0 ? 0 : 1.5;
    const x = cx + ux * d, y = cy - 1 + uy * d + fall;
    // 머리(밝음)와 꼬리(속도 방향 반대로 한 칸)
    // 꼬리는 진한 주황·빨강이라 밝은 배경에서도 보인다
    p.px(Math.round(x), Math.round(y), P.f === 0 ? F_Y : F_O);
    p.px(Math.round(x - ux * 1.5), Math.round(y - uy * 1.5), P.f === 0 ? F_O : F_R);
    p.px(Math.round(x - ux * 3), Math.round(y - uy * 3), F_R);
    p.glow(x, y, 4, F_O, P.f === 0 ? 0.4 : 0.25);
  });
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1, R = rig(P);
  const g = GRID;
  block(p, P.f, puddleR(P));
  body(g, C, P);
  tendril(g, C, P, R);
  face(g, C, P);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);
  smear(p, R, P);
  hammer(p, R);
  fist(p, C, R);
  sparks(p, R, P, strikeOf(t));

  // 웅덩이에서 피어오르는 포자(왼쪽만: 오른쪽은 망치와 블록 자리)
  cycle(t, D, 3, o.seed * 13 + 1, (r) => r.range(1.4, 2.1), (ag, L, r, i) => {
    const k = ag / L;
    const x = -(P.W / 2 + r.range(2, 7) + r.range(2, 5) * ag) + Math.sin(ag * 1.8 + i * 1.7) * 1.5, y = -2 - r.range(6, 11) * ag - 2.5 * ag * ag;
    if (inside(P, x, y) || inside(P, x + 1, y)) return;
    const a = Math.min(1, k * 4) * Math.min(1, (1 - k) * 2.5), tw = 0.6 + 0.4 * Math.sin(ag * 6 + i * 2.3);
    p.dot(x, y, tw > 0.8 ? C[6] : C[5], a);
    p.glow(x, y, 5, C[5], 0.26 * a * tw);
  });
  // 빛(idle과 같다)
  const cx = P.lean * P.H * 0.4, cy = yb - P.H * 0.45, br = 0.92 + 0.08 * Math.sin((t / D) * TAU);
  p.glow(cx * 0.5, -13, 38, C[3], 0.2 * br);
  p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.14 * br);
  p.glow(cx, cy + 3, 12, C[5], 0.12);
  p.glow(0, -2, puddleR(P) * 1.3 + 5, C[4], 0.16);
}

const puddleR = (P) => P.W / 2 + 7;

export function drawBack(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t);
  // 웅덩이(idle과 같다)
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
