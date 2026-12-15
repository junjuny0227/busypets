// slime/juggling — 연출: 웅덩이 위 슬라임이 작은 슬라임 공 하나를 머리 위로 통통 튕긴다. 공이 머리에 떨어지면
// 몸이 눌렸다가 다시 밀어 올리고, 눈은 공을 따라 위를 본다. 공은 눈 달린 작은 슬라임이다. 12fps 반복(계획 3 Task 5).
//
// 몸·웅덩이는 art/fx/pets/slime/idle.js(pixelfx src/fx/critters/slime.js 기반, MIT, Copyright (c) 2026 Patch)와 같다.
// 웅덩이는 Sprite Fusion의 poison puddle(https://www.spritefusion.com/pixel-art-vfx/poison, MIT License,
// Copyright (c) 2026 Hugo Duprez)을 각색한 것이다.
//
// 몸 색(공 포함: 공도 같은 에이전트의 서브에이전트다)은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-slime/에 복사해 굽는다. import는 그 자리 기준이다.
import { fit, seg, TAU } from "../../core/index.js";
import { Grid, lnoise, spring } from "../critters/_lib.js";

export const meta = {
  name: "Slime juggling",
  desc: "A slime bounces a tiny slime ball off the top of its head: the ball lands, the body gives and pushes it back up, the eyes follow it.",
  tags: ["busypets", "slime", "juggling", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 2,
  loop: true,
  fps: 12,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  anchors: { head: [0, -31] },
};

const D = meta.duration;
const T = 1; // 공 한 번 튕기는 주기(초). 한 반복에 두 번
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-32, -48, 64, 50);
const BALL = new Grid(-12, -78, 24, 56);
const CONTACT = 0.25; // 공이 머리에 닿아 있는 시간(주기 비율, 12fps 세 프레임)
const APEX = 30; // 공이 머리에서 올라가는 높이(px)

// 튕기기 위상 u(0..1): 0..CONTACT 머리에 닿아 눌림, 그 뒤는 날아오름
const phase = (t) => ((t % T) + T) % T / T;

// 몸: 공이 떨어지면 눌리고(s < 0) 밀어 올릴 때 늘어난다(s > 0). 그 뒤 출렁임이 잦아든다
function pose(t) {
  const u = phase(t);
  let s;
  if (u < CONTACT) s = -0.17 * Math.sin((u / CONTACT) * Math.PI);
  else s = 0.09 * Math.sin(Math.min(1, (u - CONTACT) / 0.25) * Math.PI) + 0.03 * spring((u - CONTACT - 0.25) * T, 2.2, 5) * (u > CONTACT + 0.25);
  // 접촉 앞 마지막 순간에 살짝 위로 늘어나 공을 맞으러 간다
  if (u > 0.9) s += 0.03 * seg(u, 0.9, 1);
  const lean = 0.02 * Math.sin((t / D) * TAU);
  return { s, by: 0, lean, round: 0.1, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s) };
}

// 공 위치(머리 꼭대기 기준이 아니라 pivot 기준), 찌그러짐
function ball(t, P) {
  const u = phase(t), top = P.by - 1 - P.H;
  const r = 5;
  if (u < CONTACT) {
    // 머리에 얹혀 눌린다
    const k = Math.sin((u / CONTACT) * Math.PI);
    return { x: 0, y: top - r + 1 + k * 1.5, sx: 1 + 0.25 * k, sy: 1 - 0.25 * k, look: 0 };
  }
  const f = (u - CONTACT) / (1 - CONTACT); // 0 → 1 비행
  const h = 4 * f * (1 - f); // 포물선
  const vy = 1 - 2 * f; // + 오름, - 내림
  const stretch = 0.18 * Math.abs(vy) ** 2;
  // 두 번째 튕김은 반대쪽으로 살짝 흔들린다
  const side = Math.floor(((t % D) + D) % D / T) ? -1 : 1;
  return { x: side * Math.sin(f * Math.PI) * 1.5, y: top - r + 1 - h * APEX, sx: 1 - stretch * 0.6, sy: 1 + stretch, look: f };
}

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

// 눈: 공을 따라 위를 본다. look 0(머리 위) .. 1(꼭대기)에 따라 눈이 0–2px 위로 간다.
// 공이 머리를 가장 세게 누르는 순간(squint)에는 눈을 질끈 감는다(가로 2px)
function face(g, C, P, look, squint) {
  const yb = P.by - 1, ev = 0.47, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.16)), xc = Math.round(P.lean * ev * P.H);
  const up = Math.round(Math.min(1, look * 1.6) * 2), eh = 4;
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0);
    if (squint) {
      // > < 모양: 3px 꺾쇠
      const a = side < 0 ? x : x + 1, b = side < 0 ? x + 1 : x;
      g.set(a, ey - 1, C[0]); g.set(b, ey, C[0]); g.set(a, ey + 1, C[0]);
      continue;
    }
    const top = ey + 2 - eh - up;
    for (let k = 0; k < eh; k++) g.set(x, top + k, C[0]), g.set(x + 1, top + k, C[0]);
    g.set(x + (side > 0 ? 0 : 1), top, C[6]);
  }
  const my = Math.round(yb - P.H * 0.31);
  g.set(xc, my, C[1]), g.set(xc - 1, my, C[1]);
  if (up >= 2) g.set(xc, my + 1, C[1]), g.set(xc - 1, my + 1, C[1]); // 높이 올라간 공을 보며 입을 "o"로
}

// 작은 슬라임 공: 아래가 살짝 평평한 젤리 방울, 왼쪽 위 반사광, 눈 두 점
function drawBall(p, C, B) {
  const g = BALL, rx = 6 * B.sx, ry = 5.2 * B.sy, cx = B.x, cy = B.y;
  const inB = (x, y) => {
    const dx = (x - cx) / rx, dy = (y - cy) / ry;
    return dx * dx + (dy > 0 ? dy * dy * 1.25 : dy * dy) <= 1;
  };
  g.clear();
  g.shade(cx - rx - 1, cy - ry - 1, cx + rx + 1, cy + ry + 1, (x, y, o) => {
    if (!inB(x, y)) return 0;
    // 공은 몸 위에 겹치므로 불투명이다(반투명이면 몸 색과 섞여 팔레트 밖 색이 된다)
    o.a = 1;
    let i = 4;
    if (!inB(x + 1.4, y + 1.6)) (i = 3), (o.a = 1);
    if (!inB(x - 1.2, y - 1.4) && x < cx + 0.5) (i = 5), (o.a = 1);
    return C[i];
  });
  g.set(Math.round(cx - rx * 0.5), Math.round(cy - ry * 0.5), C[6]);
  // 눈: 세로 2px 두 개(1배율에서 "얼굴"로 읽히는 최소 크기)
  const ey = Math.round(cy - 0.2), ex = Math.round(cx);
  for (const dx of [-2, 2]) g.set(ex + dx - (dx > 0 ? 1 : 0), ey, C[0]), g.set(ex + dx - (dx > 0 ? 1 : 0), ey + 1, C[0]);
  g.outline(C[0]);
  g.draw(p);
  p.glow(cx, cy, 9, C[5], 0.22);
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1, B = ball(t, P);
  const g = GRID;
  body(g, C, P);
  const u0 = phase(t);
  face(g, C, P, B.look, u0 > CONTACT * 0.3 && u0 < CONTACT * 0.75);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);
  drawBall(p, C, B);

  // 공이 머리에 닿는 순간: 양옆으로 튀는 젤리 방울 둘(2px, 두 프레임만)
  const u = phase(t);
  if (u > 0.02 && u < CONTACT * 0.9) {
    const k = u / (CONTACT * 0.9), y = Math.round(yb - P.H - 2 - k * 3);
    for (const s of [-1, 1]) {
      const x = Math.round(s * (7 + k * 5));
      p.dot(x, y, C[6], 1); p.dot(x + s, y + 1, C[5], 1);
      p.glow(x, y, 4, C[5], 0.2);
    }
  }
  const br = 0.92 + 0.08 * Math.sin((t / T) * TAU);
  const cx = P.lean * P.H * 0.4, cy = yb - P.H * 0.45;
  p.glow(0, -13, 38, C[3], 0.2 * br);
  p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.14 * br);
  p.glow(cx, cy + 3, 12, C[5], 0.12);
  p.glow(0, -2, puddleR(P) * 1.3 + 5, C[4], 0.16);
}

const puddleR = (P) => W0 / 2 + 7;

export function drawBack(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t);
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
}
