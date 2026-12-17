// 네 발 동물 펫(고양이·강아지)의 상태 연출. 상태 파일(art/fx/pets/<pet>/<state>.js)은 이 파일의 makeState로
// meta·draw를 만든다. 연출과 길이·fps·반복은 슬라임 상태(art/fx/pets/slime/*.js, 계획 3 Task 3–7 표)와 같다.
// 몸은 _animal.js가 그린다. 몸 색은 options.palette에서만, 소품은 prop_colors 색만, 빛은 glow()로 light 버퍼에만.
//
// 느낌표(waiting)는 슬라임과 같이 pixelfx src/fx/ui/exclamation.js를, 별 고리(error)는 src/fx/status/stunned.js를,
// 화난 표시(glare)는 src/fx/status/rage.js를 각색한 art/fx/pets/slime/*.js의 것을 옮겨 왔다(MIT, Copyright (c) 2026 Patch).
import { fit, seg, ease, lerp, hex, rand, sparkle, TAU } from "../../core/index.js";
import { spring } from "../critters/_lib.js";
import { icon, bitmap } from "../status/_lib.js";
import { drawAnimal, bigGrid, feetCenter, headAnchor, layout, topOf, K0, K1, K2, K3, K4, K5, WHITE, SCREEN, W_D, W_M, W_L, F_R, F_O, F_Y, RED, PINK, SOOT } from "./_animal.js";
import { Grid } from "../critters/_lib.js";

const PAL0 = ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"];
const G = bigGrid();
const clamp01 = (x) => Math.max(0, Math.min(1, x));
const sm = (x) => {
  const u = clamp01(x);
  return u * u * (3 - 2 * u);
};

/** 상태 하나: def = { desc, duration, fps, loop, pose(t), back?(p,t,C,A), front?(p,t,C,A), size?, origin?, sheet?, feetT?, center?, k? } */
function build(S, name, def) {
  const C0 = fit(PAL0, 7);
  // pivot 맞추기: 모든 상태가 같은 가로 자리를 쓰도록 idle 첫 프레임의 발바닥 가운데로 옮긴다.
  // 발 놓임이 다른 상태(center: true, mini)는 자기 발 프레임으로 잰다
  const ref = def.center ? def.pose(def.feetT ?? 0) : STATES.idle(S).pose(0);
  const dx = -Math.round(feetCenter(C0, S, ref).cx);
  const pose = (t) => {
    const P = def.pose(t);
    return { ...P, x: (P.x ?? 0) + dx };
  };
  const g = def.k && def.k < 1 ? new Grid(-24, -40, 48, 44) : G;
  const meta = {
    name: `${S.name} ${name}`,
    desc: def.desc,
    tags: ["busypets", S.id, name, def.loop ? "loop" : "oneshot"],
    size: def.size ?? [96, 80],
    origin: def.origin ?? [48, 72],
    duration: def.duration,
    loop: def.loop,
    fps: def.fps,
    bg: "ground",
    options: { palette: PAL0, seed: 1 },
    // pivot(발바닥 중앙) 기준. head = 머리 위 이펙트 자리(귀 끝보다 3px 위)
    anchors: { head: def.anchor ?? headAnchor(S, pose(def.feetT ?? 0)), ...(def.grab ? { grab: def.grab(layout(pose(def.feetT ?? 0), S)) } : {}) },
  };
  if (def.sheet) meta.sheet = def.sheet;
  const draw = (p, t, o) => {
    const C = fit(o.palette, 7), P = pose(t);
    g.clear();
    if (def.hide && def.hide(t)) {
      if (def.front) def.front(p, t, C, layout(P, S), P, o);
      return;
    }
    const A = drawAnimal(g, C, S, P);
    if (def.overBody) def.overBody(g, t, C, A, P);
    g.draw(p);
    whiskers(p, S, A);
    if (def.front) def.front(p, t, C, A, P, o);
  };
  const out = { meta, draw };
  if (def.back) out.drawBack = (p, t, o) => def.back(p, t, fit(o.palette, 7), layout(pose(t), S), pose(t), o);
  return out;
}

/** 고양이 수염: 얼굴 양옆으로 짧게 두 줄씩(몸 밖이라 소품 회색). */
function whiskers(p, S, A) {
  if (!S.whiskers || A.k < 0.75 || A.P.flash) return;
  const hx = Math.round(A.head[0]), hy = Math.round(A.head[1]), r = Math.round(S.head[0] * A.P.sx);
  for (const [dy, ey] of [[1, -1], [3, 1]]) {
    // 얼굴이 오른쪽으로 돌아 있어 수염은 오른쪽 볼에만 보인다
    p.line(hx + r + 1, hy + dy, hx + r + 3, hy + dy + ey * 0.6, K3);
  }
}

// ------------------------------------------------------------------ 공용 표시(슬라임에서 옮김)

// 느낌표(slime/waiting.js의 bangPose·bang·ticks와 같다)
const HOP = 1;
const BANG = ["#14151b", "#d62f45", "#ff6b7d", "#ffffff", "#ffe14d"].map(hex);
function bangPose(t) {
  const u = ((t % HOP) + HOP) % HOP;
  let y = 0, sx = 1, sy = 1;
  if (u < 0.12) {
    const k = ease.inOutQuad(seg(u, 0, 0.12));
    (sx = 1 + 0.18 * k), (sy = 1 - 0.18 * k);
  } else if (u < 0.62) {
    const k = seg(u, 0.12, 0.62), h = 4 * k * (1 - k);
    y = -7 * h;
    const up = k < 0.5 ? 1 - k * 2 : 0, down = k >= 0.5 ? (k - 0.5) * 2 : 0;
    (sx = 1 - 0.22 * up - 0.12 * down), (sy = 1 + 0.32 * up + 0.2 * down);
  } else {
    const k = seg(u, 0.62, 1), sq = Math.exp(-k * 7) * Math.cos(k * 11);
    (sx = 1 + 0.3 * sq), (sy = 1 - 0.3 * sq);
  }
  const tk = u >= 0.62 && u < 0.9 ? seg(u, 0.62, 0.9) : -1;
  return { y, sx, sy, tick: tk, flash: u >= 0.62 && u < 0.7, u };
}
function bang(p, C, x, y, sx, sy, flash) {
  const hw = (V) => 1.85 + (-V - 6.5) * 0.09;
  const inBar = (U, V) => V > -19 && V < -7.2 && Math.abs(U) < hw(V);
  const inDot = (U, V) => (U / 2.05) ** 4 + ((V + 2.3) / 2.05) ** 4 < 1;
  const inside = (U, V) => inBar(U, V) || inDot(U, V);
  p.shade(x - 10, y - 27, x + 10, y + 4, (px, py) => {
    const u = (px - x) / sx, v = (py - y) / sy, ex = 1 / sx, ey = 1 / sy;
    if (!inside(u, v)) {
      if (inside(u - ex, v) || inside(u + ex, v) || inside(u, v - ey) || inside(u, v + ey)) return C[0];
      const ring = [[2, 0], [-2, 0], [0, 2], [0, -2], [1, 1], [1, -1], [-1, 1], [-1, -1]];
      return ring.some(([a, b]) => inside(u + a * ex, v + b * ey)) ? C[3] : undefined;
    }
    if (inDot(u, v)) return flash ? (u < 0.6 ? C[3] : C[2]) : Math.hypot(u + 0.9, v + 3.1) < 0.9 ? C[3] : u < 0.3 ? C[2] : C[1];
    const q = (u + hw(v)) / (2 * hw(v));
    if (flash) return q < 0.7 ? C[3] : C[2];
    if (q < 0.34) return v < -14.5 ? C[3] : C[2];
    return C[1];
  });
}
function ticks(p, c, cx, cy, k) {
  if (k < 0) return;
  const len = 3.2 * Math.sin(Math.PI * Math.min(1, k * 1.25)), r0 = 9 + 3 * ease.outCubic(k);
  if (len < 0.9) return;
  for (const s of [-1, 1])
    for (let i = 0; i < 3; i++) {
      const an = -Math.PI / 2 + s * (0.62 + i * 0.5), L = len * (i === 1 ? 1 : 0.7);
      const ca = Math.cos(an), sa = Math.sin(an);
      p.line(cx + ca * r0, cy + sa * r0 * 0.9, cx + ca * (r0 + L), cy + sa * (r0 + L) * 0.9, c);
    }
}

// 별 고리(slime/error.js의 ring과 같다)
const STARC = ["#ff7a1f", "#ffb42e", "#ffe14d", "#ffffff", "#7a4a2a"].map(hex);
const STAR7 = ["...#...", "..###..", "#######", ".#####.", "..###..", ".##.##.", ".#...#."];
const STAR5 = ["..#..", ".###.", "#####", ".###.", ".#.#."];
function starRing(p, t, D, cx, cy, rx, ry, layer, seed = 1) {
  const far = layer === "back", N = 3, C = STARC;
  for (let i = 0; i < N; i++) {
    const th = TAU * (t / D + i / N), s = Math.sin(th), near = s >= 0;
    if (near === far) continue;
    const x = cx + Math.cos(th) * rx, y = cy + s * ry, depth = 0.5 + 0.5 * s;
    for (let k = 1; k <= 7; k++) {
      const tk = th - k * 0.14, sk = Math.sin(tk);
      if (sk >= 0 === far || rand(seed, i, k, Math.floor((t / D) * 24)) < 0.3) continue;
      p.dot(cx + Math.cos(tk) * rx, cy + sk * ry, k < 3 ? C[2] : C[1], (1.15 - k / 8) * (far ? 0.6 : 1));
    }
    if (depth > 0.5) icon(p, x, y - 1, 5, bitmap(STAR7), [C[4], C[1], C[2], C[2]]), p.px(x, y - 1, C[3]);
    else icon(p, x, y - 1, 4, bitmap(STAR5), [0, C[0], C[1], C[2]]);
    p.glow(x, y - 1, 10 + 4 * depth, C[1], 0.08 + 0.14 * depth);
    if (!far && depth > 0.92) sparkle(p, x, y - 1, 1, C[3], C[2], 0.2);
  }
}

// 화난 표시(slime/glare.js의 vein과 같다)
const MARK = [
  ["...#.#...", "...#.#...", "..##.##..", "###...###", ".........", "###...###", "..##.##..", "...#.#...", "...#.#..."],
  ["....#.#....", "....#.#....", "...##.##...", "..##...##..", "###.....###", "...........", "###.....###", "..##...##..", "...##.##...", "....#.#....", "....#.#...."],
];
function vein(p, mx, my, big) {
  const m = MARK[big ? 1 : 0], n = m.length, x0 = mx - (n >> 1), y0 = my - (n >> 1);
  for (let r = 0; r < n; r++)
    for (let q = 0; q < n; q++) {
      if (m[r][q] !== "#") continue;
      const dx = q - (n >> 1), dy = r - (n >> 1), inner = Math.abs(dx) + Math.abs(dy) <= (big ? 4 : 3);
      p.px(x0 + q, y0 + r, inner ? PINK : RED);
    }
  if (big) p.px(x0 + 3, y0 + 3, WHITE), p.px(x0 + 4, y0 + 2, WHITE);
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

/** 작은 김·연기 덩이(꽉 찬 픽셀, 위가 밝다). */
function puff(p, x, y, r, c0, c1) {
  const R = Math.max(0.6, r);
  for (let yy = Math.floor(y - R); yy <= Math.ceil(y + R); yy++)
    for (let xx = Math.floor(x - R); xx <= Math.ceil(x + R); xx++) {
      const d = Math.hypot(xx + 0.5 - x, yy + 0.5 - y);
      if (d <= R) p.px(xx, yy, yy + 0.5 < y - R * 0.2 ? c0 : c1);
    }
}

/** 하트 반짝(완료): 금빛 별 폭발. */
const GOLD = ["#ff7a1f", "#ffb42e", "#ffe14d", "#ffffff"].map(hex);

// ------------------------------------------------------------------ 상태

const idlePose = (S, D) => (t) => {
  const ph = (t / D) * TAU, s = 0.03 * Math.sin(ph);
  const blink = t >= 1.62 && t < 1.8;
  const twitch = S.ears === "pointy" && t >= 0.75 && t < 0.92;
  return {
    sit: 1,
    sy: 1 + s,
    sx: 1 - s * 0.5,
    tail: Math.sin(ph) * (S.tail === "short" ? 1 : 0.7),
    eye: blink ? "blink" : "open",
    ear: twitch ? 0.8 : 0,
    hy: Math.sin(ph - 0.5) * 0.35,
  };
};

// 생각 거품(thinking): 속은 밝은 회색, 테는 진한 회색, 왼쪽 위 흰 점
function bubble(p, x, y, r) {
  const R = r + 0.5;
  for (let yy = Math.floor(y - R - 1); yy <= Math.ceil(y + R + 1); yy++)
    for (let xx = Math.floor(x - R - 1); xx <= Math.ceil(x + R + 1); xx++) {
      const d = Math.hypot(xx + 0.5 - x, yy + 0.5 - y);
      if (d <= R - 0.2) p.px(xx, yy, d < R - 1 && xx + 0.5 < x && yy + 0.5 < y ? WHITE : yy + 0.5 > y + R * 0.4 ? K4 : K5);
      else if (d <= R + 0.8) p.px(xx, yy, K2);
    }
  p.glow(x, y, r * 2 + 4, SCREEN, 0.12);
}

// 생각 구름: 둥근 덩이 여럿을 합친 한 덩어리(덩이 사이에 테가 생기지 않게 테를 먼저, 속을 나중에)
function cloud(p, lumps) {
  const inside = (x, y, e) => lumps.some(([cx, cy, r]) => Math.hypot(x - cx, y - cy) <= r + 0.5 + e);
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
  for (const [cx, cy, r] of lumps) (x0 = Math.min(x0, cx - r - 2)), (x1 = Math.max(x1, cx + r + 2)), (y0 = Math.min(y0, cy - r - 2)), (y1 = Math.max(y1, cy + r + 2));
  const [lx, ly, lr] = lumps.reduce((a, b) => (b[2] > a[2] ? b : a));
  for (let y = Math.floor(y0); y <= Math.ceil(y1); y++)
    for (let x = Math.floor(x0); x <= Math.ceil(x1); x++) {
      const X = x + 0.5, Y = y + 0.5;
      if (inside(X, Y, -0.7)) p.px(x, y, Math.hypot(X - (lx - lr * 0.4), Y - (ly - lr * 0.4)) < 1.2 ? WHITE : inside(X, Y - 1.6, -0.7) ? K5 : K4);
      else if (inside(X, Y, 0.6)) p.px(x, y, K2);
    }
  p.glow(lx, ly, lr * 2 + 6, SCREEN, 0.12);
}

// 노트북(typing): 키보드 판과 펫 쪽을 보는 화면. ox = 펫 자리 옮김
const DECK = [8, 19], KEYS = [10, 13];
const TAPS = [0, 0.25, 0.5, 0.75, 1, 1.25];
const LINES = [5, 3, 6, 4, 2, 5];
function laptop(p, ox, typed, hit) {
  const xr = (y) => ox + 21 + Math.round((-5 - y) * 0.25);
  for (let y = -5; y >= -16; y--) {
    const r = xr(y);
    p.px(r + 1, y, K0);
    p.px(r, y, K1);
    const edge = y === -5 || y === -16;
    for (let x = r - 6; x < r; x++) p.px(x, y, edge || x === r - 6 ? K2 : SCREEN);
  }
  for (let j = 0; j < 5; j++) {
    const i = (((typed - 1 - j) % LINES.length) + LINES.length) % LINES.length, y = -7 - j * 2, l = xr(y) - 5;
    for (let k = 0; k < Math.min(4, LINES[i]); k++) p.px(l + k, y, K3);
  }
  for (let x = ox + DECK[0]; x <= ox + DECK[1] + 1; x++) p.px(x, 0, K0);
  for (let x = ox + DECK[0]; x <= ox + DECK[1]; x++) p.px(x, -1, K1);
  for (let x = ox + DECK[0]; x <= ox + DECK[1]; x++) p.px(x, -2, x === ox + DECK[0] ? K4 : x % 2 ? K2 : K3);
  for (let x = ox + DECK[0] + 1; x <= ox + DECK[1] + 1; x++) p.px(x, -3, x === ox + DECK[0] + 1 ? K5 : x % 2 === 0 ? K2 : K4);
  if (hit !== null) p.px(ox + hit, -3, WHITE), p.px(ox + hit, -2, K5), p.glow(ox + hit + 0.5, -3.5, 4, WHITE, 0.35);
  p.glow(ox + 17, -11, 14, SCREEN, 0.12 + (hit !== null ? 0.04 : 0));
}

// 나무 블록과 망치(building)
const BLOCK = [14, 21], BTOP = -6;
function block(p, ox) {
  for (let y = BTOP; y <= -1; y++)
    for (let x = ox + BLOCK[0]; x <= ox + BLOCK[1]; x++) {
      const top = y === BTOP, left = x === ox + BLOCK[0], right = x === ox + BLOCK[1];
      p.px(x, y, top ? W_L : right || y === -1 ? W_D : left ? W_L : (x + y * 3) % 7 === 0 ? W_D : W_M);
    }
  for (let x = ox + BLOCK[0] - 1; x <= ox + BLOCK[1] + 1; x++) p.px(x, BTOP - 1, K0), p.px(x, 0, K0);
  for (let y = BTOP; y <= -1; y++) p.px(ox + BLOCK[0] - 1, y, K0), p.px(ox + BLOCK[1] + 1, y, K0);
}
function hammer(p, gx, gy, a) {
  const L = 8, ca = Math.cos(a), sa = Math.sin(a);
  for (let d = -1; d <= L; d += 0.5) p.px(Math.round(gx + ca * d), Math.round(gy + sa * d), d < 1 ? W_D : W_M);
  // 머리: 자루 끝에 가로지른 쇠뭉치(5×3)
  const hx = gx + ca * L, hy = gy + sa * L, nx = -sa, ny = ca;
  for (let s = -2.5; s <= 2.5; s += 0.5)
    for (let w = -1.2; w <= 1.2; w += 0.5) {
      const x = Math.round(hx + nx * s + ca * w), y = Math.round(hy + ny * s + sa * w);
      p.px(x, y, Math.abs(s) > 2 || Math.abs(w) > 0.9 ? K1 : w < 0 ? K4 : K3);
    }
  return [hx, hy];
}
const SPARK_DIRS = [[-0.8, -0.6], [0.15, -1], [0.9, -0.45]];
function sparks(p, cx, cy, f, strike) {
  if (f > 1) return;
  if (f === 0) {
    for (const sd of [-1, 1]) p.px(Math.round(cx) + sd * 3, Math.round(cy), WHITE), p.px(Math.round(cx) + sd * 4, Math.round(cy), F_Y), p.px(Math.round(cx) + sd * 5, Math.round(cy), F_R);
    p.glow(cx, cy + 1, 14, F_O, 0.32);
  } else p.glow(cx, cy - 2, 10, F_O, 0.2);
  SPARK_DIRS.forEach(([ux, uy], i) => {
    const jit = ((strike * 7 + i * 3) % 5) * 0.12, d = f === 0 ? 5 + jit * 4 : 9 + jit * 6, fall = f === 0 ? 0 : 1.5;
    const x = cx + ux * d, y = cy - 1 + uy * d + fall;
    p.px(Math.round(x), Math.round(y), f === 0 ? F_Y : F_O);
    p.px(Math.round(x - ux * 1.5), Math.round(y - uy * 1.5), f === 0 ? F_O : F_R);
    p.px(Math.round(x - ux * 3), Math.round(y - uy * 3), F_R);
    p.glow(x, y, 4, F_O, f === 0 ? 0.4 : 0.25);
  });
}

// 몸 색 공(juggling): 고양이는 털실 뭉치, 강아지는 공. 외곽선 C[0]
function ball(p, C, S, x, y, sq) {
  const g = new Grid(Math.floor(x) - 8, Math.floor(y) - 8, 16, 16), r = 3.6;
  g.shade(x - 5, y - 5, x + 5, y + 5, (px, py) => {
    const u = (px - x) / (r * (1 + sq)), v = (py - y) / (r * (1 - sq));
    if (u * u + v * v > 1) return 0;
    if (S.stripes ? Math.abs(Math.sin((u * 1.4 + v) * 3.1)) < 0.3 : Math.abs(v + u * 0.3) < 0.22) return C[2];
    return -0.6 * u - 0.8 * v > 0.55 ? C[6] : 0.4 * u + 0.9 * v > 0.5 ? C[3] : C[5];
  });
  g.outline(C[0]);
  g.draw(p);
  p.glow(x, y, 8, C[5], 0.18);
}

// 지휘봉(conducting): 손에서 위로 뻗은 흰 막대, 나무 손잡이, 빛나는 끝
function baton(p, hx, hy, a) {
  const L = 9, ca = Math.cos(a), sa = Math.sin(a);
  // 밝은 배경에서도 보이게 막대 아래쪽에 진한 그림자 줄
  for (let d = 1; d <= L - 1; d += 0.5) p.px(Math.round(hx + ca * d + 0.6), Math.round(hy + sa * d + 0.9), K2);
  for (let d = -1.5; d <= L; d += 0.5) p.px(Math.round(hx + ca * d), Math.round(hy + sa * d), d < 1 ? W_M : d > L - 1 ? WHITE : K5);
  p.px(Math.round(hx - ca * 2), Math.round(hy - sa * 2), W_D);
  p.glow(hx + ca * L, hy + sa * L, 6, WHITE, 0.35);
}

const idleP = (S) => idlePose(S, 2.5);
const spr = (age, hz, damp) => spring(age, hz, damp);
const jitter = (f, n = 1) => ((f * 7) % 3) - 1;

export const STATES = {
  idle: (S) => ({
    desc: `A ${S.id} sits and breathes slowly, blinks once and sways its tail.`,
    duration: 2.5,
    fps: 12,
    loop: true,
    pose: idlePose(S, 2.5),
  }),

  "idle-hop": (S) => {
    const I = idleP(S);
    return {
      desc: `The ${S.id} crouches, springs straight up with its legs stretched out, lands squashed and settles back to sitting.`,
      duration: 1.5,
      fps: 30,
      loop: false,
      pose: (t) => {
        if (t < 0.12) {
          const k = sm(t / 0.12);
          return { ...I(0), sy: 1 - 0.16 * k, sx: 1 + 0.1 * k, ear: -0.4 * k, tail: 0 };
        }
        if (t < 0.7) {
          const u = seg(t, 0.12, 0.7), h = 14 * 4 * u * (1 - u), st = u < 0.3 ? 1 + 0.12 * (1 - u / 0.3) : 1;
          return { sit: lerp(1, 0.25, sm(u * 3)) * (u < 0.85 ? 1 : 1), y: -h, sy: st, sx: 1 / Math.sqrt(st), legs: [[-1, 1.2], [1, 1.2], [-1, 1.2], [1, 1.2]], ear: 0.9, tailUp: 0.8, tail: Math.sin(u * 6), eye: u > 0.35 && u < 0.6 ? "happy" : "open", mouth: S.muzzle ? "tongue" : "" };
        }
        const age = t - 0.7, k = Math.exp(-age * 7) * Math.cos(age * 22);
        const settle = sm(seg(t, 0.7, 1.15));
        if (t >= 1.2) return I(0);
        return { ...I(0), sit: lerp(0.25, 1, settle), sy: 1 - 0.18 * k, sx: 1 + 0.12 * k, ear: 0.3 * (1 - settle), eye: t < 0.8 ? "blink" : "open" };
      },
    };
  },

  walk: (S) => ({
    desc: `The ${S.id} trots right on the spot: diagonal legs step in turn, the body, ears and tail bob.`,
    duration: 0.75,
    fps: 24,
    loop: true,
    center: true,
    sheet: { stride_px: 12 },
    pose: (t) => {
      const ph = (t / 0.75) * TAU;
      const legOf = (o) => [-2.2 * Math.cos(ph + o), -1.8 * Math.max(0, Math.sin(ph + o))];
      const a = legOf(0), b = legOf(Math.PI);
      return {
        sit: 0,
        y: -0.8 * Math.abs(Math.sin(ph)),
        legs: [a, b, b, a],
        hy: 0.5 * Math.sin(ph * 2),
        tail: Math.sin(ph * 2) * 0.8,
        tailUp: S.tail === "long" ? 0.5 : 0.6,
        ear: 0.2 * Math.sin(ph * 2),
        mouth: S.muzzle ? "tongue" : "",
      };
    },
  }),

  enter: (S) => {
    const I = idleP(S), T_LAND = 0.4, FALL = 36; // 처음 발의 높이: 귀 끝이 캔버스 위 끝(-72) 안에 들어온다
    return {
      desc: `The ${S.id} drops in from above with its legs spread, lands softly in a puff of dust, shakes itself and sits down.`,
      duration: 1.6,
      fps: 30,
      loop: false,
      feetT: T_LAND,
      sheet: { feet_frame: Math.round(T_LAND * 30) },
      pose: (t) => {
        if (t < T_LAND) {
          const u = t / T_LAND, y = -FALL * (1 - u * u);
          return { sit: 0, y, sy: 1.08, sx: 0.95, legs: [[-1.5, 1.5], [1.5, 1.5], [-1.5, 1.5], [1.5, 1.5]], ear: 1, tailUp: 1, eye: "wide", mouth: "o" };
        }
        if (t >= 1.35) return I(0);
        const age = t - T_LAND, k = Math.exp(-age * 9) * Math.cos(age * 24);
        const shake = t > 0.7 && t < 1.0 ? Math.sin((t - 0.7) * 60) : 0;
        const settle = sm(seg(t, 1.0, 1.3));
        return {
          sit: settle,
          sy: 1 - 0.24 * k,
          sx: 1 + 0.16 * k,
          hx: shake * 1.2,
          tail: shake,
          ear: shake * 0.6,
          eye: t < 0.55 ? "shut" : shake ? "blink" : "open",
        };
      },
      front: (p, t, C, A, P) => {
        // 떨어질 때 속도선, 닿으면 양옆으로 먼지
        if (t < T_LAND && t > 0.1) {
          const y = -FALL * (1 - (t / T_LAND) ** 2);
          for (const dx of [-8, -2, 5]) p.line(P.x + dx, y - 34, P.x + dx, y - 28 - Math.abs(dx) * 0.3, K3);
        }
        const age = t - T_LAND;
        if (age >= 0 && age < 0.35) {
          const u = age / 0.35;
          for (const s of [-1, 1]) for (const i of [0, 1]) puff(p, P.x + s * (12 + u * 8 + i * 4), -1.5 - u * 3 - i, (1.8 - i * 0.5) * (1 - u * 0.6), K5, K4);
        }
      },
    };
  },

  exit: (S) => {
    const I = idleP(S), T_POP = 0.5;
    return {
      desc: `The ${S.id} shivers, fluffs up and squeezes its eyes shut, then vanishes with a pop.`,
      duration: 0.9,
      fps: 30,
      loop: false,
      sheet: { pop_frame: Math.round(T_POP * 30) },
      pose: (t) => {
        if (t >= T_POP) return { ...I(0), hidden: true };
        const u = t / T_POP, f = Math.round(t * 30);
        return { ...I(0), x: (u > 0.3 ? jitter(f) : 0) * (0.4 + u), sx: 1 + 0.18 * sm(u), sy: 1 + 0.12 * sm(u), fur: sm(u * 1.3), tailPuff: sm(u), ear: -0.6, eye: u > 0.25 ? "shut" : "open", mouth: u > 0.5 ? "o" : "" };
      },
      hide: (t) => t >= T_POP,
      front: (p, t, C, A, P) => {
        if (t < T_POP) {
          p.glow(P.x, -12, 18, C[5], 0.25 * (t / T_POP));
          return;
        }
        // 펑: 털 뭉치 몇 개가 사방으로 날아가며 작아진다
        const age = t - T_POP;
        for (let i = 0; i < 7; i++) {
          const an = (i / 7) * TAU + 0.3, v = 30 + (i % 3) * 8, x = P.x + Math.cos(an) * v * age, y = Math.min(-1, -12 + Math.sin(an) * v * age + 40 * age * age);
          if (age < 0.3) p.dot(x, y, i % 2 ? C[5] : C[4], 1.1 - age / 0.3);
          if (age < 0.15) p.dot(x + 1, y, C[4], 1);
        }
      },
    };
  },

  thinking: (S) => {
    const I = idleP(S), D = 3;
    const ROLL = [[0, [-1, -1]], [0.75, [0, -1]], [1.5, [1, -1]], [2.25, [0, -1]]];
    const look = (t) => ROLL.reduce((v, [k, x]) => (t >= k ? x : v), ROLL[0][1]);
    return {
      desc: `The ${S.id} sits with a paw to its chin and looks up, eyes wandering; three thought bubbles rise over its head and pop.`,
      duration: D,
      fps: 12,
      loop: true,
      center: true,
      pose: (t) => ({ ...I(t * (2.5 / D)), look: look(t), hy: -0.6, arm: [6.5, -15.5], tail: Math.sin((t / D) * TAU * 2) * 0.8, eye: t >= 1.92 && t < 2.08 ? "blink" : "open" }),
      front: (p, t, C, A, P) => {
        const top = topOf(S, A) - 1, x0 = A.head[0] + 5;
        const on = (a, b) => t >= a && t < b;
        const pop = 2.5;
        if (on(0.25, pop)) bubble(p, x0, top + 1, 1);
        if (on(0.5, pop)) bubble(p, x0 + 4, top - 4, 1.8);
        if (on(0.8, pop)) {
          const k = sm(seg(t, 0.8, 1.0)), cx = x0 + 10, cy = top - 14;
          cloud(p, [[-4, 1, 3.6], [0, -1.5, 4.4], [4, 1, 3.6], [0, 2.5, 3.8]].map(([ox, oy, r]) => [cx + ox * k, cy + oy * k, r * k]));
          [1.08, 1.33, 1.58].forEach((d, i) => t >= d && p.px(Math.round(cx - 3 + i * 3), Math.round(cy + 1), K1));
        }
        if (on(pop, pop + 0.17)) {
          const cx = x0 + 10, cy = top - 14, u = (t - pop) / 0.17;
          for (let a = 0; a < TAU; a += 0.6) p.dot(cx + Math.cos(a) * (6 + u * 4), cy + Math.sin(a) * (4 + u * 3), K4, 1.2 - u);
        }
      },
    };
  },

  typing: (S) => {
    const I = idleP(S), D = 2;
    const tapAt = (t) => {
      for (let i = TAPS.length - 1; i >= 0; i--) if (t >= TAPS[i]) return { i, age: t - TAPS[i] };
      return { i: -1, age: 0 };
    };
    return {
      desc: `The ${S.id} sits at a small laptop on its right and taps two keys in turn with its front paws, pausing once to read the screen.`,
      duration: D,
      fps: 12,
      loop: true,
      center: true,
      pose: (t) => {
        const { i, age } = tapAt(t), typing = t < 1.5, hit = typing && age < 1 / 12 + 1e-6;
        const near = i % 2 === 0, up = (on) => (on && hit ? 0 : -3.5);
        return {
          ...I(t * 1.25),
          look: [1, 1],
          hx: 1,
          hy: hit ? 0.6 : 0,
          arm: [KEYS[0] - 1, -4 + (typing ? up(near) : -3)],
          arm2: [KEYS[1] - 1, -4 + (typing ? up(!near) : -3)],
          eye: t >= 1.6 && t < 1.7 ? "blink" : "open",
        };
      },
      front: (p, t, C, A, P) => {
        const { i, age } = tapAt(t), typing = t < 1.5, hit = typing && age < 1 / 12 + 1e-6;
        laptop(p, P.x, i + 1, hit ? KEYS[i % 2] : null);
      },
    };
  },

  building: (S) => {
    const I = idleP(S), D = 2;
    // 1초에 한 번 친다: 맞은 프레임(0) → 천천히 들어 올림 → 잠깐 멈춤 → 빠르게 내려침
    const swing = (t) => {
      const u = ((t % 1) + 1) % 1;
      if (u < 0.1) return { a: 0.45, g: [11, -11], f: Math.round(u * 12) };
      if (u < 0.6) {
        const k = ease.inOutQuad(seg(u, 0.1, 0.6));
        return { a: lerp(0.45, -1.35, k), g: [lerp(11, 13, k), lerp(-11, -17, k)], f: 9 };
      }
      if (u < 11 / 12) return { a: -1.35, g: [13, -17], f: 9 };
      return { a: -0.45, g: [12.5, -14], f: 11 };
    };
    return {
      desc: `The ${S.id} sits and hammers the wooden block in front of it with a small hammer; each hit throws two or three sparks.`,
      duration: D,
      fps: 12,
      loop: true,
      center: true,
      pose: (t) => {
        const w = swing(t);
        return { ...I(t * 1.25), arm: w.g, look: [1, 1], hx: w.f < 2 ? 1 : 0, hy: w.f < 2 ? 0.8 : 0, eye: w.f < 2 ? "shut" : "open", tilt: w.f < 2 ? 0.05 : 0 };
      },
      back: (p, t, C, A, P) => block(p, P.x),
      front: (p, t, C, A, P) => {
        const w = swing(t), [gx, gy] = A.legs[3][1];
        const [hx, hy] = hammer(p, gx, gy - 0.5, w.a);
        // 앞발이 자루를 감싼다
        p.px(Math.round(gx), Math.round(gy - 1), C[5]), p.px(Math.round(gx) - 1, Math.round(gy - 1), C[4]);
        if (w.f < 2) sparks(p, hx, BTOP - 0.5, Math.round(((t % 1) + 1) % 1 * 12), Math.floor(t));
      },
    };
  },

  juggling: (S) => {
    const I = idleP(S), D = 2, T = 1, CONTACT = 0.25, APEX = 26;
    const phase = (t) => ((t % T) + T) % T / T;
    return {
      desc: `The ${S.id} sits and bounces a ball in its own colour off its nose; the head dips on each catch and pushes back up, eyes following the ball.`,
      duration: D,
      fps: 12,
      loop: true,
      pose: (t) => {
        const u = phase(t), press = u < CONTACT ? Math.sin((u / CONTACT) * Math.PI) : 0;
        const air = u >= CONTACT ? (u - CONTACT) / (1 - CONTACT) : 0, h = 4 * air * (1 - air);
        return { ...I(t * 1.25), hy: press * 1.6 - (u >= CONTACT && u < 0.35 ? 0.8 : 0), look: [0.5, h > 0.5 ? -1.4 : -1], eye: "open", mouth: press > 0.5 ? "o" : S.muzzle ? "tongue" : "" };
      },
      front: (p, t, C, A, P) => {
        const u = phase(t), top = topOf(S, A) + (S.ears === "pointy" ? 2 : -2);
        const air = u >= CONTACT ? (u - CONTACT) / (1 - CONTACT) : 0, h = 4 * air * (1 - air);
        const press = u < CONTACT ? Math.sin((u / CONTACT) * Math.PI) : 0;
        ball(p, C, S, A.head[0] + 2.5, top - 1 - APEX * h, press * 0.25 - (air > 0 && air < 0.2 ? 0.15 : 0));
      },
    };
  },

  conducting: (S) => {
    const I = idleP(S), D = 2, BEAT = 0.5;
    // 4박자 지휘 손 자리: 아래, 왼쪽, 오른쪽, 위. 박자 사이에는 위로 튀어 오른다
    const ICTUS = [[13, -13], [10, -15.5], [16, -16], [12.5, -22]];
    const hand = (t) => {
      const b = Math.floor(t / BEAT) % 4, u = (t % BEAT) / BEAT, a = ICTUS[b], c = ICTUS[(b + 1) % 4];
      const k = ease.inOutQuad(u), up = 3.5 * Math.sin(Math.PI * Math.min(1, u * 1.3));
      return { pos: [lerp(a[0], c[0], k), lerp(a[1], c[1], k) - up], beat: u < 1 / 6 + 1e-6, b };
    };
    return {
      desc: `The ${S.id} sits and waves a baton in a four-beat pattern, nodding on every beat (the renderer draws the small pets beside it).`,
      duration: D,
      fps: 12,
      loop: true,
      center: true,
      sheet: { beat_frames: [0, 6, 12, 18] },
      pose: (t) => {
        const H = hand(t);
        return { ...I(t * 1.25), arm: H.pos, hy: H.beat ? 1 : 0, look: [1, 0], eye: H.beat && H.b === 0 ? "happy" : "open", tail: Math.sin((t / BEAT) * Math.PI) };
      },
      front: (p, t, C, A, P) => {
        const H = hand(t), [hx, hy] = A.legs[3][1];
        baton(p, hx, hy - 0.5, -1.0 + (H.pos[0] - 12.5) * 0.06 - (H.beat ? 0.25 : 0));
        p.px(Math.round(hx), Math.round(hy - 1), C[5]);
      },
    };
  },

  mini: (S) => ({
    desc: `A ${S.id} half the size hops on every beat (0.5 s), in time with conducting's beat_frames.`,
    duration: 2,
    fps: 12,
    loop: true,
    k: 0.55,
    center: true,
    size: [48, 44],
    origin: [24, 38],
    sheet: { beat_frames: [0, 6, 12, 18] },
    pose: (t) => {
      const u = ((t % 0.5) + 0.5) % 0.5 / 0.5;
      if (u < 1 / 6) return { k: 0.55, sit: 1, sy: 0.85, sx: 1.12, eye: "happy", tail: 0 };
      const a = (u - 1 / 6) / (5 / 6), h = 4 * a * (1 - a);
      return { k: 0.55, sit: 1, y: -6 * h, sy: 1 + 0.1 * (1 - a), sx: 0.96, legs: [[0, 0.6], [0, 0.6], [0, 0.6], [0, 0.6]], ear: 0.8, tail: Math.sin(a * Math.PI) };
    },
  }),

  waiting: (S) => {
    const I = idleP(S), D = 2;
    return {
      desc: `The ${S.id} sits facing you with ears up, bobbing on every beat and waving a paw, while an exclamation mark bounces over its head.`,
      duration: D,
      fps: 12,
      loop: true,
      center: true,
      pose: (t) => {
        const B = bangPose(t), land = B.tick >= 0 ? Math.exp(-B.tick * 4) * Math.cos(B.tick * 9) : 0;
        const wave = Math.sin((t / D) * TAU * 4);
        return { ...I(0), sy: 1 - 0.1 * land + (B.u > 0.12 && B.u < 0.62 ? 0.04 : 0), sx: 1 + 0.06 * land, ear: 1, look: [-0.4, 0], arm: [9 + wave, -21 - Math.abs(wave)], tail: Math.sin((t / D) * TAU * 6), tailUp: 0.6, mouth: S.muzzle ? "tongue" : "o" };
      },
      front: (p, t, C, A, P) => {
        const B = bangPose(t), top = topOf(S, A) - 1;
        // 키 큰 펫에서도 튀어 오른 느낌표가 캔버스 위 끝(-72) 안에 남게 낮춘다
        const fy = Math.max(top - 3, -38) + B.y, x = Math.round(A.head[0]);
        ticks(p, BANG[4], x, fy - 9, B.tick);
        bang(p, BANG, x, fy, B.sx, B.sy, B.flash);
        const pulse = B.tick >= 0 ? 1 - B.tick : 0;
        p.glow(x, fy - 9, 16, BANG[1], 0.45 + 0.3 * pulse);
        p.glow(x, fy - 9, 6, BANG[2], 0.28 + 0.2 * pulse);
      },
    };
  },

  done: (S) => {
    const I = idleP(S), CROUCH = 0.1, LIFT = 0.16, APEX = 0.34, LAND = 0.52, JUMP = 18;
    return {
      desc: `The ${S.id} crouches, leaps up, a golden sparkle bursts at the top with its eyes smiling shut, then it lands and sits.`,
      duration: 1,
      fps: 30,
      loop: false,
      pose: (t) => {
        if (t < CROUCH) {
          const k = sm(t / CROUCH);
          return { ...I(0), sy: 1 - 0.18 * k, sx: 1 + 0.12 * k, ear: -0.3 * k };
        }
        if (t < LAND) {
          const u = seg(t, CROUCH, LAND), h = JUMP * 4 * u * (1 - u), st = t < LIFT + 0.06 ? 1.12 : 1;
          return { sit: lerp(1, 0.35, sm(u * 4)), y: -h, sy: st, sx: 1 / Math.sqrt(st), legs: [[-1, 1.5], [1.5, 1], [-1, 1.5], [1.5, 1]], arm: t > LIFT ? [9, -19] : null, ear: 1, tailUp: 1, tail: Math.sin(u * 8), eye: t > 0.22 ? "happy" : "open", mouth: S.muzzle ? "tongue" : "open" };
        }
        if (t >= 0.9) return I(0);
        const age = t - LAND, k = Math.exp(-age * 8) * Math.cos(age * 22), settle = sm(seg(t, LAND, 0.85));
        return { ...I(0), sit: lerp(0.35, 1, settle), sy: 1 - 0.2 * k, sx: 1 + 0.14 * k, eye: t < 0.75 ? "happy" : "open", mouth: t < 0.75 ? (S.muzzle ? "tongue" : "open") : "" };
      },
      front: (p, t, C, A, P) => {
        if (t < APEX - 0.04 || t > 0.8) return;
        const age = t - (APEX - 0.04), cx = A.head[0] + 2, cy = topOf(S, A) + 1;
        if (age < 0.08) sparkle(p, cx, cy, 5 - age * 30, GOLD[2], GOLD[0], 0.6);
        for (let i = 0; i < 6; i++) {
          const an = (i / 6) * TAU - Math.PI / 2 + 0.3, d = 6 + age * 40, x = cx + Math.cos(an) * d, y = cy + Math.sin(an) * d * 0.8 + age * age * 30;
          const arm = Math.max(0, 2.6 - age * 5);
          if (arm >= 1) sparkle(p, x, y, arm, GOLD[2], GOLD[1], 0.3);
          else p.dot(x, y, GOLD[i % 2 ? 1 : 2], 1.2 - age * 2);
        }
      },
    };
  },

  error: (S) => {
    const D = 1.5;
    const P0 = (t) => {
      const w = Math.sin((t / D) * TAU * 2);
      return { sit: 0, sy: 0.62 + 0.04 * w, sx: 1.2 - 0.03 * w, hy: 5.5, hx: 1, legs: [[-3, 0], [2.5, 0], [-3.5, 0], [3.5, 0]], ear: -1, eye: "x", mouth: "tongue", tail: 0.3 * w, tailUp: -0.2 };
    };
    return {
      desc: `The ${S.id} lies flattened and wobbling, eyes turned to X, while three stars circle over its head.`,
      duration: D,
      fps: 24,
      loop: true,
      center: true,
      pose: P0,
      back: (p, t, C, A, P) => starRing(p, t, D, A.head[0], A.head[1] - S.head[1] * 0.62 - 6, 11, 3, "back"),
      front: (p, t, C, A, P) => {
        const cy = A.head[1] - S.head[1] * 0.62 - 6;
        starRing(p, t, D, A.head[0], cy, 11, 3, "front");
        p.glow(A.head[0], cy, 18, STARC[1], 0.12);
      },
    };
  },

  glare: (S) => {
    const D = 2, SNORT = 1.25, BEATS = [0.1, SNORT + 0.05];
    const throb = (t) => BEATS.some((b) => t >= b && t < b + 0.17);
    return {
      desc: `The ${S.id} stands glaring to the right: narrowed eyes, ears back, fur and tail puffed; it snorts and an anger mark throbs twice.`,
      duration: D,
      fps: 12,
      loop: true,
      pose: (t) => {
        const inhale = t < SNORT ? sm(t / SNORT) : 1 - sm((t - SNORT) / 0.4);
        return { sit: 0, sy: 1 + 0.07 * inhale + (S.tail === "long" ? 0.04 : 0), sx: 1 - 0.02 * inhale, y: S.tail === "long" ? -0.5 : 0, hx: 0.5, hy: 0.5, fur: 0.7 + 0.3 * inhale, tailPuff: 1, tailUp: 1, tail: 0.2, ear: -1, eye: "squint", look: [1, 0], mouth: t >= SNORT && t < SNORT + 0.3 ? "teeth" : S.muzzle ? "teeth" : "" };
      },
      front: (p, t, C, A, P) => {
        const top = topOf(S, A);
        vein(p, Math.round(A.head[0] + S.head[0] + 2), Math.round(top + (S.ears === "pointy" ? 4 : -1)), throb(t));
        const age = t - SNORT;
        if (age >= 0 && age < 0.55) {
          const u = age / 0.55, nx = A.head[0] + S.head[0] + (S.muzzle ? 3 : 1), ny = A.head[1] + 1.5;
          for (const s of [0, 1]) puff(p, nx + 2 + u * 7 + s * 2, ny + (s ? 1 : -1) * (1 + u * 2) - u * 2, (1.6 - s * 0.4) * (1 - u * 0.7), K5, K4);
        }
      },
    };
  },

  fight: (S) => {
    const D = 1;
    const lunge = (t) => {
      const c = Math.floor(t / 0.5), u = (t % 0.5) / 0.5, s = c ? 0.75 : 1;
      if (u < 0.3) {
        const k = sm(u / 0.3);
        return { x: -3 * k * s, sx: 1 - 0.08 * k, sy: 1 - 0.1 * k, arm: null, hit: false };
      }
      if (u < 0.45) {
        const k = sm(seg(u, 0.3, 0.45));
        return { x: lerp(-3, 8, k) * s, sx: 1 + 0.12 * k, sy: 1 - 0.04 * k, arm: [lerp(8, 15, k), lerp(-4, -11, k)], hit: false };
      }
      if (u < 0.6) return { x: 8 * s, sx: 0.84, sy: 1.12, arm: [13, -9], hit: true };
      const k = sm(seg(u, 0.6, 1));
      return { x: lerp(8, 0, k) * s, sx: 1 + 0.06 * Math.sin(k * Math.PI), sy: 1, arm: null, hit: false };
    };
    return {
      desc: `The ${S.id} draws back, pounces forward (right) with a paw out, squashes on impact and bounces back; twice per second.`,
      duration: D,
      fps: 24,
      loop: true,
      pose: (t) => {
        const L = lunge(t);
        return { sit: 0, x: L.x, sx: L.sx, sy: L.sy, arm: L.arm, fur: 0.6, tailPuff: 0.6, tailUp: 1, ear: -1, eye: L.hit ? "shut" : "squint", look: [1, 0], mouth: "teeth", tail: L.hit ? 0.6 : 0 };
      },
    };
  },

  shocked: (S) => {
    const D = 1.5, FPS = 24, FS = 8, FR = 12;
    const fOf = (t) => Math.round(t * FPS);
    return {
      desc: `The ${S.id} is struck by lightning: its skeleton flashes through twice, it shivers with fur on end, then smoulders and smoke rises.`,
      duration: D,
      fps: FPS,
      loop: true,
      pose: (t) => {
        const f = fOf(t);
        if (f < FS) return { sit: 0, look: [0, -1], ear: 0.6, eye: "open" };
        const flash = f === FS || f === FS + 1 || f === FR ? "bright" : f === FS + 2 || f === FS + 3 || f === FR + 1 ? "dark" : null;
        const after = f - FR - 2, shiver = after >= 0 ? jitter(f) * Math.max(0, 1 - after / 14) : 0;
        const calm = after > 18 ? sm((after - 18) / 8) : 0;
        return { sit: 0, flash, x: shiver, sy: 1.05 - 0.05 * calm, fur: 1 - 0.6 * calm, tailPuff: 1 - calm, tailUp: 1 - calm, ear: 1 - 1.5 * calm, eye: after > 14 ? (f % 12 < 2 ? "blink" : "open") : "wide", mouth: "o" };
      },
      overBody: (g, t, C, A, P) => {
        // 그을음: 등과 머리 위 몇 칸
        const f = fOf(t);
        if (f < FS + 4 || P.flash) return;
        const [bx, by, brx, bry] = A.body;
        for (const [ux, oy] of [[-0.5, 0], [0, 0], [0.3, 1], [0.6, 0]]) {
          const x = Math.round(bx + ux * brx), y = Math.round(by - bry * Math.sqrt(1 - ux * ux) + 0.5 + oy);
          if (g.get(x, y)) g.set(x, y, SOOT);
        }
        const hx = Math.round(A.head[0]), hy = Math.round(A.head[1] - S.head[1] + 1);
        if (g.get(hx, hy)) g.set(hx, hy, SOOT), g.set(hx + 1, hy, SOOT);
      },
      front: (p, t, C, A, P) => {
        const f = fOf(t);
        if (f >= FS && f <= FR + 1) {
          // 번쩍일 때 몸 둘레 전기
          for (let i = 0; i < 6; i++) {
            const an = (i / 6) * TAU + f, r = 15 + (i % 2) * 3, x = A.body[0] + Math.cos(an) * r, y = A.body[1] - 4 + Math.sin(an) * r * 0.7;
            p.px(Math.round(x), Math.round(y), i % 2 ? SCREEN : WHITE), p.px(Math.round(x) + 1, Math.round(y) + 1, hex("#3b7bd4"));
          }
          p.glow(A.body[0], A.body[1] - 4, 26, SCREEN, 0.35);
        }
        if (f > FR + 2) {
          // 연기: 등에서 두 줄기가 올라가며 흔들린다
          for (let i = 0; i < 4; i++) {
            const age = ((t - (FR + 3) / FPS + i * 0.22) % 0.9 + 0.9) % 0.9, u = age / 0.9;
            const x = A.body[0] + (i % 2 ? 3 : -4) + Math.sin(age * 9 + i) * 1.5, y = A.body[1] - A.body[3] - 2 - age * 22;
            puff(p, x, y, 1.6 * (1 - u * 0.5), u < 0.5 ? K3 : K4, u < 0.5 ? K2 : K3);
          }
        }
      },
    };
  },

  held: (S) => {
    // 마우스가 정수리(목덜미)를 집어 들었다: 머리는 집힌 자리에 그대로 있고, 몸은 아래로 늘어져 좌우로 천천히
    // 흔들린다(아래로 갈수록 크게, 다리와 꼬리는 한 박자 늦게). 눈은 동그랗게, 입은 작게 o. 감전(shocked)과 달리
    // 번쩍임·뼈·털 곤두섬은 없다. 2026-12-17 사용자 결정(드래그 중 상태), 초안
    const D = 2.5, SW = 2.2, HX = -1.5, HY = -2.5, Y = -8, SY = 1.2;
    const sway = (t, lag = 0) => Math.sin((t / D) * TAU - lag);
    const pose = (t) => {
      const b = SW * sway(t, 0.25), l = SW * 0.8 * sway(t, 0.8), blink = t >= 1.62 && t < 1.8;
      return {
        sit: 1, sy: SY, sx: 0.94, y: Y, x: b, hx: HX - b / 0.94, hy: HY, tilt: -0.22 + 0.05 * sway(t, 0.25),
        // 뒷다리는 엉덩이 아래로 곧게 늘어져 발끝이 아래를 향하고, 앞발은 가슴 앞에 웅크려 모은다
        legs: [[-3.2 + l, 5.6], [0, 0], [-2.6 + l, 6.2], [0, 0]], footDown: 1,
        arm: [4.5 + l * 0.3, -11], arm2: [2.2 + l * 0.3, -10.5],
        tail: 0.9 * sway(t, 1.3), tailDown: 1,
        ear: 0.3,
        eye: blink ? "blink" : "open", look: [0, -1], mouth: "o",
      };
    };
    return {
      desc: `Picked up by the scruff, the ${S.id} hangs below its held head and sways gently; legs and tail trail, eyes look up, a small o mouth, a bead of sweat.`,
      duration: D,
      fps: 12,
      loop: true,
      center: true,
      pose,
      // 집힌 점: 정수리(귀 사이) 위 끝. 머리는 흔들리지 않으므로 모든 프레임에서 같다
      grab: (A) => [Math.round(A.head[0]), Math.round(A.head[1] - S.head[1] * A.P.sy) - 3],
      overBody: (g, t, C, A) => {
        // 집혀 당겨진 목덜미 살: 정수리 위로 작게 솟은 꼭지(외곽선 포함)
        const x = Math.round(A.head[0]), y = Math.round(A.head[1] - S.head[1] * A.P.sy);
        g.set(x - 1, y - 3, C[0]), g.set(x, y - 3, C[0]);
        g.set(x - 2, y - 2, C[0]), g.set(x - 1, y - 2, C[5]), g.set(x, y - 2, C[4]), g.set(x + 1, y - 2, C[0]);
        g.set(x - 2, y - 1, C[0]), g.set(x - 1, y - 1, C[4]), g.set(x, y - 1, C[4]), g.set(x + 1, y - 1, C[3]), g.set(x + 2, y - 1, C[0]);
        g.set(x - 1, y, C[4]), g.set(x, y, C[4]), g.set(x + 1, y, C[3]);
      },
      front: (p, t, C, A, P) => {
        // 흔들림 선: 몸 아래쪽이 빠르게 지나갈 때 지나온 쪽에 짧은 호 두 줄
        const vel = Math.cos((t / D) * TAU - 0.25);
        if (Math.abs(vel) >= 0.55) {
          const side = vel > 0 ? -1 : 1, [qx, qy, qrx] = A.haunch, n = Math.abs(vel) > 0.85 ? 2 : 1;
          for (let j = 0; j < n; j++)
            for (let yy = Math.round(qy - 4 + j * 2); yy <= Math.round(qy + 4 - j); yy++) {
              const bend = Math.abs(yy - qy) * 0.35;
              p.px(Math.round(qx + side * (qrx + 3 + j * 3 - bend)), yy, K3);
            }
        }
        // 식은땀 한 방울: 머리 오른쪽 위
        const hx = Math.round(A.head[0] + S.head[0] * A.P.sx + 3), hy = Math.round(A.head[1] - S.head[1] * 0.6 + Math.sin((t / D) * TAU * 2) * 0.6);
        const DROP = SCREEN, EDGE = hex("#3b7bd4");
        for (const [dx, dy, c] of [[0, -2, EDGE], [-1, -1, EDGE], [0, -1, DROP], [1, -1, EDGE], [-1, 0, EDGE], [0, 0, WHITE], [1, 0, DROP], [2, 0, EDGE], [-1, 1, EDGE], [0, 1, DROP], [1, 1, DROP], [2, 1, EDGE], [0, 2, EDGE], [1, 2, EDGE]]) p.px(hx + dx, hy + dy, c);
      },
    };
  },
};

export function makeState(S, name) {
  return build(S, name, STATES[name](S));
}
