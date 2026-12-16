// slime/fight (충돌 2단계) — 연출: 몸을 뒤로 움츠렸다가 앞(오른쪽)으로 통 튀어 들이받고, 부딪는 순간 납작하게 눌렸다가
// 뒤로 튕겨 나와 착지한다. 1초에 두 번(두 번째는 조금 작게). 장면에서는 앞쪽 절반이 fight-cloud에 가려진
// 가장자리 모습이다. 24fps 반복(계획 3 Task 7). 왼쪽을 볼 때는 렌더러가 뒤집는다.
//
// 몸 그리기(젤리 음영, 윤곽)는 art/fx/pets/slime/idle.js에서 가져왔다. 그 바탕은
// pixelfx src/fx/critters/slime.js(MIT, Copyright (c) 2026 Patch)다.
//
// 몸 색은 모두 options.palette(7색)에서, 먼지와 속도선은 pet.toml prop_colors(무채색)에서 가져오고, 빛은 glow()로만 넣는다.
import { fit, seg, ease, lerp, hex } from "../../core/index.js";
import { Grid } from "../critters/_lib.js";

export const meta = {
  name: "Slime fight",
  desc: "The slime rocks back, hops forward and rams to the right, squashes flat on the hit, bounces back and lands with a puff of dust; twice a second, the second blow a little smaller.",
  tags: ["busypets", "slime", "fight", "conflict", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 1,
  loop: true,
  fps: 24,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  anchors: { head: [0, -31] },
};

const DUST = hex("#b9bdcb"), DUST2 = hex("#7d8296"), LINE = hex("#eceef4");

const D = meta.duration;
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-34, -52, 68, 54);

// 한 번 들이받기(길이 0.5초). k는 세기(두 번째는 작게). 반환: x 이동, 뜬 높이, 가로·세로 늘임, 기울기, 단계
//   0.00–0.10 움츠림(뒤로 기울고 납작)   0.10–0.22 앞으로 뜀(가로로 늘어남)   0.22–0.30 부딪힘(앞이 눌려 세로로 늘어남)
//   0.30–0.46 뒤로 튕겨 뜀               0.46–0.50 착지(납작했다 돌아옴)
function ram(u, k) {
  const X = 6 * k, Y = 7 * k;
  if (u < 0.1) {
    const q = ease.outCubic(u / 0.1);
    return { x: -1.5 * q, y: 0, sx: 1 + 0.12 * q, sy: 1 - 0.14 * q, lean: -0.16 * q, phase: "crouch" };
  }
  if (u < 0.22) {
    const q = (u - 0.1) / 0.12;
    return { x: lerp(-1.5, X, ease.inQuad(q)), y: Y * Math.sin(q * Math.PI * 0.9), sx: 1 + 0.16 * Math.sin(q * Math.PI), sy: 1 - 0.1 * Math.sin(q * Math.PI), lean: lerp(-0.16, 0.22, q), phase: "lunge" };
  }
  if (u < 0.3) {
    const q = (u - 0.22) / 0.08, sq = Math.sin(q * Math.PI);
    return { x: X + 0.5 - 1.5 * sq, y: 0, sx: 1 - 0.2 * sq * k, sy: 1 + 0.14 * sq * k, lean: lerp(0.22, -0.05, q), phase: "hit" };
  }
  if (u < 0.46) {
    const q = (u - 0.3) / 0.16;
    return { x: lerp(X, 0, ease.outQuad(q)), y: 3.5 * k * Math.sin(q * Math.PI), sx: 1 - 0.06 * Math.sin(q * Math.PI), sy: 1 + 0.08 * Math.sin(q * Math.PI), lean: lerp(-0.05, -0.08, q), phase: "back" };
  }
  const q = (u - 0.46) / 0.04, sq = Math.sin(q * Math.PI);
  return { x: 0, y: 0, sx: 1 + 0.12 * sq, sy: 1 - 0.12 * sq, lean: lerp(-0.08, 0, q), phase: "land" };
}
function pose(t) {
  const second = t >= 0.5, r = ram(second ? t - 0.5 : t, second ? 0.75 : 1);
  return { ...r, by: -Math.round(r.y), dx: r.x, lean: r.lean, round: 0.1, W: W0 * r.sx, H: H0 * r.sy, u: second ? t - 0.5 : t };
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
  return hw >= 0 && Math.abs(x - P.dx - P.lean * v * P.H) <= hw;
};

// 젤리 음영(idle.js와 같다. 몸이 dx만큼 옮겨진다)
function body(g, C, P) {
  const yb = P.by - 1, half = P.W / 2 + 6;
  const cx = P.dx + P.lean * 0.45 * P.H, cy = yb - P.H * 0.5, lx = cx - P.W * 0.24, ly = cy - P.H * 0.36;
  const lit = (x, y, k) => ((x - lx) / (P.W * 0.5 * k)) ** 2 + ((y - ly) / (P.H * 0.62 * k)) ** 2 <= 1 && inside(P, x, y);
  g.clear();
  g.shade(P.dx - half, yb - P.H - 1, P.dx + half, yb, (x, y, o) => {
    if (!inside(P, x, y)) return 0;
    o.t = 1;
    o.a = 0.92;
    let i = lit(x, y, 0.42) ? 5 : lit(x, y, 0.8) ? 4 : 3;
    const v = (yb - y) / P.H;
    const pool = Math.abs(x - P.dx - P.lean * 0.1 * P.H) < (P.W / 2) * (0.82 - v * 1.2);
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

// 얼굴: 평소엔 노려보는 세모 눈과 이를 악문 입. 부딪는 순간엔 눈을 꽉 감는다(> <)
const EYE_L = ["##...", ".###.", ".####", ".###."], EYE_R = ["...##", ".###.", "####.", ".###."];
const SHUT_L = ["#...", ".##.", "...#", ".##.", "#..."], SHUT_R = ["...#", ".##.", "#...", ".##.", "...#"];
function face(g, C, P) {
  const yb = P.by - 1, ev = 0.5, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.15)), xc = Math.round(P.dx + P.lean * ev * P.H) + 2;
  const shut = P.phase === "hit";
  for (const side of [-1, 1]) {
    const rows = shut ? (side < 0 ? SHUT_L : SHUT_R) : side < 0 ? EYE_L : EYE_R, x0 = xc + side * ex - (side < 0 ? 3 : 1);
    rows.forEach((r, k) => {
      for (let q = 0; q < r.length; q++) if (r[q] === "#") g.set(x0 + q, ey - 2 + k - (shut ? 1 : 0), C[0]);
    });
    if (!shut) g.set(x0 + 3, ey, C[5]);
  }
  // 악문 입: 어두운 틀 안에 밝은 이 한 줄(이는 몸의 가장 밝은 색)
  const my = Math.round(yb - P.H * 0.24), w = shut ? 3 : 2;
  for (let x = xc - w; x <= xc + w; x++) g.set(x, my - 1, C[0]), g.set(x, my + 1, C[0]), g.set(x, my, (x - xc) % 2 ? C[6] : C[5]);
  g.set(xc - w - 1, my, C[0]); g.set(xc + w + 1, my, C[0]);
}

// 바닥 그림자: 늘 y = 0 줄에 있다(발 위치 기준). 뜨면 좁아진다
function shadow(p, C, P) {
  const R = (P.W / 2 - 3) * (1 - Math.min(0.4, -P.by * 0.06)), x0 = P.dx;
  for (let x = Math.floor(x0 - R); x <= Math.ceil(x0 + R); x++) {
    const d = Math.abs(x + 0.5 - x0) / R;
    if (d > 1) continue;
    p.px(x, 0, d > 0.75 ? C[1] : C[0]);
  }
}

// 착지와 부딪힘 때 바닥에서 먼지 덩이 둘이 굴러 나간다(꽉 찬 덩이가 작아지며 사라진다. 점으로 흩지 않는다)
function dust(p, P, t) {
  for (const [at, side, k] of [[0.46, -1, 1], [0.96, -1, 0.75], [0.22, 1, 1], [0.72, 1, 0.75]]) {
    let age = t - at;
    if (age < 0) age += D;
    if (age >= 0.28) continue;
    const u = age / 0.28, bx = side > 0 ? 6 * k + W0 / 2 - 3 : -W0 / 2 + 3;
    for (let i = 0; i < 2; i++) {
      const x = bx + side * (2 + (5 + i * 4) * ease.outCubic(u));
      const r = (3.2 - i * 0.9) * (0.7 + 0.3 * k) * (u < 0.2 ? 0.55 + u * 2.25 : 1 - ease.inQuad((u - 0.2) / 0.8));
      if (r < 1) continue;
      // 바닥에 닿은 채 조금 떠오른다
      const y = -r - 0.2 - (1 + i) * Math.sin(u * Math.PI) * k;
      for (let yy = Math.floor(y - r); yy <= Math.ceil(y + r); yy++)
        for (let xx = Math.floor(x - r); xx <= Math.ceil(x + r); xx++) {
          const d = Math.hypot(xx + 0.5 - x, yy + 0.5 - y);
          if (d > r || yy >= 0) continue;
          p.px(xx, yy, d > r - 0.9 && yy + 0.5 > y - r * 0.3 ? DUST2 : yy + 0.5 < y ? LINE : DUST);
        }
    }
  }
}

// 앞으로 뛸 때 몸 뒤(왼쪽)에 속도선 두세 줄
function speedLines(p, P) {
  if (P.phase !== "lunge") return;
  const yb = P.by - 1, x0 = P.dx - P.W / 2 - 2;
  for (const [f, L] of [[0.3, 5], [0.55, 7], [0.78, 4]]) {
    const y = Math.round(yb - P.H * f);
    for (let i = 0; i < L; i++) p.px(Math.round(x0 - 2 - i), y, i < 2 ? LINE : DUST2);
  }
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1;
  shadow(p, C, P);
  const g = GRID;
  body(g, C, P);
  face(g, C, P);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);
  speedLines(p, P);
  dust(p, P, t);
  // 빛: 몸이 비쳐 둘레를 물들인다. 부딪는 순간 앞쪽이 밝아진다
  const cx = P.dx + P.lean * P.H * 0.4, cy = yb - P.H * 0.45;
  p.glow(cx * 0.5, -13, 36, C[3], 0.18);
  p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.13);
  if (P.phase === "hit") p.glow(cx + P.W / 2, cy, 12, C[5], 0.3);
}
