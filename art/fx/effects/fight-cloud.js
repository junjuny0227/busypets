// fight-cloud — 연출: 두 펫 사이의 만화 먼지 구름. 몽글몽글한 덩이들이 끓듯 부풀었다 줄며 흔들리고, 가장자리에서
// 주먹·발 실루엣, 노란 별이 번갈아 튀어나왔다 들어가고, 위로 "POW!"·"BAM!"이 차례로 떨어져 박힌다. 바닥에는 먼지가
// 굴러 나온다. 색은 중립(흰색, 회색, 노랑). 24fps 반복 2초(계획 3 Task 7). anchor between: pivot(바닥 가운데)을
// 두 펫 pivot의 가운데에 맞춘다. 두 펫(slime/fight)의 앞쪽 절반이 구름 양 끝에 가려진다.
//
// 만화 충격 기호(잉크 테두리, 아래로 떨어져 박히는 글자, 별)는 pixelfx src/fx/explosions/cartoon-pow.js(MIT,
// Copyright (c) 2026 Patch)의 방식을 가져와 새로 그렸다. 구름 덩이·윤곽은 pixelfx src/fx/critters/_lib.js의 Grid를 쓴다.
import { fit, ease, clamp, rand, star, TAU } from "../../core/index.js";
import { Grid } from "../critters/_lib.js";

export const meta = {
  name: "Fight cloud",
  desc: "A comic brawl cloud: boiling white puffs that shudder, fists, feet and stars popping out in turn, POW! and BAM! slamming in on top, dust rolling out on the floor.",
  tags: ["busypets", "cartoon", "comic", "fight", "dust", "cloud", "loop"],
  size: [112, 72],
  origin: [56, 68],
  duration: 2,
  loop: true,
  fps: 24,
  bg: "ground",
  options: {
    // 구름(중립 회색), 어두운 것부터: 잉크, 그림자, 회색, 밝은 회색, 흰색
    palette: ["#23242c", "#6f7280", "#a9acb8", "#dcdee6", "#ffffff"],
    // 별과 글자(노랑), 어두운 것부터
    accent: ["#8a4b12", "#e08a1e", "#ffcc33", "#fff3a0"],
    seed: 3,
  },
};

const D = meta.duration;
const GRID = new Grid(-56, -68, 112, 72);
const BOIL = 12; // 덩이는 12Hz로 끓는다(손으로 그린 만화 구름처럼 한 장씩 바뀐다)
const CY = -20; // 구름 가운데 높이

// 구름 덩이: 타원 둘레와 가운데에 놓인 원들. 각자 정수 번 부풀고(D 안에서 이음매 없음), 앞쪽 덩이가 뒤에 겹친다
const LUMPS = [
  [-14, -6, 8], [-5, -14, 9], [8, -14, 9], [16, -4, 8], // 위
  [0, 0, 10], // 가운데
  [-19, 6, 7], [19, 6, 7], // 양 끝(펫의 안쪽 절반을 가리는 곳)
  [-8, 10, 8], [7, 10, 8], // 아래(앞)
].map(([x, y, r], i) => ({ x, y: CY + y, r, k: 3 + (i % 4), ph: rand(i, 7) * TAU }));

// 튀어나오는 것들: [시각, 종류, 각도(0 = 오른쪽, 위가 음수)]. 0.3초 동안 나왔다 들어간다
const POPS = [
  [0.0, "fist", -0.35], [0.2, "star", -2.3], [0.34, "foot", 2.7], [0.62, "star", -0.9],
  [0.72, "fist", -2.75], [0.9, "star", 0.25], [1.04, "foot", 0.45], [1.18, "star", -1.75],
  [1.32, "fist", -1.2], [1.5, "star", 3.0], [1.62, "foot", 2.35], [1.8, "fist", -0.1],
];
const WORDS = [[0.42, "POW!"], [1.42, "BAM!"]];
const LIFE = 0.3, WORD_LIFE = 0.42;
const ageOf = (t, at) => (((t - at) % D) + D) % D;

function lumpR(L, tq) {
  return L.r + 1.1 * Math.sin((tq / D) * TAU * L.k + L.ph);
}

// 덩이 둘레 위 각도 a의 점(구름 가장자리): 가운데에서 바깥으로 나가며 덩이를 벗어나는 첫 자리
function rim(a, tq) {
  const cx = 0, cy = CY;
  for (let d = 0; d < 60; d += 0.5) {
    const x = cx + Math.cos(a) * d * 1.45, y = cy + Math.sin(a) * d * 0.95;
    if (!LUMPS.some((L) => (x - L.x) ** 2 + (y - L.y) ** 2 <= lumpR(L, tq) ** 2)) return [x, y];
  }
  return [cx, cy];
}

// 주먹: 굵은 팔(구름 안에서 나온다)과 둥근 주먹, 손가락 마디 줄
function fist(g, C, x0, y0, a, k) {
  const L = 3 + 7 * k, ex = x0 + Math.cos(a) * L, ey = y0 + Math.sin(a) * L;
  g.tube([[x0 - Math.cos(a) * 4, y0 - Math.sin(a) * 4], [ex, ey]], 2, C[3]);
  g.ellipse(ex, ey, 4.3, 4, (nx, ny) => (ny < -0.2 ? C[4] : ny > 0.45 ? C[2] : C[3]));
  // 마디: 주먹 앞쪽에 짧은 선 두 줄
  const px = -Math.sin(a), py = Math.cos(a), fx = ex + Math.cos(a) * 1.5, fy = ey + Math.sin(a) * 1.5;
  for (const s of [-1, 1]) g.set(fx + px * s * 1.2, fy + py * s * 1.2, C[1]);
}
// 발: 다리와 앞으로 뻗은 신발 모양 타원
function foot(g, C, x0, y0, a, k) {
  const L = 3 + 6 * k, ex = x0 + Math.cos(a) * L, ey = y0 + Math.sin(a) * L;
  g.tube([[x0 - Math.cos(a) * 4, y0 - Math.sin(a) * 4], [ex, ey]], 1.8, C[3]);
  const fx = ex + Math.cos(a) * 1.5, fy = ey + Math.sin(a) * 1.5;
  g.ellipse(fx, fy, 5, 3.2, (nx, ny) => (ny < -0.3 ? C[4] : ny > 0.4 ? C[2] : C[3]));
  g.set(fx, fy + 2, C[1]), g.set(fx - 1, fy + 2, C[1]), g.set(fx + 1, fy + 2, C[1]);
}

function despeckle(g) {
  const { w, h, c } = g, src = c.slice();
  for (let y = 1; y < h - 1; y++)
    for (let x = 1; x < w - 1; x++) {
      const i = y * w + x, v = src[i];
      if (!v) continue;
      const n = [src[i - 1], src[i + 1], src[i - w], src[i + w]];
      if (n.includes(v)) continue;
      const fill = n.filter(Boolean);
      if (fill.length >= 3) c[i] = fill.sort((a, b) => fill.filter((q) => q === b).length - fill.filter((q) => q === a).length)[0];
    }
}

export function draw(p, t, o) {
  const C = fit(o.palette, 5), Y = fit(o.accent, 4), INK = C[0];
  const tq = Math.floor(t * BOIL) / BOIL;
  // 끓으며 1px씩 흔들린다
  const sx = Math.round(Math.sin((tq / D) * TAU * 9) * 0.9), sy = Math.round(Math.cos((tq / D) * TAU * 7) * 0.6);
  const g = GRID.clear();

  // 1) 튀어나온 팔다리(구름보다 먼저: 뿌리는 구름이 덮는다)
  const stars = [];
  for (const [at, kind, a] of POPS) {
    const age = ageOf(t, at);
    if (age >= LIFE) continue;
    const u = age / LIFE, k = u < 0.35 ? ease.outBack(u / 0.35, 2.2) : u < 0.7 ? 1 : 1 - ease.inQuad((u - 0.7) / 0.3);
    const [rx, ry] = rim(a, tq);
    if (kind === "fist") fist(g, C, rx + sx, ry + sy, a, k);
    else if (kind === "foot") foot(g, C, rx + sx, ry + sy, a, k);
    else stars.push({ x: rx + Math.cos(a) * (4 + 9 * ease.outCubic(u)) + sx, y: ry + Math.sin(a) * (4 + 7 * ease.outCubic(u)) + sy, u, a });
  }

  // 2) 구름: 위쪽이 밝고 아래가 회색. 앞 덩이의 아래쪽 가장자리가 뒤 덩이 위에 회색 곡선으로 남는다
  g.shade(-50, CY - 30, 50, 2, (x, y, out) => {
    let top = -1;
    for (let i = LUMPS.length - 1; i >= 0; i--) {
      const L = LUMPS[i], r = lumpR(L, tq), dx = x - L.x - sx, dy = y - L.y - sy;
      if (dx * dx + dy * dy <= r * r) {
        top = i;
        break;
      }
    }
    if (y > -0.5) return 0;
    // 덩이 사이 틈이 구멍(윤곽이 생긴다)으로 남지 않게 가운데를 타원으로 메운다
    if (top < 0) return ((x - sx) / 21) ** 2 + ((y - CY - sy) / 15) ** 2 <= 1 ? (y > CY + 3 ? C[3] : C[4]) : 0;
    const L = LUMPS[top], r = lumpR(L, tq), dx = x - L.x - sx, dy = y - L.y - sy, d = Math.hypot(dx, dy) / r, ny = dy / r;
    // 만화 구름처럼 덩이마다 오른쪽 아래에 회색 초승달을 둔다(앞 덩이의 초승달이 뒤 덩이 위에 그려져 몽글몽글한
    // 곡선이 된다). 위쪽 덩이는 흰색, 아래쪽 덩이는 밝은 회색 바탕. 공처럼 둥근 음영은 쓰지 않는다(공 더미로 보인다)
    const lower = L.y > CY + 3, base = lower ? 3 : 4;
    const cres = top >= 4 && d > 0.68 && (dx / r) * 0.5 + ny > 0.35;
    return C[cres ? (lower ? 1 : 2) : base];
  });
  // 혼자 떨어진 한 픽셀(덩이가 겹친 틈의 조각)은 이웃 색으로 메운다
  despeckle(g);
  g.outline(INK);
  g.draw(p);

  // 3) 별: 잉크 테두리의 노란 다섯 꼭지 별이 돌며 날아간다
  for (const s of stars) {
    const sc = s.u < 0.25 ? 0.4 + 2.4 * s.u : 1 - 0.6 * Math.max(0, (s.u - 0.6) / 0.4), r1 = 4.6 * sc, r0 = 2 * sc, rot = -Math.PI / 2 + s.u * 2.4;
    if (r1 < 1.5) continue;
    const pts = star(s.x, s.y, r0, r1, 5, rot);
    const pg = star(s.x, s.y, r0 + 1, r1 + 1.2, 5, rot);
    p.poly(pg, INK);
    p.poly(pts, (x, y) => (y < s.y - 0.5 ? Y[3] : y < s.y + 1 ? Y[2] : Y[1]));
    p.glow(s.x, s.y, 7, Y[2], 0.35 * (1 - s.u));
  }

  // 4) 글자: 위에서 떨어져 박히고, 눌렸다 펴지고, 잠깐 버티다 작아지며 사라진다
  for (const [at, word] of WORDS) {
    const age = ageOf(t, at);
    if (age >= WORD_LIFE) continue;
    const u = age / WORD_LIFE, drop = u < 0.2 ? (1 - ease.outBack(u / 0.2, 2.6)) * -10 : 0;
    if (u > 0.85) continue; // 사라질 때는 한 번에(글자를 디더로 흐리지 않는다)
    const y = Math.round(CY - 25 + drop), x = Math.round(sx + (word === "POW!" ? -3 : 3));
    const w = p.measure(word, { font: "big" })[0];
    // 진한 주황 그림자 → 잉크 테두리 → 노란 얼굴(위가 밝다)
    // 글자마다 1px 잉크 테두리(상자처럼 메우지 않는다)와 오른쪽 아래 그림자
    for (const [ox, oy] of [[-1, 0], [1, 0], [0, -1], [0, 1], [-1, -1], [1, -1], [-1, 1], [1, 1], [2, 1], [1, 2], [2, 2]]) p.text(word, x - w / 2 + ox, y + oy, INK, { font: "big" });
    p.text(word, x - w / 2, y, (gx, gy) => (gy < 2 ? Y[3] : gy < 5 ? Y[2] : Y[1]), { font: "big" });
    p.glow(x, y + 3, 14, Y[2], 0.3 * (1 - u));
  }

  // 5) 바닥 먼지: 양쪽 아래로 작은 먼지 덩이가 굴러 나간다(꽉 찬 덩이가 작아지며 사라진다)
  for (let i = 0; i < 6; i++) {
    const at = (i / 6) * D + rand(i, 3) * 0.1, age = ageOf(t, at), life = 0.5;
    if (age >= life) continue;
    const u = age / life, side = i % 2 ? 1 : -1, x = side * (22 + 18 * ease.outCubic(u)) + sx, r = 2.8 * (u < 0.2 ? 0.5 + u * 2.5 : 1 - ease.inQuad((u - 0.2) / 0.8));
    if (r < 1) continue;
    const y = -r - 0.3 - 2 * Math.sin(u * Math.PI);
    p.circle(x, y, r + 1, INK);
    p.circle(x, y, r, (d, ang) => (Math.sin(ang) < -0.2 ? C[4] : C[2]));
  }

  // 빛: 구름 속에서 싸움이 번쩍인다(흰빛, 약하게)
  p.glow(sx, CY, 34, C[4], 0.08 + 0.03 * Math.sin((tq / D) * TAU * 8));
}
