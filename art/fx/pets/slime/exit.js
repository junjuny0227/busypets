// slime/exit — 연출: 몸이 부풀었다가 펑 하고 사라진다(poof 이펙트와 함께 쓴다). 30fps 한 번(계획 3 Task 3).
//
// idle 모습에서 웅덩이를 빨아들이며 풍선처럼 둥글게 부풀고(점점 떨리며 눈을 질끈 감고 안에서 빛이 차오른다),
// 펑: 한 프레임 밝게 터지고 젤리 조각이 사방으로 튀어 떨어지며 작아져 사라진다. 마지막 프레임은 완전히 비어 있다.
// 몸이 터지는 프레임을 meta.sheet.pop_frame에 적는다. 렌더러는 그 프레임에 poof 이펙트(effects.toml, anchor feet)를 함께
// 틀면 연기와 별 부스러기가 터지는 순간에 맞는다.
//
// 몸·얼굴·웅덩이는 art/fx/pets/slime/idle.js와 같은 코드다. 웅덩이는 Sprite Fusion의 poison puddle
// (https://www.spritefusion.com/pixel-art-vfx/poison, MIT License, Copyright (c) 2026 Hugo Duprez)을 각색한 것이다.
// 튀는 조각은 pixelfx src/fx/critters/slime.js(MIT, Copyright (c) 2026 Patch)의 물방울 그리기를 가져왔다.
//
// 몸 색은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다(계획 3 Global Constraints).
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-slime/에 복사해 굽는다. import는 그 자리 기준이다.
import { fit, seg, ease, lerp, smooth, rng, fly, TAU } from "../../core/index.js";
import { Grid, lnoise } from "../critters/_lib.js";

const FPS = 30, T_POP = 0.5;

export const meta = {
  name: "Slime exit",
  desc: "The slime soaks up its puddle and swells round like a balloon, trembling with its eyes squeezed shut and light welling up inside, then pops and its jelly bits scatter away.",
  tags: ["busypets", "slime", "exit", "despawn", "one-shot"],
  size: [96, 80],
  origin: [48, 72],
  duration: 0.9,
  loop: false,
  fps: FPS,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  anchors: { head: [0, -31] },
  sheet: { pop_frame: Math.round(T_POP * FPS) },
};

const D = meta.duration, DI = 2.5; // DI = idle 반복 길이
const T_SWELL = 0.08, NBIT = 9, G = 1400;
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-36, -62, 72, 64);

// idle.js의 숨쉬기
function breath(ti) {
  const ph = (ti / DI) * TAU;
  return { s: 0.055 * Math.sin(ph) + 0.012 * Math.sin(ph * 2 + 0.6), lean: 0.035 * Math.sin(ph + 1.1) };
}

// 부풀기: u = 0..1(T_SWELL..T_POP). 크기와 둥글기가 커지고, 끝으로 갈수록 빠르게 떤다
function pose(t) {
  const b = breath(t), u = seg(t, T_SWELL, T_POP), e = ease.inQuad(u);
  const sc = 1 + 0.42 * e;
  const s = b.s * (1 - u) + 0.06 * e + 0.035 * Math.sin(t * TAU * 15) * smooth(0.3, 1, u);
  const lean = b.lean * (1 - u) + 0.04 * Math.sin(t * TAU * 11) * smooth(0.5, 1, u);
  return { s, by: 0, lean, round: 0.1 + 0.7 * e, u, W: (sc * W0) / Math.sqrt(1 + s), H: sc * H0 * (1 + s), Wr: W0 / Math.sqrt(1 + b.s) };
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

// 눈: idle 눈에서 점점 가늘어져 질끈 감고(> <), 볼을 부풀린 입
function face(g, C, P, t) {
  const yb = P.by - 1, ev = 0.47, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.16)), xc = Math.round(P.lean * ev * P.H);
  const shut = P.u > 0.6, eh = Math.max(1, Math.round(4 - 3 * seg(P.u, 0.05, 0.55)));
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0);
    if (shut) {
      const a = side < 0 ? 0 : 1, b = 1 - a;
      g.set(x + a, ey - 1, C[0]); g.set(x + b, ey, C[0]); g.set(x + a, ey + 1, C[0]);
      continue;
    }
    const top = ey + 2 - eh;
    for (let k = 0; k < eh; k++) g.set(x, top + k, C[0]), g.set(x + 1, top + k, C[0]);
    if (eh >= 2) g.set(x, top, C[6]);
  }
  const my = Math.round(yb - P.H * 0.31);
  // 볼을 부풀려 입을 꾹 다문다: 가운데가 짧아진다
  if (P.u < 0.4) g.set(xc, my, C[1]), g.set(xc - 1, my, C[1]);
  else g.set(xc, my, C[0]);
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

// 터질 때 튀는 젤리 조각: 몸 둘레에서 바깥으로 날아가 떨어지며 작아진다
function bit(i, o, age) {
  const r = rng(o.seed, i, 5), a = (i / NBIT) * TAU + r.range(-0.5, 0.5), sp = r.range(55, 140), cy = -20;
  const [x, y] = fly(Math.cos(a) * 12, cy + Math.sin(a) * 10, Math.cos(a) * sp * 0.8, Math.sin(a) * sp * 0.7 - 55, age, G, 0.6);
  const life = r.range(0.26, 0.38);
  // 바닥 아래로는 가지 않는다
  return { x: Math.max(-44, Math.min(44, x)), y: Math.min(y, -2), floor: y >= -2, k: 1 - age / life, size: r.chance(0.65) ? 3 : 2 };
}

const puddleR = (P) => lerp(P.Wr / 2 + 7, P.W / 2 - 2, ease.inOutSine(seg(P.u, 0, 0.7)));

export function draw(p, t, o) {
  const C = fit(o.palette, 7);
  if (t >= D - 1e-6) return;
  if (t < T_POP) {
    const P = pose(t), yb = P.by - 1;
    const g = GRID;
    body(g, C, P);
    face(g, C, P, t);
    g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
    putGrid(p, g);
    // 빛: idle 빛에서 안쪽 빛이 점점 차오른다
    const cx = P.lean * P.H * 0.4, cy = yb - P.H * 0.45, e = ease.inQuad(P.u);
    p.glow(cx * 0.5, -13, 38 + 10 * e, C[3], 0.2 + 0.1 * e);
    p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.14 + 0.2 * e);
    p.glow(cx, cy + 3, 12 + 6 * e, C[5], 0.12 + 0.4 * e);
    p.glow(0, -2, puddleR(P) * 1.3 + 5, C[4], 0.16 * (1 - P.u));
    return;
  }
  // 펑: 첫 프레임은 몸 크기의 밝은 원, 다음 프레임은 고리. 그 뒤로 조각만
  const age = t - T_POP, P = pose(T_POP - 1e-6), cy = -1 - P.H * 0.5;
  if (age < 1 / FPS) {
    p.ellipse(0, cy, P.W / 2 + 1, P.H / 2 + 1, C[5]);
    p.ellipse(0, cy, P.W / 2 - 3, P.H / 2 - 3, C[6]);
  } else if (age < 3 / FPS) {
    // 터진 자리에 남는 납작한 고리(점선): 1배율에서 딱딱한 원 테두리로 보이지 않게
    const k = (age - 1 / FPS) / (2 / FPS), rx = P.W / 2 - 2 + 7 * k, ry = rx * 0.72;
    for (let a = 0; a < TAU; a += 0.32) p.px(Math.cos(a) * rx, cy + Math.sin(a) * ry, k < 0.5 ? C[6] : C[5]);
  }
  for (let i = 0; i < NBIT; i++) {
    const b = bit(i, o, age);
    if (b.k <= 0 || age < 1 / FPS) continue;
    // 둥근 젤리 방울: 밝은 윗면, 어두운 아랫테두리. 작아지며 사라진다
    const x = Math.round(b.x), y = Math.round(b.y), n = b.k > 0.2 ? b.size : b.k > 0.07 ? 2 : 1;
    if (b.floor) {
      // 바닥에 떨어진 조각은 납작하게 퍼졌다가 스며든다
      p.px(x, -1, C[5]);
      if (n >= 2) p.px(x - 1, -1, C[4]), p.px(x + 1, -1, C[4]);
      p.px(x, 0, C[2]);
      p.glow(x, -1, 4, C[4], 0.25 * b.k);
      continue;
    }
    if (n >= 3) {
      p.px(x - 1, y, C[4]), p.px(x + 1, y, C[3]), p.px(x, y - 1, C[5]), p.px(x, y + 1, C[3]);
      p.px(x - 1, y + 1, C[1]), p.px(x + 1, y + 1, C[1]), p.px(x, y + 2, C[1]), p.px(x - 1, y - 1, C[1]), p.px(x + 1, y - 1, C[2]);
    } else if (n === 2) p.px(x + 1, y, C[4]), p.px(x, y + 1, C[2]), p.px(x + 1, y + 1, C[1]);
    p.px(x, y, n >= 2 ? C[6] : C[5]);
    p.glow(x, y, 4 + n, C[4], 0.3 * b.k);
  }
  const fl = Math.exp(-age * 14);
  if (fl > 0.01) p.glow(0, cy, 34, C[5], 0.7 * fl);
}

export function drawBack(p, t, o) {
  const C = fit(o.palette, 7);
  if (t >= T_POP) return;
  const P = pose(t);
  // 웅덩이(idle.js와 같다). 몸이 부풀며 빨아들여 줄어든다
  const R = puddleR(P), hp = Math.min(2.4, 0.9 + R * 0.06);
  if (R < P.W / 2 - 1) return;
  for (let x = Math.floor(-R); x <= Math.ceil(R); x++) {
    const d = Math.abs(x + 0.5) / R;
    if (d > 1) continue;
    const top = -1 - Math.round(Math.sqrt(1 - d * d) * hp);
    for (let y = top; y <= 0; y++) {
      let c = y === top ? C[5] : y === 0 ? C[2] : C[4];
      if (d > 0.88) c = y === top ? C[4] : C[3];
      if (y === top && d < 0.88) {
        const n = lnoise(t, DI, 3, x * 0.18, 3) + lnoise(t, DI, 2, x * 0.07, 4) * 0.6;
        if (n > 0.55) c = C[6];
      } else if (y === top + 1 && d < 0.8 && lnoise(t, DI, 2, x * 0.12, 5) > 0.3) c = C[5];
      p.px(x, y, c);
    }
    if (d > 0.96) p.px(x, top - 1, C[1]);
  }
}
