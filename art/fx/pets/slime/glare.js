// slime/glare (충돌 1단계) — 연출: 오른쪽을 향해 눈을 가늘게 뜨고 몸을 살짝 부풀려 노려본다. 머리에 화난 표시.
// 천천히 숨을 들이켜 부풀었다가 콧김을 훅 내뿜으며(양옆으로 작은 김) 납작해지고, 화난 표시가 두 번 욱신거린다.
// 12fps 반복(계획 3 Task 7). 왼쪽을 볼 때는 렌더러가 뒤집는다.
//
// 몸 그리기(젤리 음영, 윤곽, 웅덩이)는 art/fx/pets/slime/idle.js에서 가져왔다. 그 바탕은
// pixelfx src/fx/critters/slime.js(MIT, Copyright (c) 2026 Patch)이고, 웅덩이는 Sprite Fusion의 poison puddle
// (https://www.spritefusion.com/pixel-art-vfx/poison, MIT License, Copyright (c) 2026 Hugo Duprez)을 각색한 것이다.
// 화난 표시(십자 틈을 둘러싼 네 곡선)는 pixelfx src/fx/status/rage.js(MIT)의 MARK를 각색했다.
//
// 몸 색은 모두 options.palette(7색)에서, 화난 표시와 김은 pet.toml prop_colors에서 가져오고, 빛은 glow()로만 넣는다.
import { fit, seg, ease, lerp, hex } from "../../core/index.js";
import { Grid, lnoise } from "../critters/_lib.js";

export const meta = {
  name: "Slime glare",
  desc: "The slime swells a little and glares to the right with narrowed eyes and a frown; it draws a slow breath, snorts two puffs of steam and an anger mark throbs on its brow.",
  tags: ["busypets", "slime", "glare", "conflict", "loop"],
  size: [96, 80],
  origin: [48, 72],
  duration: 2,
  loop: true,
  fps: 12,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  anchors: { head: [0, -33] },
};

// 소품 색(pet.toml prop_colors): 화난 표시 빨강 둘, 김(무채색)
const RED = hex("#d62f45"), PINK = hex("#ff6b7d"), STEAM = hex("#eceef4"), STEAM2 = hex("#b9bdcb"), SMOKE_INK = hex("#7d8296"), WHITE = hex("#ffffff");

const D = meta.duration;
const W0 = 36, H0 = 27, VC = 0.4;
const GRID = new Grid(-32, -50, 64, 52);
const SNORT = 1.25; // 콧김

// 숨: 천천히 들이켜 부풀고(s > 0), 콧김에 훅 납작해졌다(s < 0) 돌아온다. 몸은 계속 앞(오른쪽)으로 기운다.
function breath(t) {
  if (t < SNORT) return lerp(-0.01, 0.07, ease.inOutSine(seg(t, 0, SNORT)));
  if (t < SNORT + 0.17) return lerp(0.07, -0.06, ease.outCubic(seg(t, SNORT, SNORT + 0.17)));
  return lerp(-0.06, -0.01, ease.inOutSine(seg(t, SNORT + 0.17, D)));
}
function pose(t) {
  const s = breath(t);
  const lean = 0.11 + 0.03 * s / 0.07;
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

// 젤리 음영(idle.js와 같다)
function body(g, C, P) {
  const yb = P.by - 1, half = P.W / 2 + 4;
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

// 노려보는 눈: 안쪽(코 쪽)이 낮게 깎인 세모 눈, 오른쪽을 본다. 콧김 때는 한 줄 더 가늘게 찡그린다
const EYE_L = ["##...", ".###.", ".####", ".###."], EYE_R = ["...##", ".###.", "####.", ".###."];
function face(g, C, P, t) {
  const yb = P.by - 1, ev = 0.5, ey = Math.round(yb - P.H * ev), ex = Math.max(3, Math.round(P.W * 0.15)), xc = Math.round(P.lean * ev * P.H) + 2;
  const squint = t >= SNORT - 0.05 && t < SNORT + 0.3;
  for (const side of [-1, 1]) {
    const rows = side < 0 ? EYE_L : EYE_R, x0 = xc + side * ex - (side < 0 ? 3 : 1);
    rows.forEach((r, k) => {
      // 찡그릴 때는 눈 위쪽 한 줄을 눈썹으로만 남긴다
      if (squint && k === 1) return;
      for (let q = 0; q < r.length; q++) if (r[q] === "#") g.set(x0 + q, ey - 2 + k, C[0]);
    });
    // 오른쪽을 보는 눈동자의 작은 빛
    if (!squint) g.set(x0 + 3, ey, C[5]);
  }
  // 찌푸린 입: 가운데가 올라간 짧은 선
  const my = Math.round(yb - P.H * 0.25);
  g.set(xc - 2, my + 1, C[0]); g.set(xc - 1, my, C[0]); g.set(xc, my, C[0]); g.set(xc + 1, my, C[0]); g.set(xc + 2, my + 1, C[0]);
}

// 화난 표시: 십자 틈을 둘러싼 네 곡선. 크고 작은 두 크기로 욱신거린다
const MARK = [
  ["...#.#...", "...#.#...", "..##.##..", "###...###", ".........", "###...###", "..##.##..", "...#.#...", "...#.#..."],
  ["....#.#....", "....#.#....", "...##.##...", "..##...##..", "###.....###", "...........", "###.....###", "..##...##..", "...##.##...", "....#.#....", "....#.#...."],
];
const BEATS = [0.1, SNORT + 0.05];
const throb = (t) => BEATS.some((b) => t >= b && t < b + 0.17);
function vein(p, P, t) {
  const big = throb(t), m = MARK[big ? 1 : 0], n = m.length, yb = P.by - 1;
  const mx = Math.round(P.lean * 0.85 * P.H + P.W * 0.3), my = Math.round(yb - P.H * 0.88);
  const x0 = mx - (n >> 1), y0 = my - (n >> 1);
  for (let r = 0; r < n; r++)
    for (let q = 0; q < n; q++) {
      if (m[r][q] !== "#") continue;
      // 바깥쪽 끝은 진한 빨강, 안쪽(틈 쪽)은 밝은 분홍
      const dx = q - (n >> 1), dy = r - (n >> 1), inner = Math.abs(dx) + Math.abs(dy) <= (big ? 4 : 3);
      p.px(x0 + q, y0 + r, inner ? PINK : RED);
    }
  if (big) p.px(x0 + 3, y0 + 3, WHITE), p.px(x0 + 4, y0 + 2, WHITE);
  // 바깥 흰 테두리 1px: 빨강·분홍 몸(에이전트 색 7, 4) 위에서도 표시가 몸과 떨어져 보인다(계획 3 Task 8).
  // 십자 틈(축 위)과 가운데 빈 곳은 칠하지 않아 표시 모양은 그대로다
  const isMark = (q, r) => r >= 0 && r < n && q >= 0 && q < n && m[r][q] === "#", hole = big ? 3 : 2;
  for (let r = -1; r <= n; r++)
    for (let q = -1; q <= n; q++) {
      const dx = q - (n >> 1), dy = r - (n >> 1);
      if (isMark(q, r) || dx === 0 || dy === 0 || Math.abs(dx) + Math.abs(dy) <= hole) continue;
      let near = false;
      for (let b = -1; b <= 1 && !near; b++) for (let a = -1; a <= 1; a++) if (isMark(q + a, r + b)) near = true;
      if (near) p.px(x0 + q, y0 + r, WHITE);
    }
  p.glow(mx, my, big ? 9 : 6, PINK, big ? 0.4 : 0.2);
}

// 콧김: 머리 꼭대기 양쪽에서 작은 김 덩이가 훅 튀어나와 조금 떠오르며 작아지고 사라진다(덩이는 꽉 찬 픽셀, 위가 밝다)
function steam(p, P, t) {
  const age = t - SNORT;
  if (age < 0 || age >= 0.55) return;
  const u = age / 0.55, yb = P.by - 1;
  for (const side of [-1, 1]) {
    const x0 = side * P.W * 0.3 + P.lean * 0.9 * P.H, y0 = yb - P.H * 0.92;
    for (let i = 0; i < 2; i++) {
      const v = (u - i * 0.15) / 0.85;
      if (v <= 0 || v >= 1) continue;
      const x = x0 + side * (2 + 5 * ease.outCubic(v) + i * 2), y = y0 - 2 - 6 * ease.outCubic(v) - i * 2 - v * 2;
      // 흩어지며 점으로 디더하지 않고 작아져서 사라진다(점 노이즈 방지)
      const r = (i ? 2.3 : 3.2) * (v < 0.2 ? 0.6 + v * 2 : 1 - ease.inQuad((v - 0.2) / 0.8));
      if (r < 0.9) continue;
      for (let yy = Math.floor(y - r); yy <= Math.ceil(y + r); yy++)
        for (let xx = Math.floor(x - r); xx <= Math.ceil(x + r); xx++) {
          const d = Math.hypot(xx + 0.5 - x, yy + 0.5 - y);
          if (d > r) continue;
          // 밝은 배경에서도 보이게 회색 테두리를 두른다
          const c = d > r - 0.9 ? SMOKE_INK : yy + 0.5 < y - 0.5 ? STEAM : STEAM2;
          p.px(xx, yy, c);
        }
    }
  }
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1;
  const g = GRID;
  body(g, C, P);
  face(g, C, P, t);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);
  vein(p, P, t);
  steam(p, P, t);
  // 빛: idle보다 조금 어둡게(노려보는 무거운 분위기). 콧김 때 앞쪽이 잠깐 밝아진다
  const cx = P.lean * P.H * 0.4, cy = yb - P.H * 0.45;
  p.glow(cx * 0.5, -13, 38, C[3], 0.17);
  p.glow(cx, cy, 20 + P.W * 0.3, C[4], 0.12);
  p.glow(cx, cy + 3, 12, C[5], 0.1);
  p.glow(0, -2, puddleR(P) * 1.3 + 5, C[4], 0.14);
}

const puddleR = (P) => P.W / 2 + 7;

export function drawBack(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t);
  // 웅덩이(idle.js와 같다). 거품은 없다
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
