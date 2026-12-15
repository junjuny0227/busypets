// slime/conducting — 연출: 웅덩이 위 슬라임이 몸 오른쪽으로 뻗은 작은 젤리 팔로 지휘봉을 쥐고 4박자로 흔든다.
// 박자마다 지휘봉 끝이 내려찍는 점(ictus)에 닿고 몸이 살짝 끄덕인다. 작은 슬라임은 그리지 않는다
// (렌더러가 mini를 서브에이전트 수만큼 오른쪽에 그린다). 12fps 반복(계획 3 Task 5).
// meta.pixelfx.beat_frames = 지휘봉 끝이 박자 점에 닿는 프레임(0, 6, 12, 18). mini의 착지 프레임과 같다.
//
// 몸·웅덩이는 art/fx/pets/slime/idle.js(pixelfx src/fx/critters/slime.js 기반, MIT, Copyright (c) 2026 Patch)와 같다.
// 웅덩이는 Sprite Fusion의 poison puddle(https://www.spritefusion.com/pixel-art-vfx/poison, MIT License,
// Copyright (c) 2026 Hugo Duprez)을 각색한 것이다.
//
// 몸 색은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다.
// 지휘봉은 소품 색(pet.toml prop_colors: 나무 손잡이, 흰 막대와 회색 그림자 줄)이라 에이전트 색으로 바뀌지 않는다.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-slime/에 복사해 굽는다. import는 그 자리 기준이다.
import { fit, hex, lerp, ease, TAU } from "../../core/index.js";
import { Grid, lnoise } from "../critters/_lib.js";

export const meta = {
  name: "Slime conducting",
  desc: "A slime conducts in four: a little jelly arm swings a baton, the tip snaps onto each beat and the body nods along.",
  tags: ["busypets", "slime", "conducting", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 2,
  loop: true,
  fps: 12,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  anchors: { head: [0, -31] },
  // 지휘봉 끝이 박자 점에 닿는 프레임(12fps, 박자 0.5초 = 6프레임)
  sheet: { beat_frames: [0, 6, 12, 18] },
};

// 소품 색(pet.toml prop_colors와 같은 값)
const WOOD_D = hex("#4a2c1a"), WOOD = hex("#7a4a2a"), WOOD_L = hex("#b07a44");
const STICK = hex("#eceef4"), SHADE = hex("#4a4e5e"), TIP = hex("#ffffff");

const D = meta.duration;
const BEAT = 0.5;
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-32, -48, 64, 50);

// 4박자 지휘(오른쪽에 선 오케스트라를 향해): 박자마다 지휘봉 끝이 아래로 내려찍고(ictus) 튀어 오른다.
// 1박은 가장 낮게, 4박 다음 튀어 오름이 가장 높다(다음 1박을 준비). 손은 박자마다 안쪽·바깥쪽으로 조금 옮긴다.
// 각도는 오른쪽 수평에서 잰 도(양수 = 아래, 음수 = 위)
// 박자 점도 수평 근처라 지휘봉이 옆에 선 mini들의 머리 위를 지난다
const ICTUS = [10, 0, 5, -6];
const REBOUND = [-44, -36, -54, -76];
const HAND_X = [0, -2, 3, 1];

// 지휘봉 각도(라디안)와 손 x 오프셋, 박자 번호 b, 박자 위상 q
function baton(t) {
  const bt = ((((t + 1e-6) % D) + D) % D) / BEAT, b = Math.floor(bt) % 4, q = bt - Math.floor(bt), n = (b + 1) % 4;
  let deg, hx;
  // 박자 점에서 빠르게 튀어 올라(0..0.35) 꼭대기에서 잠깐 머물고 가속하며 다음 박자 점으로 내려찍는다
  if (q < 0.35) {
    const k = ease.outCubic(q / 0.35);
    deg = lerp(ICTUS[b], REBOUND[b], k), hx = lerp(HAND_X[b], (HAND_X[b] + HAND_X[n]) / 2, k);
  } else {
    const k = ease.inCubic((q - 0.35) / 0.65);
    deg = lerp(REBOUND[b], ICTUS[n], k), hx = lerp((HAND_X[b] + HAND_X[n]) / 2, HAND_X[n], k);
  }
  return { ang: (deg * Math.PI) / 180, hx, b, q };
}

// 몸: 박자마다 작게 끄덕인다(박자 점에서 납작, 튀어 오를 때 늘어남). 지휘봉 쪽으로 살짝 기운다
function pose(t) {
  const q = ((((t + 1e-6) % BEAT) + BEAT) % BEAT) / BEAT; // 1e-6: i/fps가 박자 경계 바로 앞으로 떨어지지 않게
  const s = -0.06 * Math.exp(-q * 7) * Math.cos(q * 5) + 0.035 * Math.sin(q * Math.PI);
  const lean = 0.04 + 0.02 * Math.sin((t / D) * TAU);
  return { s, by: 0, lean, round: 0.1, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s) };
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

// 눈: 오케스트라(오른쪽) 쪽을 본다. 눈동자 반짝임이 오른쪽 위. 박자 점에서 입이 \"o\"
function face(g, C, P, onBeat) {
  const yb = P.by - 1, ev = 0.47, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.16)), xc = Math.round(P.lean * ev * P.H) + 1;
  const eh = 4;
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0), top = ey + 2 - eh;
    for (let k = 0; k < eh; k++) g.set(x, top + k, C[0]), g.set(x + 1, top + k, C[0]);
    g.set(x + 1, top, C[6]);
  }
  const my = Math.round(yb - P.H * 0.31);
  g.set(xc, my, C[1]), g.set(xc - 1, my, C[1]);
  if (onBeat) g.set(xc, my + 1, C[1]), g.set(xc - 1, my + 1, C[1]);
}

// 젤리 팔: 몸 오른쪽 옆구리에서 뻗은 굵은 관(반지름 2). 끝이 둥근 손이 되어 지휘봉 손잡이를 쥔다
function arm(g, C, P, hand) {
  const yb = P.by - 1, sx = P.lean * 0.5 * P.H + P.W * 0.36, sy = yb - P.H * 0.5;
  // 팔꿈치 없이 위로 휘는 젤리 팔: 중간점을 바깥 아래로 당겨 어깨에서 들어 올린 모양이 되게 한다
  const mx = lerp(sx, hand[0], 0.6) + 1, my = lerp(sy, hand[1], 0.35) + 1;
  g.tube([[sx - 3, sy + 1], [mx, my], hand], 2.1, C[3]);
  // 팔 윗면에 밝은 줄, 손등에 반사점
  for (let k = 0.35; k <= 0.85; k += 0.25) g.set(Math.round(lerp(sx, hand[0], k)), Math.round(lerp(sy, hand[1], k)) - 1, C[4]);
  g.set(Math.round(hand[0]) - 1, Math.round(hand[1]) - 1, C[5]);
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1;
  const B = baton(t), onBeat = B.q < 0.17;
  const hand = [Math.round(P.lean * P.H * 0.6 + P.W * 0.5 + 5 + B.hx), Math.round(yb - P.H * 0.84 + Math.sin(B.ang) * 2.5)];
  const g = GRID;
  body(g, C, P);
  arm(g, C, P, hand);
  face(g, C, P, onBeat);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);

  // 지휘봉(소품 색): 손 안의 나무 손잡이 → 흰 막대 → 흰 끝. 막대 아래쪽에 어두운 줄을 붙여 밝은 배경에서도 보이게 한다
  const ca = Math.cos(B.ang), sa = Math.sin(B.ang), L = 13;
  const h0 = [hand[0] - ca * 1.5, hand[1] - sa * 1.5], h1 = [hand[0] + ca * 2.5, hand[1] + sa * 2.5];
  const e = [hand[0] + ca * L, hand[1] + sa * L];
  // 그림자 줄은 막대에 수직인 쪽으로 1px: 눕혀 있으면 아래, 서 있으면 오른쪽(가파를 때 아래로 붙이면 점선으로 끊긴다)
  const [ox, oy] = Math.abs(sa) > Math.abs(ca) ? [1, 0] : [0, 1];
  p.line(h0[0] + ox, h0[1] + oy, h1[0] + ox, h1[1] + oy, WOOD_D);
  p.line(h0[0], h0[1], h1[0], h1[1], WOOD);
  p.dot(h0[0], h0[1], WOOD_L);
  p.line(h1[0] + ox, h1[1] + oy, e[0] + ox, e[1] + oy, SHADE);
  p.line(h1[0], h1[1], e[0], e[1], STICK);
  p.dot(e[0], e[1], TIP);
  // 박자 점에 닿을 때 끝이 반짝인다(빛은 light 버퍼에만)
  p.glow(e[0], e[1], onBeat ? 8 : 4, C[6], onBeat ? 0.55 * (1 - B.q / 0.17) + 0.12 : 0.1);

  const br = 0.92 + 0.08 * Math.sin((t / BEAT) * TAU);
  const cx = P.lean * P.H * 0.4, cy = yb - P.H * 0.45;
  p.glow(cx * 0.5, -13, 38, C[3], 0.2 * br);
  p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.14 * br);
  p.glow(cx, cy + 3, 12, C[5], 0.12);
  p.glow(0, -2, puddleR() * 1.3 + 5, C[4], 0.16);
}

const puddleR = () => W0 / 2 + 7;

export function drawBack(p, t, o) {
  const C = fit(o.palette, 7);
  const R = puddleR(), hp = Math.min(2.4, 0.9 + R * 0.06);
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
