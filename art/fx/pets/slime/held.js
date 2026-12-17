// slime/held — 연출: 마우스가 정수리를 집어 들어 올린 슬라임. 집힌 꼭대기가 뾰족하게 늘어나고 몸은 아래로 처진
// 물방울 모양으로 매달려 좌우로 천천히 흔들린다(아랫부분이 한 박자 늦게 따라온다). 눈은 동그랗게 떠서 위를 보고
// 입은 작게 "o" — 놀랐지만 괜찮은 얼굴. 바닥 끝에 물방울이 맺혔다 다시 몸으로 돌아간다. 12fps 반복.
// 초안(사용자 승인 전, 2026-12-17 사용자 결정: 드래그하는 동안 보이는 상태). 감전(shocked)과 달리 뼈·번쩍임은 없다.
//
// 몸 음영과 눈은 art/fx/pets/slime/idle.js(pixelfx src/fx/critters/slime.js 각색, MIT, Copyright (c) 2026 Patch)의 것을
// 매달린 몸 모양에 맞게 옮겼다. 웅덩이는 들려 있으므로 그리지 않는다.
//
// 몸 색은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다(계획 3 Global Constraints).
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-slime/에 복사해 굽는다. import는 그 자리 기준이다.
import { fit, ease, lerp, hex, TAU } from "../../core/index.js";
import { Grid } from "../critters/_lib.js";

const D = 2.5;
// 매달린 몸: 아래 둥근 덩이(너비 W, 높이 H의 아래 VB 부분) 위로 꼭대기(집힌 곳)까지 좁아지는 목
const W0 = 32, H0 = 42, VB = 0.42;
// 프레임 0의 몸 가장 아래 줄 = -1(idle과 같은 발 자리). 꼭대기(집힌 점)는 모든 프레임에서 이 자리에 고정된다
const STRETCH0 = 0.035;
const TOP = -1 - Math.round(H0 * (1 + STRETCH0)) - 1;
const SWAY = 4.5, LAG = 1.1;
// prop_colors(pet.toml): 흔들림 선, 식은땀 방울(속·테·반짝)
const K3 = hex("#7d8296"), DROP = hex("#bfe6ff"), DROP_EDGE = hex("#3b7bd4"), WHITE = hex("#ffffff");
const BLINK = [1.62, 1.8];

export const meta = {
  name: "Slime held",
  desc: "Picked up by the top of its head, the slime hangs like a drop and sways gently; wide eyes look up, a small o mouth, a drip forms and is pulled back.",
  tags: ["busypets", "slime", "held", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: D,
  loop: true,
  fps: 12,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  // pivot(발바닥 중앙) 기준. head = 머리 위 이펙트 자리, grab = 마우스가 집은 점(정수리, 모든 프레임에서 같다)
  anchors: { head: [0, TOP - 3], grab: [0, TOP] },
};

const GRID = new Grid(-32, -64, 64, 70);

function pose(t) {
  const ph = (t / D) * TAU;
  // 흔들림 가운데(빠를 때) 가장 길고 양 끝에서 조금 줄어든다
  const st = STRETCH0 * Math.cos(2 * ph);
  const H = H0 * (1 + st), W = W0 / Math.sqrt(1 + st);
  return { ph, H, W, bottom: TOP + 1 + H };
}

// 높이 v(0 바닥 .. 1 꼭대기)에서 몸 가운데의 가로 옮김: 꼭대기는 고정, 아래로 갈수록 크게, 한 박자 늦게
const offAt = (P, v) => SWAY * (1 - v) ** 1.2 * Math.sin(P.ph + LAG * v);

// 높이 v에서 몸 너비의 절반
function halfW(v, P) {
  if (v < 0 || v > 1) return -1;
  const { W, H } = P;
  if (v < VB) {
    const q = (VB - v) / VB, hb = v * H, rc = 3;
    let hw = (W / 2) * Math.sqrt(Math.max(0, 1 - q * q * q * 0.9));
    if (hb < rc) hw -= rc - Math.sqrt(rc * rc - (rc - hb) ** 2);
    return hw;
  }
  // 어깨에서 꼭대기로 좁아진다: 위쪽은 집혀서 가늘게 늘어난 꼭지
  const q = (v - VB) / (1 - VB);
  return Math.max(1, (W / 2) * (1 - q) ** 1.7 + 1.4 * q);
}

const inside = (P, x, y) => {
  const v = (P.bottom - y) / P.H, hw = halfW(v, P);
  return hw >= 0 && Math.abs(x - offAt(P, v)) <= hw;
};

// 젤리 음영(idle.js의 body와 같은 규칙): 왼쪽 위 광원 둘레 밝은 면, 바닥에 고인 빛, 오른쪽 아래 그늘, 왼쪽 위 광택 줄
function body(g, C, P) {
  const yb = P.bottom, half = P.W / 2 + 6;
  const vc = 0.3, cx = offAt(P, vc), cy = yb - P.H * vc, lx = cx - P.W * 0.26, ly = cy - P.H * 0.2;
  const lit = (x, y, k) => ((x - lx) / (P.W * 0.42 * k)) ** 2 + ((y - ly) / (P.H * 0.34 * k)) ** 2 <= 1 && inside(P, x, y);
  g.clear();
  g.shade(-half, TOP, half, yb + 1, (x, y, o) => {
    if (!inside(P, x, y)) return 0;
    o.t = 1;
    o.a = 0.92;
    let i = lit(x, y, 0.36) ? 5 : lit(x, y, 0.75) ? 4 : 3;
    const v = (yb - y) / P.H, mx = offAt(P, v);
    const pool = Math.abs(x - mx) < (P.W / 2) * (0.75 - v * 1.4);
    if (v < 0.25 && pool && inside(P, x, y + 1.4)) i = !inside(P, x, y + 2.4) ? 5 : v < 0.15 ? 4 : i;
    if (!inside(P, x + 2, y + 2.4)) (i = 2), (o.a = 1);
    // 왼쪽 윤곽을 따라 광택 줄(어깨 쪽)
    if (!inside(P, x - 1.6, y - 0.6) && inside(P, x - 0.6, y) && v > 0.3 && v < 0.62) (i = v > 0.4 && v < 0.55 ? 6 : 5), (o.a = 1);
    if (i === 2 && inside(P, x + 1, y + 1.2) && !inside(P, x + 2, y + 2.4) && v < 0.3 && x > mx + P.W * 0.15) i = 4;
    return C[i];
  });
  // 반사점
  const hx = Math.round(cx - P.W * 0.3), hy = Math.round(cy - P.H * 0.16);
  if (inside(P, hx - 1, hy) && inside(P, hx + 1, hy + 1)) g.set(hx, hy, C[6]), g.set(hx, hy + 1, C[5]);
  // 집힌 꼭지: 가장 위 두 줄은 밝게(당겨진 젤리가 얇아져 빛이 비친다)
  for (let y = TOP; y <= TOP + 2; y++) for (let x = -2; x <= 2; x++) if (inside(P, x + 0.5, y + 0.5)) g.set(x, y, y === TOP ? C[5] : C[4]);
}

// 눈: 놀라서 동그랗게 뜬 둥근 눈(3×4, 반짝 점 하나)과 그 위로 올라간 눈썹. 한 번 깜빡인다. 입은 작은 o
function face(g, C, P, t) {
  const yb = P.bottom, ev = 0.33, ey = Math.round(yb - P.H * ev), ex = Math.max(4, Math.round(P.W * 0.2)), xc = Math.round(offAt(P, ev));
  const blink = t >= BLINK[0] && t < BLINK[1];
  for (const side of [-1, 1]) {
    const x = xc + side * ex - 1; // 눈 가운데 열 = x + 1
    // 눈썹: 눈 위로 한 칸 띄우고, 바깥쪽이 한 칸 낮다
    g.set(x + (side < 0 ? 0 : 2), ey - 4, C[0]), g.set(x + 1, ey - 5, C[0]), g.set(x + (side < 0 ? 2 : 0), ey - 5, C[0]);
    if (blink) {
      g.set(x, ey, C[0]); g.set(x + 1, ey, C[0]); g.set(x + 2, ey, C[0]);
      continue;
    }
    g.set(x + 1, ey - 2, C[0]);
    g.set(x, ey - 1, C[0]), g.set(x + 1, ey - 1, C[6]), g.set(x + 2, ey - 1, C[0]);
    g.set(x, ey, C[0]), g.set(x + 1, ey, C[0]), g.set(x + 2, ey, C[0]);
    g.set(x + 1, ey + 1, C[0]);
  }
  const my = Math.round(yb - P.H * 0.17), mx = Math.round(offAt(P, 0.17));
  g.set(mx - 1, my, C[1]), g.set(mx, my, C[0]);
  g.set(mx - 1, my + 1, C[0]), g.set(mx, my + 1, C[0]);
}

// 바닥 끝에 물방울이 맺혀 늘어났다가 몸으로 다시 빨려 들어간다(프레임 0에는 없다)
const DRIP = [0.5, 1.7];
function drip(g, C, P, t) {
  if (t < DRIP[0] || t >= DRIP[1]) return 0;
  const u = (t - DRIP[0]) / (DRIP[1] - DRIP[0]), k = u < 0.6 ? ease.outCubic(u / 0.6) : 1 - ease.inCubic((u - 0.6) / 0.4);
  const len = Math.round(lerp(0, 4, k));
  if (len < 1) return 0;
  const x = Math.round(offAt(P, 0) + 2), y0 = Math.round(P.bottom);
  for (let i = 0; i < len; i++) g.set(x, y0 + i, i === len - 1 ? C[4] : C[3], 0.92, 1);
  if (len >= 3) g.set(x - 1, y0 + len - 1, C[3], 0.92, 1), g.set(x - 1, y0 + len - 2, C[5], 1, 1);
  return len;
}

// 흔들림 선: 몸 아래쪽이 빠르게 지나갈 때(흔들림 가운데) 지나온 쪽에 짧은 호 두 줄
function swish(p, P) {
  const vel = Math.cos(P.ph);
  if (Math.abs(vel) < 0.55) return;
  const side = vel > 0 ? -1 : 1, n = Math.abs(vel) > 0.85 ? 2 : 1;
  for (let j = 0; j < n; j++) {
    const y0 = Math.round(P.bottom - P.H * (j ? 0.3 : 0.36)), y1 = Math.round(P.bottom - P.H * (j ? 0.1 : 0.05));
    for (let y = y0; y <= y1; y++) {
      const v = (P.bottom - y) / P.H, x = offAt(P, v) + side * (halfW(v, P) + 3 + j * 3);
      p.px(Math.round(x), y, K3);
    }
  }
}

// 식은땀 한 방울: 오른쪽 어깨 옆에 붙어 숨 쉬듯 조금 오르내린다(놀랐지만 괜찮다)
function sweat(p, P, t) {
  const v = 0.6, x = Math.round(offAt(P, v) + halfW(v, P) + 3), y = Math.round(P.bottom - v * P.H + Math.sin((t / D) * TAU * 2) * 0.6);
  const cells = [[0, -2, DROP_EDGE], [-1, -1, DROP_EDGE], [0, -1, DROP], [1, -1, DROP_EDGE], [-1, 0, DROP_EDGE], [0, 0, WHITE], [1, 0, DROP], [2, 0, DROP_EDGE], [-1, 1, DROP_EDGE], [0, 1, DROP], [1, 1, DROP], [2, 1, DROP_EDGE], [0, 2, DROP_EDGE], [1, 2, DROP_EDGE]];
  for (const [dx, dy, c] of cells) p.px(x + dx, y + dy, c);
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t);
  const g = GRID;
  body(g, C, P);
  face(g, C, P, t);
  drip(g, C, P, t);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < P.bottom - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);
  swish(p, P);
  sweat(p, P, t);

  // 빛: 몸이 비쳐 둘레 공기를 물들인다. 바닥 웅덩이가 없으니 아래 빛은 없다
  const vc = 0.3, cx = offAt(P, vc), cy = P.bottom - P.H * vc, br = 0.92 + 0.08 * Math.cos(2 * P.ph);
  p.glow(cx * 0.6, cy - 6, 34, C[3], 0.18 * br);
  p.glow(cx, cy, 18 + P.W * 0.3, C[4], 0.14 * br);
  p.glow(cx, cy + 3, 11, C[5], 0.1);
  p.glow(0, TOP + 1, 6, C[5], 0.14);
}
