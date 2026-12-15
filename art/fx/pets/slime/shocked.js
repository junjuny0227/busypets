// slime/shocked (충돌 3단계) — 연출: 번개를 맞아 감전된다. 위를 흘끔 보다가, 번개가 치는 순간 해골이 비치듯 깜빡이고
// (밝은 몸에 검은 뼈 → 어두운 몸에 흰 뼈, 두 프레임), 재타격에 한 번 더 비친 뒤, 눈을 동그랗게 뜬 채 부르르 떨고,
// 몸 끝이 그을려 연기가 오르다 정신을 차린다. 24fps 반복 1.5초(계획 3 Task 7).
// 밝은 프레임은 두 장 이하로 이어지고 1.5초에 두 번(타격·재타격)만 번쩍인다(1초에 3번 미만).
// lightning 이펙트의 STRIKE(1/3초)·RESTRIKE(0.5초)와 같은 시각에 맞춘다.
//
// 몸 그리기(젤리 음영, 윤곽)는 art/fx/pets/slime/idle.js에서 가져왔다. 그 바탕은
// pixelfx src/fx/critters/slime.js(MIT, Copyright (c) 2026 Patch)다.
//
// 몸 색은 모두 options.palette(7색)에서, 뼈·그을음·연기·전기는 pet.toml prop_colors에서 가져오고, 빛은 glow()로만 넣는다.
import { fit, seg, ease, lerp, rand, rng, hex } from "../../core/index.js";
import { Grid } from "../critters/_lib.js";

export const meta = {
  name: "Slime shocked",
  desc: "The slime glances up, a strike lights it up like an X-ray (bright body, dark bones, then the negative), it shivers wide-eyed in crawling sparks, its top singed and smoking.",
  tags: ["busypets", "slime", "shocked", "lightning", "conflict", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 1.5,
  loop: true,
  fps: 24,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  anchors: { head: [0, -31] },
};

// 소품 색(pet.toml prop_colors)
const BONE = hex("#eceef4"), BONE2 = hex("#b9bdcb"), INKB = hex("#14151b"), INKB2 = hex("#2b2d38");
const SOOT = hex("#2a2420"), SMOKE = hex("#7d8296"), SMOKE2 = hex("#4a4e5e"), VOLT = hex("#bfe6ff"), VOLT_DK = hex("#3b7bd4"), WHITE = hex("#ffffff");

const D = meta.duration, FPS = meta.fps;
const STRIKE = 1 / 3, RESTRIKE = 0.5;
const FS = Math.round(STRIKE * FPS), FR = Math.round(RESTRIKE * FPS); // 8, 12
const W0 = 34, H0 = 26, VC = 0.4;
const GRID = new Grid(-32, -50, 64, 52);

// 단계(프레임 번호로 정한다): 
//   0–7 위를 흘끔 본다 / 8 밝은 X선 / 9 반전 X선 / 10–11 뻣뻣하게 선다 / 12 재타격 밝은 X선 / 13–23 부르르 떤다 /
//   24–35 그을린 채 멍하다가 정신을 차린다
function phase(f) {
  if (f < FS) return "before";
  if (f === FS || f === FR) return "xray";
  if (f === FS + 1) return "negative";
  if (f < FR) return "stiff";
  if (f < FR + 12) return "shiver";
  return "after";
}

function pose(t, f) {
  const ph = phase(f);
  let s = 0, dx = 0, lean = 0;
  if (ph === "before") s = 0.02 * Math.sin((t / STRIKE) * Math.PI); // 위를 보며 살짝 늘어난다
  else if (ph === "xray" || ph === "negative" || ph === "stiff") s = 0.13; // 감전되어 위로 뻣뻣하게
  else if (ph === "shiver") {
    const k = 1 - (f - FR - 1) / 11;
    s = 0.06 * k - 0.05 * (1 - k);
    dx = (f % 2 ? 1 : -1) * Math.round(1 + k); // 한 프레임씩 좌우로 떤다
  } else {
    const u = seg(t, (FR + 12) / FPS, D);
    s = lerp(-0.05, 0, ease.inOutSine(u)); // 납작했다 돌아온다
    lean = 0.04 * Math.sin(u * Math.PI * 2) * (1 - u);
  }
  return { ph, s, dx, lean, by: 0, round: 0.1, W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s) };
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

// 젤리 음영(idle.js와 같다). X선 프레임에서는 몸을 평평하게 칠한다(밝은 몸 / 어두운 몸)
function body(g, C, P) {
  const yb = P.by - 1, half = P.W / 2 + 5;
  const cx = P.dx + P.lean * 0.45 * P.H, cy = yb - P.H * 0.5, lx = cx - P.W * 0.24, ly = cy - P.H * 0.36;
  const lit = (x, y, k) => ((x - lx) / (P.W * 0.5 * k)) ** 2 + ((y - ly) / (P.H * 0.62 * k)) ** 2 <= 1 && inside(P, x, y);
  g.clear();
  g.shade(P.dx - half, yb - P.H - 1, P.dx + half, yb, (x, y, o) => {
    if (!inside(P, x, y)) return 0;
    o.t = 1;
    if (P.ph === "xray") return C[!inside(P, x + 1.5, y + 1.5) ? 4 : !inside(P, x - 1.5, y - 1.5) ? 6 : 5];
    if (P.ph === "negative") return C[!inside(P, x - 1.5, y - 1.5) ? 2 : 1];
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
  if (P.ph === "xray" || P.ph === "negative") return;
  const hx = Math.round(cx - P.W * 0.27), hy = Math.round(cy - P.H * 0.14);
  if (inside(P, hx - 1, hy) && inside(P, hx + 1, hy + 1)) g.set(hx, hy, C[6]), g.set(hx, hy + 1, C[5]);
}

// 해골과 갈비뼈(슬라임 속에 뼈가 있을 리 없지만 만화의 감전 표현이다). '#' 뼈, 'o' 뼈의 그림자 쪽
const SKULL = ["...#######...", ".###########.", "#############", "##...###...##", "##...###...##", "#############", ".#####.#####.", "..##.....##..", "..#.#.#.#.#..", "...#######..."];
const RIBS = [".#########.", ".....#.....", "..#######..", ".....#.....", "...#####...", ".....#....."];
function bones(g, P, neg) {
  const yb = P.by - 1, x0 = Math.round(P.dx + P.lean * 0.5 * P.H) - 6, y0 = Math.round(yb - P.H * 0.88);
  const c = neg ? BONE : INKB2, c2 = neg ? BONE2 : INKB;
  SKULL.forEach((r, k) => {
    for (let q = 0; q < r.length; q++) if (r[q] === "#") g.set(x0 + q, y0 + k, k >= 7 ? c2 : c);
  });
  RIBS.forEach((r, k) => {
    for (let q = 0; q < r.length; q++) if (r[q] === "#") g.set(x0 + 1 + q, y0 + SKULL.length + k, k % 2 ? c2 : c);
  });
}

// 얼굴: 전에는 위를 흘끔(눈동자가 위로), 떨 때는 동그랗게 뜬 눈과 벌린 입, 뒤에는 반쯤 감긴 멍한 눈과 물결 입
function face(g, C, P, f) {
  const yb = P.by - 1, ev = 0.47, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.16)), xc = Math.round(P.dx + P.lean * ev * P.H);
  const my = Math.round(yb - P.H * 0.3);
  for (const side of [-1, 1]) {
    const x = xc + side * ex - (side > 0 ? 1 : 0);
    if (P.ph === "before") {
      const up = f >= 3 ? 1 : 0; // 위를 흘끔 본다
      for (let k = 0; k < 4; k++) g.set(x, ey - 2 + k - up, C[0]), g.set(x + 1, ey - 2 + k - up, C[0]);
      g.set(x, ey - 2 - up, C[6]);
    } else if (P.ph === "stiff" || P.ph === "shiver") {
      // 동그란 눈: 3x4 테 안에 흰자, 가운데 작은 눈동자
      for (let k = 0; k < 4; k++) for (let q = -1; q <= 2; q++) g.set(x + q, ey - 2 + k, k === 0 || k === 3 || q === -1 || q === 2 ? C[0] : C[6]);
      g.set(x + (side < 0 ? 1 : 0), ey - 1 + (f % 2), C[0]);
    } else if (f >= 32) {
      // 정신을 차린다: 처음(idle)과 같은 눈으로 돌아와 반복 이음매가 이어진다
      for (let k = 0; k < 4; k++) g.set(x, ey - 2 + k, C[0]), g.set(x + 1, ey - 2 + k, C[0]);
      g.set(x, ey - 2, C[6]);
    } else {
      // 반쯤 감긴 눈(윗눈꺼풀 한 줄 + 눈동자 두 칸)
      g.set(x - 1, ey - 1, C[0]); g.set(x, ey - 1, C[0]); g.set(x + 1, ey - 1, C[0]); g.set(x + 2, ey - 1, C[0]);
      g.set(x, ey, C[0]); g.set(x + 1, ey, C[0]);
    }
  }
  if (P.ph === "stiff" || P.ph === "shiver") {
    for (let k = 0; k < 3; k++) g.set(xc - 1, my - 1 + k, C[0]), g.set(xc, my - 1 + k, C[0]);
    g.set(xc - 1, my, C[1]);
  } else if (P.ph === "after" && f < 32) {
    for (let q = -2; q <= 2; q++) g.set(xc + q, my + (q % 2 ? 0 : 1), C[0]); // 물결 입
  } else g.set(xc, my, C[1]), g.set(xc - 1, my, C[1]);
}

// 그을음: 타격 뒤 몸 꼭대기 쪽 픽셀 일부가 그을린 색이 된다. 끝으로 가며 줄어 반복 이음매에서 0이 된다
function singe(g, P, t, f) {
  if (f < FS + 2) return 0;
  const amt = t < 1.05 ? 1 : Math.max(0, 1 - (t - 1.05) / 0.4), yb = P.by - 1;
  if (amt <= 0) return 0;
  g.recolor((x, y, c, a, tag) => {
    if (tag !== 1) return c;
    const v = (yb - y) / P.H, X = x - Math.round(P.dx);
    // 꼭대기 가장자리 두 줄은 그을린 띠(군데군데 끊긴다), 그 아래는 3px 칸 단위의 얼룩(픽셀마다 흩으면 이끼처럼 보인다)
    const rim = !inside(P, x, y - 2.2) && v > 0.45, cell = rand(Math.floor(X / 3), Math.floor((y + 50) / 3), 23);
    if (rim && rand(Math.floor(X / 2), 0, 29) < 0.8 * amt) return SOOT;
    if (v > 0.68 && cell < 0.35 * amt && rand(X, y, 31) < 0.85) return SOOT;
    return c;
  });
  return amt;
}

// 몸 둘레를 기어다니는 짧은 전기(프레임마다 새 모양). 1px 흰 심과 옅은 파랑, 아래에 진한 파랑 그림자
function sparks(p, P, f) {
  if (f < FS + 2 || f >= FR + 10) return;
  const yb = P.by - 1, R = rng(f, 41), n = f < FR + 4 ? 3 : 2;
  for (let i = 0; i < n; i++) {
    const a = -Math.PI * R.range(0.05, 0.95), rx = P.W / 2 + 1, ry = P.H * 0.55;
    let x = P.dx + Math.cos(a) * rx, y = yb - P.H * 0.45 + Math.sin(a) * ry;
    const dir = R.chance(0.5) ? 1 : -1, segs = [];
    for (let s = 0; s < 4; s++) {
      const nx = x + dir * R.range(1, 2.5), ny = y + R.range(-2, 2);
      segs.push([Math.round(x), Math.round(y), Math.round(nx), Math.round(ny), s === 1 ? WHITE : VOLT]);
      x = nx; y = ny;
    }
    // 진한 파랑 그림자 1px(아래)를 먼저 깔고 밝은 선을 얹는다: 밝은 배경에서 옅은 하늘색만으로는 안 보였다(계획 3 Task 8)
    for (const [x0, y0, x1, y1] of segs) p.line(x0, y0 + 1, x1, y1 + 1, VOLT_DK);
    for (const [x0, y0, x1, y1, c] of segs) p.line(x0, y0, x1, y1, c);
    p.glow(x, y, 6, VOLT, 0.35);
  }
}

// 연기: 그을린 꼭대기에서 작은 덩이 둘이 흔들리며 오른다(꽉 찬 덩이가 작아지며 사라진다)
function smoke(p, P, t) {
  const yb = P.by - 1;
  for (let i = 0; i < 2; i++) {
    const at = 0.5 + i * 0.3, life = 0.7, age = t - at;
    if (age < 0 || age >= life) continue;
    const u = age / life, x = P.dx + (i ? 5 : -4) + Math.sin(u * 7 + i) * 1.5, y = yb - P.H - 2 - 12 * ease.outCubic(u);
    const r = 2.8 * (u < 0.2 ? 0.6 + u * 2 : 1 - ease.inQuad((u - 0.2) / 0.8));
    if (r < 0.8) continue;
    for (let yy = Math.floor(y - r); yy <= Math.ceil(y + r); yy++)
      for (let xx = Math.floor(x - r); xx <= Math.ceil(x + r); xx++) if (Math.hypot(xx + 0.5 - x, yy + 0.5 - y) <= r) p.px(xx, yy, yy + 0.5 < y ? SMOKE : SMOKE2);
  }
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), f = Math.round(t * FPS) % Math.round(D * FPS), P = pose(t, f), yb = P.by - 1;
  const g = GRID;
  body(g, C, P);
  const xr = P.ph === "xray" || P.ph === "negative";
  if (xr) bones(g, P, P.ph === "negative");
  else face(g, C, P, f);
  singe(g, P, t, f);
  // X선 프레임의 윤곽: 밝은 몸은 흰 테, 반전은 짙은 테
  g.outline(P.ph === "xray" ? WHITE : (x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 && !xr ? C[1] : C[0]));
  g.draw(p);
  sparks(p, P, f);
  smoke(p, P, t);
  // 빛: X선 프레임은 몸 둘레가 차갑게 번쩍인다(밝은 프레임). 그 밖에는 idle처럼 은은하게
  const cx = P.dx + P.lean * P.H * 0.4, cy = yb - P.H * 0.45;
  if (P.ph === "xray") {
    // 번쩍임은 몸 바깥 둘레에만 둔다(가운데에 빛을 더하면 검은 뼈가 하얗게 바랜다)
    for (let a = 0; a < 8; a++) p.glow(cx + Math.cos((a / 8) * 6.283) * P.W * 0.55, cy + Math.sin((a / 8) * 6.283) * P.H * 0.6, 12, VOLT, 0.3);
  }
  else if (P.ph === "negative") p.glow(cx, cy, 24, VOLT, 0.25);
  else {
    p.glow(cx * 0.5, -13, 38, C[3], 0.18);
    p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.13);
    if (P.ph === "stiff" || P.ph === "shiver") p.glow(cx, cy, 22, VOLT, 0.12);
  }
}

export function drawBack(p, t, o) {
  const C = fit(o.palette, 7), f = Math.round(t * FPS) % Math.round(D * FPS), P = pose(t, f);
  // 바닥 그림자: 늘 y = 0 줄에 있다(발 위치 기준)
  const R = P.W / 2 - 2;
  for (let x = Math.floor(P.dx - R); x <= Math.ceil(P.dx + R); x++) {
    const d = Math.abs(x + 0.5 - P.dx) / R;
    if (d <= 1) p.px(x, 0, d > 0.75 ? C[1] : C[0]);
  }
}
