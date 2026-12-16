// slime/typing — 연출: 슬라임 옆에 작은 노트북(화면 빛 약하게)이 있고, 몸을 기울여 두 군데를 번갈아 톡톡 친다.
// 12fps 반복(계획 3 Task 4).
//
// 몸·웅덩이·빛은 art/fx/pets/slime/idle.js(pixelfx src/fx/critters/slime.js 각색, MIT, Copyright (c) 2026 Patch)와
// 같고, 웅덩이는 Sprite Fusion의 poison puddle(https://www.spritefusion.com/pixel-art-vfx/poison, MIT License,
// Copyright (c) 2026 Hugo Duprez)을 각색한 것이다. 몸 오른쪽에서 젤리 촉수 하나가 나와 노트북 키보드의 두 자리를
// 번갈아 두드리고, 한 번 쉬며 화면을 본다. 칠 때마다 몸이 살짝 눌리고 화면에 글자 점이 하나씩 켜진다.
//
// 몸 색은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다. 노트북은 pet.toml prop_colors
// (무채색, 화면 #bfe6ff)만 쓴다(에이전트 색으로 치환되지 않는다). 이 파일은 bake.mjs가
// art/.pixelfx/src/fx/busypets-slime/에 복사해 굽는다. import는 그 자리 기준이다.
import { fit, lerp, cycle, hex, ease, TAU } from "../../core/index.js";
import { Grid, lnoise } from "../critters/_lib.js";

export const meta = {
  name: "Slime typing",
  desc: "A small laptop sits beside the slime; it leans in and taps two keys in turn with a jelly tendril, pauses to read the dim screen, then types on.",
  tags: ["busypets", "slime", "typing", "loop"],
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

const D = meta.duration, F = 1 / 12;
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-32, -48, 64, 50);

// 노트북(prop_colors): 바닥에 놓인 키보드 판과, 뒤로 젖혀져 슬라임 쪽(왼쪽)을 보는 화면
const K0 = hex("#14151b"), K1 = hex("#2b2d38"), K2 = hex("#4a4e5e"), K3 = hex("#7d8296"), K4 = hex("#b9bdcb"), K5 = hex("#eceef4");
const SCREEN = hex("#bfe6ff"), WHITE = hex("#ffffff");
const DECK = [23, 37], KY = -4; // 키보드 판 x 범위, 키 윗면 y(촉수 끝이 닿는 줄)
const KEYS = [27, 32]; // 번갈아 치는 두 자리
// 치는 시각과 자리: 여섯 번 치고(0–1.25초), 0.5초 쉬며 화면을 본다
const TAPS = [0, 0.25, 0.5, 0.75, 1, 1.25].map((t, i) => [t, KEYS[i % 2]]);
const REST = 1.5, WIND = 2 - F; // 쉬기 시작, 다시 칠 준비(마지막 프레임)

// 촉수 끝 위치와 지금 누르고 있는지
function tip(t) {
  if (t >= WIND) return { x: KEYS[0], y: KY - 2, hit: -1 };
  if (t >= REST) {
    const u = (t - REST) / (WIND - REST);
    return { x: Math.round(lerp(KEYS[1], (KEYS[0] + KEYS[1]) / 2, ease.outCubic(Math.min(1, u * 2)))), y: KY - 4 - Math.round(Math.sin(u * Math.PI)), hit: -1 };
  }
  let n = 0;
  for (let i = 0; i < TAPS.length; i++) if (t >= TAPS[i][0] - 1e-6) n = i;
  const [tn, kx] = TAPS[n], dt = t - tn;
  if (dt < F) return { x: kx, y: KY, hit: n };
  if (dt < 2 * F) return { x: kx, y: KY - 2, hit: -1 };
  const nx = TAPS[n + 1]?.[1] ?? kx;
  return { x: Math.round((kx + nx) / 2), y: KY - 3, hit: -1 };
}

// 숨은 느리게, 칠 때 몸이 살짝 눌리고(squash) 노트북 쪽으로 기운다
function pose(t) {
  const ph = (t / D) * TAU, T = tip(t);
  const press = T.hit >= 0 ? 1 : T.y === KY - 2 ? 0.4 : 0;
  const s = 0.03 * Math.sin(ph) - 0.035 * press + (t >= REST && t < WIND ? 0.02 : 0);
  const lean = 0.075 + 0.012 * press + 0.01 * Math.sin(ph + 0.8);
  return { s, by: 0, lean, round: 0.1, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s), T };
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

// 촉수: 몸 오른쪽 옆구리에서 나와 위로 휘었다가 키에 닿는다. 몸과 같은 그리드에 그려 외곽선을 같이 두른다
function tendril(g, C, P) {
  const v = 0.4, sy = P.by - 1 - v * P.H, sx = P.lean * v * P.H + halfW(v, P) - 3, { x: tx, y: ty } = P.T;
  const mx = (sx + tx) / 2 + 1, my = Math.min(sy, ty) - 3;
  const cells = new Set();
  for (let k = 0; k <= 24; k++) {
    const u = k / 24, x = (1 - u) ** 2 * sx + 2 * (1 - u) * u * mx + u * u * tx, y = (1 - u) ** 2 * sy + 2 * (1 - u) * u * my + u * u * ty;
    const r = lerp(2.1, 0.9, u);
    for (let yy = Math.floor(y - r); yy <= Math.ceil(y + r); yy++)
      for (let xx = Math.floor(x - r); xx <= Math.ceil(x + r); xx++)
        if ((xx + 0.5 - x) ** 2 + (yy + 0.5 - y) ** 2 <= r * r && !inside(P, xx + 0.5, yy + 0.5)) cells.add(xx + "," + yy);
  }
  for (const key of cells) {
    const [x, y] = key.split(",").map(Number);
    // 윗면은 밝게, 아랫면은 어둡게, 끝은 반사점
    const up = !cells.has(x + "," + (y - 1)) && !inside(P, x + 0.5, y - 0.5), dn = !cells.has(x + "," + (y + 1));
    const c = Math.abs(x - tx) + Math.abs(y - ty) < 1.5 ? C[5] : up ? C[5] : dn ? C[2] : C[4];
    g.set(x, y, c, 1, 1);
  }
}

// 눈: 노트북 화면(오른쪽)을 본다. 쉬는 동안 한 번 깜빡인다. 입은 꼭 다문다
const BLINK = [1.67, 1.75];
function face(g, C, P, t) {
  const yb = P.by - 1, ev = 0.47, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.16)), xc = Math.round(P.lean * ev * P.H) + 2;
  const blink = t >= BLINK[0] && t < BLINK[1];
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0);
    if (blink) {
      g.set(x, ey + 1, C[0]); g.set(x + 1, ey + 1, C[0]);
      continue;
    }
    const top = ey - 1;
    for (let k = 0; k < 4; k++) g.set(x, top + k, C[0]), g.set(x + 1, top + k, C[0]);
    g.set(x + 1, top, C[6]);
    g.set(x, top + 3, C[2]);
  }
  const my = Math.round(yb - P.H * 0.31);
  g.set(xc, my, C[1]), g.set(xc + 1, my, C[1]);
}

// 노트북. 화면은 뒤로 젖혀진 판(바깥 테 K1, 안쪽 테 K2)이고 슬라임 쪽 면이 빛난다. 칠 때마다 화면 코드 줄이 한 줄 올라간다
const LINES = [3, 5, 2, 4, 5, 3]; // 친 순서대로 생기는 코드 줄의 길이(px). 한 바퀴의 칠 횟수(6)와 같은 개수
function laptop(p, t, T, R) {
  const typed = T.hit >= 0 ? T.hit + 1 : TAPS.filter(([tt]) => tt <= t + 1e-6).length;
  const xr = (y) => 39 + Math.round((-5 - y) * 0.25); // 화면 오른쪽(뒤) 테: 위로 갈수록 뒤로 젖혀진다
  for (let y = -5; y >= -17; y--) {
    const r = xr(y);
    p.px(r + 1, y, K0);
    p.px(r, y, K1);
    const rim = y === -5 || y === -17;
    for (let x = r - 7; x < r; x++) p.px(x, y, rim || x === r - 7 ? K2 : SCREEN);
  }
  // 화면 코드 줄: 칠 때마다 맨 아래에 새 줄이 생기고 위로 한 줄씩 밀린다. 줄 길이는 LINES를 돌아가며 쓰므로
  // 한 바퀴(여섯 번)를 치면 화면이 처음과 같아진다(반복 이음매 없음). 방금 친 줄 끝에는 하얀 커서
  for (let j = 0; j < 5; j++) {
    const i = (((typed - 1 - j) % LINES.length) + LINES.length) % LINES.length, y = -7 - j * 2, l = xr(y) - 6;
    for (let k = 0; k < LINES[i]; k++) p.px(l + k, y, K3);
    if (j === 0 && (T.hit >= 0 || Math.floor(t * 4) % 2 === 0)) p.px(l + LINES[i], y, T.hit >= 0 ? WHITE : K2);
  }
  // 키보드 판: 바닥 그림자(웅덩이 밖에만: 웅덩이 바닥 줄을 덮으면 발 위치 검사의 가운데가 틀어진다), 앞면, 윗면 두 줄(키 점)
  for (let x = DECK[0]; x <= DECK[1] + 2; x++) if (x > Math.ceil(R)) p.px(x, 0, K0);
  for (let x = DECK[0]; x <= DECK[1]; x++) p.px(x, -1, K1);
  for (let x = DECK[0]; x <= DECK[1]; x++) p.px(x, -2, x === DECK[0] ? K4 : x % 2 ? K2 : K3);
  for (let x = DECK[0] + 1; x <= DECK[1] + 1; x++) p.px(x, -3, x === DECK[0] + 1 ? K5 : x % 2 === 0 ? K2 : K4);
  // 눌린 키는 하얗게 빛난다
  if (T.hit >= 0) p.px(T.x, -3, WHITE), p.px(T.x, -2, K5);
  // 화면 빛: 몸 오른쪽을 약하게 물들인다. 칠 때 아주 조금 밝아진다
  p.glow(33, -11, 16, SCREEN, 0.1 + (T.hit >= 0 ? 0.04 : 0));
  p.glow(36, -11, 7, SCREEN, 0.12);
  if (T.hit >= 0) p.glow(T.x + 0.5, -3.5, 4, WHITE, 0.35);
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1;
  const g = GRID;
  body(g, C, P);
  tendril(g, C, P);
  face(g, C, P, t);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);
  laptop(p, t, P.T, puddleR(P));

  // 웅덩이에서 피어오르는 포자(왼쪽만: 오른쪽은 노트북 자리)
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
