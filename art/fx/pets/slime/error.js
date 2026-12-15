// slime/error — 연출: 납작하게 찌그러진 채 출렁이고, 눈은 X로 풀리고, 머리 위로 별 세 개가 빙글 돈다.
// 24fps 반복(렌더러가 3초 동안 재생, 계획 3 Task 6). 몸은 회전시키지 않는다(프레임 밖으로 잘린다). 찌그러짐은
// squash(너비는 늘고 높이는 준다)로만 표현한다.
//
// 몸·웅덩이·포자는 slime/idle(art/fx/pets/slime/idle.js)과 같다. idle은 pixelfx src/fx/critters/slime.js(MIT,
// Copyright (c) 2026 Patch)를 고친 것이고, 웅덩이는 Sprite Fusion의 poison puddle
// (https://www.spritefusion.com/pixel-art-vfx/poison, MIT License, Copyright (c) 2026 Hugo Duprez)을 각색한 것이다.
// 별 고리는 공용 이펙트 dizzy(art/fx/effects/dizzy.js)와 모양·색·박자가 같다(pixelfx src/fx/status/stunned.js 각색,
// 별 그리기는 pixelfx src/fx/status/_lib.js의 icon·bitmap).
//
// 몸 색은 모두 options.palette(7색)에서, 별 색은 pet.toml prop_colors(#ff7a1f, #ffb42e, #ffe14d, #ffffff, #7a4a2a)에서
// 가져온다. 빛은 glow()로 light 버퍼에만 넣는다(계획 3 Global Constraints).
import { fit, seg, ease, lerp, cycle, hex, rand, sparkle, TAU } from "../../core/index.js";
import { Grid, lnoise } from "../critters/_lib.js";
import { icon, bitmap } from "../status/_lib.js";

export const meta = {
  name: "Slime error",
  desc: "The slime is squashed flat and wobbles, its eyes turned to little Xs, while three yellow stars circle on a tilted ring above its head.",
  tags: ["busypets", "slime", "error", "dizzy", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 1.5,
  loop: true,
  fps: 24,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  // 찌그러진 몸 위. 별 고리(dizzy)는 이 자리에서 6px 위가 가운데다
  anchors: { head: [0, -23] },
};

const D = meta.duration, N = 3;
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-32, -48, 64, 50);
// 별 색: 진한 주황, 주황, 노랑, 흰색, 외곽선(prop_colors)
const STARC = ["#ff7a1f", "#ffb42e", "#ffe14d", "#ffffff", "#7a4a2a"].map(hex);
const RING = { cy: meta.anchors.head[1] - 6, rx: 13, ry: 3.5 };

// 납작하게 눌린 채(s ≈ -0.3) 두 번 출렁인다. 기울이거나 돌리지 않는다
function pose(t) {
  const ph = (t / D) * TAU;
  const s = -0.3 + 0.045 * Math.sin(ph * 2) + 0.015 * Math.sin(ph * 4 + 0.8);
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

// 눈: 작은 X 두 개. 입: 구불구불한 선
function face(g, C, P) {
  const yb = P.by - 1, ey = Math.round(yb - P.H * 0.5), ex = Math.max(4, Math.round(P.W * 0.17));
  for (const side of [-1, 1]) {
    const x = side * ex;
    for (const [dx, dy] of [[-1, -1], [1, -1], [0, 0], [-1, 1], [1, 1]]) g.set(x + dx, ey + dy, C[0]);
  }
  const my = Math.round(yb - P.H * 0.22);
  for (let x = -3; x <= 2; x++) g.set(x, my - ((x + 3) % 2), C[1]);
}

// 작은 크기에서 돌리면 뭉개지므로 별은 돌리지 않고 깨끗한 비트맵 두 벌(앞 7px, 뒤 5px)을 쓴다
const STAR7 = ["...#...", "..###..", "#######", ".#####.", "..###..", ".##.##.", ".#...#."];
const STAR5 = ["..#..", ".###.", "#####", ".###.", ".#.#."];

/**
 * 고리 위 별 N개를 그린다. layer: "back"(뒤쪽 반) | "front"(앞쪽 반). (cx, cy) = 고리 가운데, rx·ry = 고리 반지름.
 * C = [진한 주황, 주황, 노랑, 흰색, 외곽선]. 한 주기(D)에 한 바퀴 돈다.
 */
function ring(p, t, C, cx, cy, rx, ry, layer, seed = 1) {
  const far = layer === "back";
  for (let i = 0; i < N; i++) {
    const th = TAU * (t / D + i / N), s = Math.sin(th), near = s >= 0;
    if (near === far) continue;
    const x = cx + Math.cos(th) * rx, y = cy + s * ry, depth = 0.5 + 0.5 * s;
    // 지나온 자리에 남는 반짝이 꼬리
    for (let k = 1; k <= 7; k++) {
      const tk = th - k * 0.14, sk = Math.sin(tk);
      if (sk >= 0 === far || rand(seed, i, k, Math.floor((t / D) * 24)) < 0.3) continue;
      p.dot(cx + Math.cos(tk) * rx, cy + sk * ry, k < 3 ? C[2] : C[1], (1.15 - k / 8) * (far ? 0.6 : 1));
    }
    // 앞 별: 노란 속에 주황 그림자, 가운데 흰 점. 7px 별은 거의 모두 가장자리라 icon의 밝은 면(흰색)을 쓰면 속이 빈다
    if (depth > 0.5) icon(p, x, y - 1, 5, bitmap(STAR7), [C[4], C[1], C[2], C[2]]), p.px(x, y - 1, C[3]);
    else icon(p, x, y - 1, 4, bitmap(STAR5), [0, C[0], C[1], C[2]]);
    // 빛은 별 둘레에만 약하게(세면 별 속이 하얗게 날아가 밝은 배경에서 속 빈 별로 보인다)
    p.glow(x, y - 1, 10 + 4 * depth, C[1], 0.08 + 0.14 * depth);
    // 앞을 지날 때 가운데가 반짝인다
    if (!far && depth > 0.92) sparkle(p, x, y - 1, 1, C[3], C[2], 0.2);
  }
}


export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1;
  const g = GRID;
  body(g, C, P);
  face(g, C, P);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);

  // 별 고리의 앞쪽 반(뒤쪽 반은 drawBack에서 몸 뒤에)
  ring(p, t, STARC, 0, RING.cy, RING.rx, RING.ry, "front", o.seed);
  p.glow(0, RING.cy, 18, STARC[1], 0.12);

  // 웅덩이에서 피어오르는 포자(idle과 같고, 조금 적다)
  cycle(t, D, 3, o.seed * 13 + 1, (r) => r.range(1.2, 1.5), (ag, L, r, i) => {
    const side = i % 2 ? 1 : -1, k = ag / L;
    const x = side * (P.W / 2 + r.range(2, 7) + r.range(2, 5) * ag) + Math.sin(ag * 1.8 + i * 1.7) * 1.5, y = -2 - r.range(6, 11) * ag - 2.5 * ag * ag;
    if (inside(P, x, y) || inside(P, x + 1, y)) return;
    const a = Math.min(1, k * 4) * Math.min(1, (1 - k) * 2.5), tw = 0.6 + 0.4 * Math.sin(ag * 6 + i * 2.3);
    p.dot(x, y, tw > 0.8 ? C[6] : C[5], a);
    p.glow(x, y, 5, C[5], 0.22 * a * tw);
  });
  // 빛: idle보다 어둡다(풀이 죽었다)
  const cy = yb - P.H * 0.45;
  p.glow(0, -10, 36, C[3], 0.13);
  p.glow(0, cy, 18 + P.W * 0.3, C[4], 0.09);
  p.glow(0, -2, puddleR(P) * 1.3 + 5, C[4], 0.12);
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
  // 별 고리의 뒤쪽 반: 몸 뒤로 돌아간다
  ring(p, t, STARC, 0, RING.cy, RING.rx, RING.ry, "back", o.seed);
}
