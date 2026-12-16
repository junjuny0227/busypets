// slime/thinking — 연출: 슬라임이 위를 올려다보며 눈을 굴리고, 머리 위에 작은 생각 거품 세 개가 차례로 떠올랐다
// 사라진다. 12fps 반복(계획 3 Task 4).
//
// 몸·웅덩이·빛은 art/fx/pets/slime/idle.js(pixelfx src/fx/critters/slime.js 각색, MIT, Copyright (c) 2026 Patch)와
// 같고, 웅덩이는 Sprite Fusion의 poison puddle(https://www.spritefusion.com/pixel-art-vfx/poison, MIT License,
// Copyright (c) 2026 Hugo Duprez)을 각색한 것이다. 숨을 조금 느리게 쉬고, 눈을 위로 올려 굴리고, 입을 한쪽으로 다문다.
// 생각 거품은 art/fx/effects/think-bubble.js와 같은 그림이다(대체 규칙에서 idle + think-bubble로 그려도 같아 보이게).
//
// 몸 색은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다. 거품은 pet.toml prop_colors의
// 무채색만 쓴다(에이전트 색으로 치환되지 않는다). 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-slime/에 복사해
// 굽는다. import는 그 자리 기준이다.
import { fit, seg, ease, cycle, hex, TAU } from "../../core/index.js";
import { Grid, lnoise } from "../critters/_lib.js";

export const meta = {
  name: "Slime thinking",
  desc: "The slime looks up and rolls its eyes while three thought bubbles rise over its head one after another, the last a cloud with dots, then pop.",
  tags: ["busypets", "slime", "thinking", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 3,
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
const BLINK = [1.92, 2.08]; // 12fps에서 두 프레임

// 숨: idle보다 느리게(3초에 한 번). 생각 거품 쪽(오른쪽 위)으로 아주 살짝 기운다.
function pose(t) {
  const ph = (t / D) * TAU;
  const s = 0.05 * Math.sin(ph) + 0.01 * Math.sin(ph * 2 + 0.6);
  const lean = 0.03 + 0.02 * Math.sin(ph + 1.1);
  return { s, by: 0, lean, round: 0.1, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s) };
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

// 눈 굴리기: 왼쪽 위 → 가운데 → 오른쪽 위(거품 쪽)를 오래 보고 → 가운데 → 왼쪽 위. 처음과 끝이 같다(이음매 없음).
// [시각, 가로 칸] 계단. 12fps에서 한 칸씩 옮겨 굴리는 느낌을 낸다.
const ROLL = [[0, -1], [0.58, 0], [0.75, 1], [2.42, 0], [2.67, -1]];
const rollAt = (t) => ROLL.reduce((v, [k, x]) => (t >= k ? x : v), ROLL[0][1]);

// 눈: 위로 올려 뜬다. 한 번 깜빡인다. 입은 한쪽으로 다문다
function face(g, C, P, t) {
  const yb = P.by - 1, ev = 0.54, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.16)), xc = Math.round(P.lean * ev * P.H);
  const blink = t >= BLINK[0] && t < BLINK[1], rx = rollAt(t);
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0) + rx;
    if (blink) {
      g.set(x, ey + 1, C[0]); g.set(x + 1, ey + 1, C[0]);
      continue;
    }
    // 위로 올려 본 눈: 3칸 높이, 맨 위 줄 굴리는 쪽에 반사점
    const top = ey - 2;
    for (let k = 0; k < 3; k++) g.set(x, top + k, C[0]), g.set(x + 1, top + k, C[0]);
    g.set(rx >= 0 ? x : x + 1, top, C[6]);
    g.set(x + (rx >= 0 ? 1 : 0), top + 2, C[2]);
  }
  // 입: 오른쪽으로 치우친 짧은 줄, 끝이 한 칸 올라간다("음…")
  const my = Math.round(yb - P.H * 0.3);
  g.set(xc + 1, my, C[1]), g.set(xc + 2, my, C[1]), g.set(xc + 3, my - 1, C[1]);
}

// ---- 생각 거품(art/fx/effects/think-bubble.js와 같은 그림, 머리 앵커 (hx, hy) 기준) ----
// pet.toml prop_colors의 무채색: 외곽선, 그늘, 몸, 반사점, 점. 빛은 노트북 화면색으로 아주 약하게
const INK = hex("#4a4e5e"), SHADE = hex("#b9bdcb"), FILL = hex("#eceef4"), SHINE = hex("#ffffff"), DOT = hex("#2b2d38");
const GLOW = hex("#bfe6ff");
// 거품 셋: 작은 것 → 중간 → 구름. [나타나는 시각, 터지는 시각(12fps 프레임 바로 앞), 앵커 기준 중심 x, y, 반지름(0 = 구름)]
const BUBBLES = [
  [0.16, 2.16, 6, -4, 2.3],
  [0.41, 2.33, 11, -11, 3.2],
  [0.74, 2.49, 20, -23, 0],
];
const CLOUD = [[-5.6, 0.8, 4.2], [-1.6, -1.8, 4.8], [2.8, -1.4, 4.6], [6, 1, 3.8], [0, 2.2, 4.6]];
const DOTS = [1.08, 1.33, 1.58];
const POP = 2 / 12; // 터짐 두 프레임(터지는 시각은 프레임 바로 앞에 둔다)

// lumps([dx, dy, r] 원들의 합집합)를 크기 k로 그린다
function blob(p, cx, cy, k, lumps, glowK) {
  if (k <= 0.05) return;
  const L = lumps.map(([dx, dy, r]) => [cx + dx * k, cy + dy * k, r * k]);
  const inS = (x, y) => L.some(([X, Y, r]) => (x - X) ** 2 + (y - Y) ** 2 <= r * r);
  const x0 = Math.floor(Math.min(...L.map(([X, , r]) => X - r))) - 1, x1 = Math.ceil(Math.max(...L.map(([X, , r]) => X + r))) + 1;
  const y0 = Math.floor(Math.min(...L.map(([, Y, r]) => Y - r))) - 1, y1 = Math.ceil(Math.max(...L.map(([, Y, r]) => Y + r))) + 1;
  for (let y = y0; y <= y1; y++)
    for (let x = x0; x <= x1; x++) {
      const px = x + 0.5, py = y + 0.5;
      if (!inS(px, py)) continue;
      // 바깥에 닿은 칸은 외곽선, 오른쪽 아래 안쪽 테는 그늘, 왼쪽 위 안쪽 테는 반사
      const edge = !inS(px + 1, py) || !inS(px - 1, py) || !inS(px, py + 1) || !inS(px, py - 1);
      let c = FILL;
      if (edge) c = INK;
      else if (!inS(px + 1, py + 1) || !inS(px + 0.5, py + 1.5)) c = SHADE;
      else if (!inS(px - 1.2, py - 1.2)) c = SHINE;
      p.px(x, y, c);
    }
  p.glow(cx, cy, 6 + 6 * k * (lumps.length > 1 ? 1.4 : 0.6), GLOW, glowK);
}

// 거품 하나의 크기: 톡 부풀어 오르며(조금 넘쳤다 가라앉음) 나타나고, 터지기 전까지 그대로
function bubbleK(t, t0, t1) {
  if (t < t0 || t >= t1) return 0;
  return t < t0 + 0.25 ? ease.outBack(seg(t, t0, t0 + 0.25)) : 1;
}

function thoughts(p, t, hx, hy) {
  BUBBLES.forEach(([t0, t1, bx, by, r], i) => {
    // 떠오름: 나타날 때 3px 아래에서 올라오고, 떠 있는 동안 0–1px 오르내린다
    const rise = t < t0 + 0.33 ? 3 * (1 - ease.outCubic(seg(t, t0, t0 + 0.33))) : 0;
    const bob = Math.round(0.6 * Math.sin(((t - t0) / D) * TAU * 2 + i));
    const cx = hx + bx, cy = hy + by + Math.round(rise) + bob;
    if (t >= t1 && t < t1 + POP) {
      // 터짐: 두 프레임. 거품 테두리 자리에서 점 고리가 퍼지고, 둘째 프레임에는 반만 남아 흐려진다
      const q = seg(t, t1, t1 + POP), n = r ? 6 : 10, s = (r ? r + 0.8 : 7.5) * (1 + q * 0.7);
      for (let j = 0; j < n; j++) {
        if (q >= 0.5 && j % 2) continue;
        const a = (j / n) * TAU + i;
        // 흰 점과 외곽선 색 점을 섞어 어두운 배경과 밝은 배경 모두에서 보이게 한다
        p.px(Math.round(cx + Math.cos(a) * s), Math.round(cy + Math.sin(a) * s * 0.75), q >= 0.5 ? SHADE : j % 2 ? INK : SHINE);
      }
      p.glow(cx, cy, s * 2 + 4, GLOW, 0.12 * (1 - q));
      return;
    }
    const k = bubbleK(t, t0, t1);
    if (!k) return;
    // 둥근 거품은 픽셀 가운데에 중심을 둬야 홀수 지름의 동그라미가 된다(모서리에 두면 네모로 보인다)
    // 부풀 때도 동그라미로 보이는 반지름(3·5·7px 지름)만 쓴다. 중간 크기로 줄이면 네모나 마름모가 된다
    if (r) blob(p, cx + 0.5, cy + 0.5, 1, [[0, 0, [1.2, 2.3, 3.2].filter((v) => v <= r * k + 0.45).pop() ?? 1.2]], 0.05);
    // 구름도 처음 한 프레임은 작은 동그라미로 시작한다(작게 줄인 구름은 뾰족한 덩어리로 보인다)
    else if (k < 0.45) blob(p, cx + 0.5, cy + 0.5, 1, [[0, 0, 3.2]], 0.06);
    else blob(p, cx, cy, k, CLOUD, 0.09);
    if (!r && k >= 1) {
      // 구름 속 2×2 점 세 개(말줄임표)가 차례로 찍히고, 다 찍히면 하나씩 돌아가며 한 칸 뛴다
      DOTS.forEach((td, j) => {
        if (t < td) return;
        const hop = t >= DOTS[2] + 0.17 && Math.floor((t - DOTS[2] - 0.17) / 0.17) % 3 === j ? 1 : 0;
        p.rect(cx - 5 + j * 4, cy - hop, 2, 2, DOT);
      });
    }
  });
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1;
  const g = GRID;
  body(g, C, P);
  face(g, C, P, t);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);

  // 웅덩이에서 피어오르는 포자(왼쪽만: 오른쪽 위는 생각 거품 자리)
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

  thoughts(p, t, meta.anchors.head[0], meta.anchors.head[1]);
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
