// 네 발 동물 펫(고양이·강아지)의 공용 몸 그리기. bake.mjs가 art/fx/pets/의 `_*.js`를 각 펫 폴더
// (art/.pixelfx/src/fx/busypets-<pet>/)에 함께 복사하므로 import는 그 자리 기준이다.
//
// 몸은 오른쪽을 보는 옆모습이고 얼굴은 4분의 3쯤 앞(사용자 쪽)으로 돌린다. 자세는 서기(STAND)와 앉기(SIT)
// 두 배치 사이를 `sit`(0..1)로 섞어 정한다. 몸 색은 모두 options.palette(7색)에서 가져오고(C[0] 외곽선 ..
// C[6] 가장 밝은 털), 빛은 glow()로 light 버퍼에만 넣는다. 귀 안·코·혀·목줄 같은 색은 pet.toml prop_colors
// 색만 쓴다(치환되지 않는다). Grid는 pixelfx src/fx/critters/_lib.js(MIT, Copyright (c) 2026 Patch)의 것을 쓴다.
import { hex } from "../../core/index.js";
import { Grid } from "../critters/_lib.js";

// prop_colors(pet.toml). 몸 팔레트와 겹치지 않는다
export const K0 = hex("#14151b"), K1 = hex("#2b2d38"), K2 = hex("#4a4e5e"), K3 = hex("#7d8296"), K4 = hex("#b9bdcb"), K5 = hex("#eceef4");
export const WHITE = hex("#ffffff"), SCREEN = hex("#bfe6ff");
export const W_D = hex("#4a2c1a"), W_M = hex("#7a4a2a"), W_L = hex("#b07a44");
export const F_R = hex("#ff7a1f"), F_O = hex("#ffb42e"), F_Y = hex("#ffe14d");
export const RED = hex("#d62f45"), PINK = hex("#ff6b7d"), SOOT = hex("#2a2420");

// 서기와 앉기 배치(1배율, 발바닥 가운데 = 0,0, y는 위가 음수). 몸 [cx, cy, rx, ry, 기울기], 엉덩이(넓적다리)
// [cx, cy, rx, ry], 다리 4개(BF 뒤 먼쪽, FF 앞 먼쪽, BN 뒤 가까운쪽, FN 앞 가까운쪽)의 [엉덩이·어깨 x, y, 발 x, y],
// 머리 가운데, 꼬리 뿌리
const STAND = {
  body: [-1, -8.5, 10, 5.5, 0],
  haunch: [-6.5, -7.5, 4.5, 4.2],
  legs: [[-5.5, -7, -6, -1.8], [3.5, -7, 4, -1.8], [-8, -6, -8.5, -1.8], [6, -6, 6.5, -1.8]],
  head: [7, -17.5],
  tail: [-10, -10],
};
const SIT = {
  body: [-1.5, -10.5, 6, 8, 0.25],
  haunch: [-4, -5, 6, 4.6],
  legs: [[-6, -3.5, -3.5, -1.8], [1.5, -11, 1.5, -1.8], [-2.5, -3.5, 0.5, -1.8], [4, -11, 4.5, -1.8]],
  head: [2.5, -22],
  tail: [-8.5, -4],
};
const L = (a, b, u) => a + (b - a) * u;
const lerpArr = (a, b, u) => a.map((v, i) => (Array.isArray(v) ? lerpArr(v, b[i], u) : L(v, b[i], u)));

/** 기본 자세. 상태마다 바꿀 것만 덮어쓴다. */
export const REST = {
  x: 0, y: 0, sx: 1, sy: 1, k: 1, sit: 1,
  hx: 0, hy: 0, // 머리를 더 옮긴다
  tilt: 0, // 몸 기울기를 더한다
  legs: [[0, 0], [0, 0], [0, 0], [0, 0]], // 발을 더 옮긴다(위로 들면 y 음수)
  arm: null, // FN 앞발을 이 자리로 뻗는다(배치 좌표). null이면 그냥 선다
  arm2: null, // FF 앞발
  tail: 0, // 꼬리 흔들림(-1..1)
  tailUp: 0, // 꼬리를 세운다(0..1)
  tailPuff: 0, // 꼬리 털을 부풀린다(0..1)
  ear: 0, // -1 젖힘 .. 0 .. 1 쫑긋
  eye: "open", look: [0, 0],
  mouth: "", // ""(종 기본) | "open" | "tongue" | "o" | "teeth" | "frown"
  fur: 0, // 등 털 곤두섬(0..1)
  flash: null, // 감전: "bright" | "dark"
  blushK: 0,
};

// 두 발로 서는 캐릭터(S.body === "biped")의 배치. 다리 자리 4개는 [왼다리, 왼팔, 오른다리, 오른팔]의
// [엉덩이·어깨, 발·손]이다. 네 발 배치와 같은 순서라 걷기의 대각선 짝이 팔다리 엇갈림이 되고,
// arm·arm2가 오른손·왼손을 옮긴다. 앉기(sit)는 쓰지 않는다(늘 선다)
const BIPED = {
  body: [0, -8.5, 5.5, 4.6, 0],
  legs: [[-2.4, -5, -3.4, -1.8], [-4.6, -11, -7.2, -7.5], [2.4, -5, 3.4, -1.8], [4.6, -11, 7.2, -7.5]],
  tail: [3, -6],
};

/** 자세 p(REST에 덮어쓸 것)의 몸 부분 절대 좌표. S는 종(_species.js): 두 발 캐릭터면 BIPED 배치. */
export function layout(p, S = null) {
  const P = { ...REST, ...p };
  if (S && S.body === "biped") {
    const k = P.k, T = (x, y) => [P.x + x * P.sx * k, P.y + y * P.sy * k];
    const out = { P, k, T, biped: true };
    const [bx, by] = T(BIPED.body[0], BIPED.body[1]);
    out.body = [bx, by, BIPED.body[2] * P.sx * k, BIPED.body[3] * P.sy * k, P.tilt];
    out.haunch = out.body.slice(0, 4);
    out.legs = BIPED.legs.map(([hx, hy, fx, fy], i) => [T(hx, hy), T(fx + P.legs[i][0], fy + P.legs[i][1])]);
    if (P.arm) out.legs[3][1] = T(P.arm[0], P.arm[1]);
    if (P.arm2) out.legs[1][1] = T(P.arm2[0], P.arm2[1]);
    out.head = T(S.headAt[0] + P.hx, S.headAt[1] + P.hy);
    out.tail = T(BIPED.tail[0], BIPED.tail[1]);
    return out;
  }
  const B = Object.fromEntries(Object.keys(STAND).map((key) => [key, lerpArr(STAND[key], SIT[key], P.sit)]));
  const k = P.k, T = (x, y) => [P.x + x * P.sx * k, P.y + y * P.sy * k];
  const out = { P, k, T };
  const [bx, by] = T(B.body[0], B.body[1]);
  out.body = [bx, by, B.body[2] * P.sx * k, B.body[3] * P.sy * k, B.body[4] + P.tilt];
  const [qx, qy] = T(B.haunch[0], B.haunch[1]);
  out.haunch = [qx, qy, B.haunch[2] * P.sx * k, B.haunch[3] * P.sy * k];
  out.legs = B.legs.map(([hx, hy, fx, fy], i) => {
    const h = T(hx, hy), f = T(fx + P.legs[i][0], fy + P.legs[i][1]);
    return [h, f];
  });
  if (P.arm) out.legs[3][1] = T(P.arm[0], P.arm[1]);
  if (P.arm2) out.legs[1][1] = T(P.arm2[0], P.arm2[1]);
  out.head = T(B.head[0] + P.hx, B.head[1] + P.hy);
  out.tail = T(B.tail[0], B.tail[1]);
  return out;
}

// ------------------------------------------------------------------ 그리기 도우미

/** 기울어진 타원 채우기. fn(u, v, x, y)는 타원 안 정규 좌표(-1..1)에서 색을 돌려준다. */
function oval(g, cx, cy, rx, ry, rot, fn) {
  if (rx <= 0.2 || ry <= 0.2) return;
  const R = Math.max(rx, ry) + 1, cs = Math.cos(rot), sn = Math.sin(rot);
  g.shade(cx - R, cy - R, cx + R, cy + R, (x, y) => {
    const dx = x - cx, dy = y - cy, u = (dx * cs + dy * sn) / rx, v = (-dx * sn + dy * cs) / ry;
    return u * u + v * v > 1 ? 0 : fn(u, v, x, y);
  });
}
const insideOval = (cx, cy, rx, ry, rot, x, y) => {
  const cs = Math.cos(rot), sn = Math.sin(rot), dx = x - cx, dy = y - cy, u = (dx * cs + dy * sn) / rx, v = (-dx * sn + dy * cs) / ry;
  return u * u + v * v <= 1;
};
/** 이미 칠한 칸 중 타원 바로 바깥 1px 띠만 c로 칠한다(겹친 부분 사이의 안쪽 윤곽선). */
function rim(g, cx, cy, rx, ry, rot, c, keep = () => true) {
  const R = Math.max(rx, ry) + 2;
  for (let y = Math.floor(cy - R); y <= Math.ceil(cy + R); y++)
    for (let x = Math.floor(cx - R); x <= Math.ceil(cx + R); x++) {
      if (!g.get(x, y)) continue;
      const X = x + 0.5, Y = y + 0.5;
      if (insideOval(cx, cy, rx, ry, rot, X, Y) || !insideOval(cx, cy, rx + 1, ry + 1, rot, X, Y) || !keep(X, Y)) continue;
      g.set(x, y, c);
    }
}
/** 왼쪽 위에서 오는 빛: 밝은 면 C[5], 그늘 C[3], 나머지 C[4]. */
const fur = (C, u, v, dark = 0) => {
  if (-0.6 * u - 0.8 * v > 0.6 - dark * 0.2 && !dark) return C[5];
  if (0.35 * u + 0.94 * v > 0.55 - dark * 0.5) return C[3];
  return dark ? C[3] : C[4];
};

/** 두 점 사이 굵은 다리(관 모양). far면 어둡게. */
function leg(g, C, a, b, r, far, sock) {
  g.tube([a, b], r, (u, d) => (far ? (d > 0.6 && u > 0.3 ? C[2] : C[3]) : d > 0.55 && u > 0.2 ? C[3] : C[4]));
  // 발: 조금 넓적한 타원, 가까운 발은 밝은 양말
  oval(g, b[0] + r * 0.25, b[1], r * 1.3, r * 0.92, 0, (u, v) => (far ? C[3] : sock ? (v < -0.2 && u < 0.3 ? C[6] : C[5]) : v > 0.3 ? C[3] : C[4]));
}

// ------------------------------------------------------------------ 몸

/** 몸 전체를 g에 그린다(외곽선 포함). S = 종(_species.js). 돌려주는 값은 얼굴 자리 등 소품 정렬에 쓴다. */
export function drawAnimal(g, C, S, pose) {
  if (S.body === "biped") return drawBiped(g, C, S, pose);
  const A = layout(pose, S), { P, k } = A;
  const [bx, by, brx, bry, brot] = A.body, [qx, qy, qrx, qry] = A.haunch, [hx, hy] = A.head;
  const hrx = S.head[0] * k * P.sx, hry = S.head[1] * k * P.sy;
  const lr = 1.6 * k * Math.min(1.15, Math.max(0.85, P.sx));
  const small = k < 0.75;

  // 꼬리(몸 뒤)
  tail(g, C, S, A, small);
  // 먼 다리
  leg(g, C, A.legs[0][0], A.legs[0][1], lr, true);
  leg(g, C, A.legs[1][0], A.legs[1][1], lr, true);
  // 몸통
  oval(g, bx, by, brx, bry, brot, (u, v) => {
    if (S.chest && u > 0.45 && v > -0.1 && P.sit < 0.5) return C[5];
    if (S.chest && P.sit >= 0.5 && u > 0.2 && v < 0.3 && v > -0.75) return u > 0.55 ? C[6] : C[5];
    return fur(C, u, v);
  });
  // 등 털 곤두섬: 등선 위로 짧은 가시
  if (P.fur > 0) {
    const n = small ? 3 : 6;
    for (let i = 0; i < n; i++) {
      const u = -0.8 + (1.4 * i) / (n - 1), ang = -Math.PI / 2 + u * 0.9 + brot;
      const ex = bx + Math.cos(ang - Math.PI / 2 + Math.PI / 2) * 0, x0 = bx + u * brx, y0 = by - bry * Math.sqrt(Math.max(0, 1 - u * u)) + 0.5;
      const len = (1.5 + (i % 2) * 1.5) * P.fur * k * 1.4;
      g.line(x0 + ex, y0, x0 + ex - 0.4 * len, y0 - len, i % 2 ? C[3] : C[4]);
    }
  }
  // 넓적다리(앉으면 앞으로 보인다)
  oval(g, qx, qy, qrx, qry, 0, (u, v) => fur(C, u, v));
  if (!small) rim(g, qx, qy, qrx, qry, 0, C[2], (x, y) => y < qy + qry * 0.6 && x > qx - qrx * 0.4);
  // 가까운 다리
  leg(g, C, A.legs[2][0], A.legs[2][1], lr, false, S.socks);
  if (!small) rim(g, A.legs[3][0][0], A.legs[3][0][1] + 1, lr + 0.6, lr + 0.6, 0, C[2], (x, y) => y > A.legs[3][0][1]);
  leg(g, C, A.legs[3][0], A.legs[3][1], lr, false, S.socks);
  // 무늬(고양이 줄무늬): 등과 넓적다리 위에 짧은 세로 줄
  if (S.stripes && !small) {
    for (const du of [-0.5, -0.15, 0.2]) {
      const x = Math.round(bx + du * brx * Math.cos(brot) - 0), top = Math.floor(by - bry * Math.sqrt(1 - du * du) + 1.2);
      if (P.sit >= 0.5) continue;
      g.set(x, top, C[3]), g.set(x, top + 1, C[3]);
    }
    if (P.sit >= 0.5) for (const dy of [-2, 0]) g.set(Math.round(qx - 1), Math.round(qy + dy), C[3]), g.set(Math.round(qx), Math.round(qy + dy - 1), C[3]);
  }
  // 목줄(강아지): 머리 아래 몸 쪽
  // 귀(머리 뒤에 뿌리를 둔다)
  if (S.ears === "pointy") pointyEars(g, C, S, A, hrx, hry, small);
  if (S.ears === "floppy") floppyEar(g, C, A, hrx, hry, small, 1);
  // 머리 둘레 안쪽 윤곽(몸·귀 위에 겹친 곳)
  if (!small) rim(g, hx, hy, hrx, hry, 0, C[1], (x, y) => y > hy - hry * 0.2);
  oval(g, hx, hy, hrx, hry, 0, (u, v) => {
    // 볼과 입가는 밝은 털
    if (S.cheek && v > 0.2 && u > -0.1 && (u - 0.3) ** 2 / 0.22 + (v - 0.62) ** 2 / 0.14 < 1) return C[6];
    return fur(C, u, v);
  });
  if (S.collar) collar(g, A, hrx, hry, small);
  if (S.muzzle) muzzle(g, C, A, hrx, hry, small);
  if (S.ears === "floppy") floppyEar(g, C, A, hrx, hry, small, 0);
  // 이마 줄무늬(고양이)
  if (S.stripes && !small) {
    const X = Math.round(hx), Y = Math.round(hy - hry + 1);
    for (const dx of [0, 2]) g.set(X + dx, Y, C[3]), g.set(X + dx, Y + 1, C[3]);
    g.set(X - 2, Y + 1, C[3]);
  }
  face(g, C, S, A, hrx, hry, small);
  if (P.flash) xray(g, C, S, A, hrx, hry);
  // 외곽선: 위·왼쪽은 한 단계 밝게
  g.outline((x, y, nx, ny) => (P.flash === "dark" ? C[0] : ny < 0 && nx <= 0 && y < by ? C[1] : C[0]));
  return A;
}

function tail(g, C, S, A, small) {
  const { P, k } = A, [tx, ty] = A.tail, w = P.tail, up = P.tailUp;
  if (S.tail === "long") {
    // 고양이: 위로 휘어 오른 긴 꼬리, 끝이 살랑인다
    const pts = [
      [tx, ty],
      [tx - 3.5 * k, ty - (2.5 + up) * k],
      [tx - (5 - w * 0.6 - up) * k, ty - (7 + up * 2) * k],
      [tx - (4 - w * 2 - up * 2) * k, ty - (11 + up * 3) * k],
      [tx - (2 - w * 3.2 - up * 3) * k, ty - (13.5 + up * 3) * k],
    ];
    if (P.sit > 0.5 && up < 0.3) {
      // 앉으면 꼬리를 몸 옆 바닥 쪽으로 감는다
      const s = P.sit;
      for (let i = 1; i < pts.length; i++) {
        const sx = [0, -4, -7, -6, -3][i] + w * (i - 1) * 0.6, sy = [0, -1, -3, -6.5, -8.5][i];
        pts[i][0] = L(pts[i][0], tx + sx * k, s);
        pts[i][1] = L(pts[i][1], ty + sy * k, s);
      }
    }
    const r = (1.2 + P.tailPuff * 1.2) * k;
    g.tube(pts, (u) => Math.max(0.6, r * (1 - u * 0.15)), (u, d) => (S.stripes && !small && ((u > 0.3 && u < 0.4) || (u > 0.62 && u < 0.72)) ? C[3] : d > 0.55 ? C[3] : C[4]));
  } else {
    // 강아지: 짧고 굵은 꼬리, 위로 서서 흔든다
    const pts = [[tx, ty], [tx - (2.5 + w * 0.8) * k, ty - 3 * k], [tx - (3 + w * 2.4) * k, ty - (6.5 + up) * k]];
    g.tube(pts, (u) => (1.7 - u * 0.6) * k * (1 + P.tailPuff * 0.5), (u, d) => (u > 0.75 ? C[5] : d > 0.55 ? C[3] : C[4]));
  }
}

function pointyEars(g, C, S, A, hrx, hry, small) {
  const { P, k } = A, [hx, hy] = A.head, e = P.ear;
  for (const side of [-1, 1]) {
    // 귀 뿌리 두 점과 끝. 젖히면(e < 0) 끝이 옆으로 눕고, 쫑긋하면 길어진다
    const b0 = side < 0 ? [hx - hrx * 0.92, hy - hry * 0.3] : [hx + hrx * 0.25, hy - hry * 0.95];
    const b1 = side < 0 ? [hx - hrx * 0.2, hy - hry * 0.95] : [hx + hrx * 0.88, hy - hry * 0.4];
    const mx = (b0[0] + b1[0]) / 2, my = (b0[1] + b1[1]) / 2;
    const len = (5.2 + e * 1.2) * k, lean = side * (0.15 + Math.max(0, -e) * 0.9);
    const tip = [mx + Math.sin(lean) * len - (side < 0 ? 0.6 * k : -0.4 * k), my - Math.cos(lean) * len];
    g.poly([b0, tip, b1], (x, y) => C[side < 0 ? 4 : 3]);
    if (!small) {
      // 귀 안(분홍): 뿌리 쪽으로 줄인 삼각형
      const s = 0.45, c = [(b0[0] + b1[0] + tip[0]) / 3, (b0[1] + b1[1] + tip[1]) / 3 + 0.6];
      const sh = (p) => [c[0] + (p[0] - c[0]) * s, c[1] + (p[1] - c[1]) * s];
      g.poly([sh(b0), sh(tip), sh(b1)], () => PINK);
      g.set(Math.floor(c[0]), Math.floor(c[1]), PINK);
    }
  }
}

function floppyEar(g, C, A, hrx, hry, small, back) {
  const { P, k } = A, [hx, hy] = A.head, e = P.ear;
  if (back) {
    // 먼 귀: 머리 오른쪽 위에서 접혀 늘어진다
    const a = [hx + hrx * 0.45, hy - hry * 0.85], b = [hx + hrx * (0.75 + e * 0.1), hy - hry * (0.2 + e * 0.5)];
    g.tube([a, b], (u) => (2 - u * 0.5) * k, (u, d) => (d > 0.6 ? C[2] : C[3]));
    return;
  }
  // 가까운 귀: 머리 왼쪽에 길게 늘어진다. 쫑긋하면 끝이 들리고, 젖히면(e < 0) 머리 뒤로 붙어 눕는다
  const a = [hx - hrx * 0.45, hy - hry * 0.8], f = Math.max(0, -e), up = Math.max(0, e);
  const m = [hx - hrx * (0.95 + f * 0.25), hy - hry * (0.2 + up * 0.4 + f * 0.35)];
  const b = [hx - hrx * (0.85 + f * 0.6), hy + hry * (0.45 - up * 0.55 - f * 0.45)];
  g.tube([a, m, b], (u) => (small ? 1.4 : 2.4 - u * 0.3) * (small ? k * 1.4 : k), (u, d) => (d > 0.6 && u > 0.2 ? C[2] : u < 0.25 && d < 0.5 ? C[4] : C[3]));
}

function muzzle(g, C, A, hrx, hry, small) {
  const { k, P } = A, [hx, hy] = A.head;
  const mx = hx + hrx * 0.78, my = hy + hry * 0.38, rx = 3.6 * k, ry = 2.7 * k;
  oval(g, mx, my, rx, ry, 0, (u, v) => (v > 0.55 ? C[5] : C[6]));
  if (!small) rim(g, mx, my, rx, ry, 0, C[2], (x, y) => x < mx);
  // 코: 주둥이 앞 위의 까만 콩
  const nx = Math.round(mx + rx - 1.6 * k), ny = Math.round(my - ry + 0.6 * k);
  if (small) g.set(nx, ny, K0);
  else g.set(nx, ny, K0), g.set(nx + 1, ny, K0), g.set(nx, ny + 1, K0), g.set(nx + 1, ny + 1, K1), g.set(nx, ny, K2);
}

function collar(g, A, hrx, hry, small) {
  const { k, P } = A, [hx, hy] = A.head;
  // 머리 아래 둘레를 따라 빨간 띠, 가운데 노란 방울
  const y0 = hy + hry - 0.5 * k;
  const x0 = Math.round(hx - hrx * 0.55), x1 = Math.round(hx + hrx * 0.35);
  for (let x = x0; x <= x1; x++) {
    const u = (x + 0.5 - hx) / hrx, yy = Math.round(hy + hry * Math.sqrt(Math.max(0, 1 - u * u)) - (small ? 1 : 1.5));
    if (!g.get(x, yy) && !g.get(x, yy - 1)) continue;
    g.set(x, yy, RED);
    if (!small) g.set(x, yy + 1, RED);
  }
  if (!small) {
    const tx = Math.round(hx - hrx * 0.05), u = (tx + 0.5 - hx) / hrx, ty = Math.round(hy + hry * Math.sqrt(Math.max(0, 1 - u * u)) - 1.5) + 2;
    g.set(tx, ty, F_Y), g.set(tx + 1, ty, F_O), g.set(tx, ty + 1, F_O);
  }
}

// 얼굴: 눈 둘, 코, 입. 몸이 오른쪽을 보므로 얼굴 가운데는 머리 가운데보다 오른쪽이다
function face(g, C, S, A, hrx, hry, small) {
  const { P, k } = A, hx = Math.round(A.head[0]), hy = Math.round(A.head[1]);
  const [lx, ly] = P.look;
  if (small) {
    const e1 = hx - 1 + Math.round(lx), e2 = hx + 2 + Math.round(lx), ey = hy + Math.round(ly);
    for (const x of [e1, e2]) {
      if (P.eye === "blink" || P.eye === "happy" || P.eye === "shut") g.set(x, ey, C[0]);
      else if (P.eye === "x") g.set(x, ey, C[0]), g.set(x, ey - 1, C[1]);
      else g.set(x, ey - 1, C[0]), g.set(x, ey, C[0]);
    }
    if (!S.muzzle) g.set(hx + 1, hy + 2, PINK);
    return;
  }
  const off = S.muzzle ? 0 : 0;
  const eyes = [hx - 2 + off, hx + 4 + off]; // 가까운 눈, 먼 눈의 왼쪽 열
  const b = hy - 1; // 눈 아래 줄
  eyes.forEach((x0, i) => {
    const x = x0 + Math.round(lx), y = b + Math.round(ly), far = i === 1;
    switch (P.eye) {
      case "blink":
        g.set(x, b, C[0]), g.set(x + 1, b, C[0]);
        break;
      case "happy": // ^ ^
        g.set(x - 1 + (far ? 1 : 0), b, C[0]), g.set(x + (far ? 1 : 0), b - 1, C[0]), g.set(x + 1 + (far ? 1 : 0), b, C[0]);
        if (!far) g.set(x - 1, b, C[0]);
        break;
      case "shut": // > <
        if (!far) g.set(x, b - 2, C[0]), g.set(x + 1, b - 1, C[0]), g.set(x, b, C[0]);
        else g.set(x + 1, b - 2, C[0]), g.set(x, b - 1, C[0]), g.set(x + 1, b, C[0]);
        break;
      case "x":
        g.set(x - 1, b - 2, C[0]), g.set(x + 1, b - 2, C[0]), g.set(x, b - 1, C[0]), g.set(x - 1, b, C[0]), g.set(x + 1, b, C[0]);
        break;
      case "squint": // 화난 눈: 코 쪽으로 내려가는 눈썹과 가는 눈
        g.set(x, b, C[0]), g.set(x + 1, b, C[0]);
        if (!far) g.set(x - 1, b - 2, C[1]), g.set(x, b - 2, C[1]), g.set(x + 1, b - 1, C[1]);
        else g.set(x, b - 1, C[1]), g.set(x + 1, b - 2, C[1]), g.set(x + 2, b - 2, C[1]);
        g.set(x + (far ? 0 : 1), b - 1, C[0]);
        break;
      case "wide": // 놀라 동그랗게 뜬 눈: 흰자 속 작은 눈동자
        for (let yy = y - 3; yy <= y; yy++) for (let xx = x - 1; xx <= x + 1; xx++) g.set(xx, yy, (yy === y - 3 || yy === y) && xx !== x ? C[0] : WHITE);
        g.set(x - 1, y - 2, C[0]), g.set(x + 1, y - 2, C[0]), g.set(x - 1, y - 1, C[0]), g.set(x + 1, y - 1, C[0]);
        g.set(x, y - 1, C[0]), g.set(x, y - 3, C[0]), g.set(x, y, C[0]);
        g.set(x, y - 2, K0);
        break;
      default: // 뜬 눈 2×3, 왼쪽 위 반짝 점
        for (let yy = y - 2; yy <= y; yy++) g.set(x, yy, C[0]), g.set(x + 1, yy, C[0]);
        g.set(x, y - 2, C[6]);
        g.set(x + 1, y, C[2]);
    }
  });
  // 코와 입
  if (S.muzzle) {
    // 강아지: 주둥이 아래 입선, 혀
    const mx = Math.round(A.head[0] + hrx * 0.78), my = Math.round(A.head[1] + hry * 0.38 + 2.7 * k - 1);
    const m = P.mouth;
    if (m === "open" || m === "tongue" || m === "teeth") {
      g.set(mx - 1, my, C[0]), g.set(mx, my, C[0]), g.set(mx + 1, my, C[0]), g.set(mx, my + 1, C[0]), g.set(mx - 1, my + 1, C[0]);
      if (m === "teeth") g.set(mx, my, WHITE), g.set(mx + 1, my, WHITE);
      if (m === "tongue" || m === "open") g.set(mx - 1, my + 1, PINK), g.set(mx, my + 1, PINK), g.set(mx, my + 2, PINK), g.set(mx - 1, my + 2, RED);
    } else if (m === "o") g.set(mx, my, C[0]), g.set(mx, my - 1, C[1]);
    else g.set(mx - 2, my, C[1]), g.set(mx - 1, my, C[1]), g.set(mx, my - 1, C[1]);
  } else {
    // 고양이: 분홍 코와 ω 입
    const nx = hx + 2, ny = hy + 1;
    g.set(nx, ny, PINK), g.set(nx + 1, ny, PINK);
    const m = P.mouth;
    if (m === "open" || m === "teeth") {
      g.set(nx, ny + 2, C[0]), g.set(nx + 1, ny + 2, C[0]), g.set(nx, ny + 3, m === "teeth" ? WHITE : PINK), g.set(nx + 1, ny + 3, C[0]);
      if (m === "teeth") g.set(nx + 1, ny + 2, WHITE);
    } else if (m === "o") g.set(nx, ny + 2, C[0]), g.set(nx + 1, ny + 2, C[0]), g.set(nx, ny + 3, C[1]), g.set(nx + 1, ny + 3, C[1]);
    else if (m === "tongue") g.set(nx - 1, ny + 1, C[1]), g.set(nx + 2, ny + 1, C[1]), g.set(nx, ny + 2, PINK), g.set(nx + 1, ny + 2, PINK);
    else g.set(nx - 1, ny + 1, C[1]), g.set(nx + 2, ny + 1, C[1]), g.set(nx, ny + 2, C[1]), g.set(nx + 1, ny + 2, C[1]);
  }
  if (P.blushK > 0) g.set(hx - 4, hy + 1, PINK), g.set(hx + 6, hy + 1, PINK);
}

/** 감전 X선: 몸을 한 색으로 칠하고(밝게 또는 어둡게) 뼈를 반대 색으로 그린다. */
function xray(g, C, S, A, hrx, hry) {
  const bright = A.P.flash === "bright", body = bright ? C[6] : C[1], bone = bright ? K0 : K5;
  g.recolor((x, y, c) => (c === K0 || c === PINK || c === RED || c === F_Y || c === F_O ? c : body));
  const [hx, hy] = A.head, [bx, by, brx] = A.body;
  // 두개골: 둥근 테와 눈구멍 둘
  for (let a = 0; a < Math.PI * 2; a += 0.25) g.set(Math.round(hx + Math.cos(a) * (hrx - 2.5)), Math.round(hy + Math.sin(a) * (hry - 2.5)), bone);
  for (const ex of [-2, 3]) g.set(Math.round(hx + ex), Math.round(hy - 1), bone), g.set(Math.round(hx + ex + 1), Math.round(hy - 1), bone), g.set(Math.round(hx + ex), Math.round(hy), bone), g.set(Math.round(hx + ex + 1), Math.round(hy), bone);
  // 등뼈와 갈비
  for (let x = Math.round(bx - brx + 2); x <= Math.round(bx + brx - 3); x++) {
    g.set(x, Math.round(by - 1), bone);
    if (x % 2 === 0 && x > bx - brx * 0.4) g.set(x, Math.round(by + 1), bone), g.set(x, Math.round(by + 2), bone);
  }
  // 다리뼈
  for (const [h, f] of A.legs) {
    const n = Math.max(2, Math.round(Math.hypot(f[0] - h[0], f[1] - h[1])));
    for (let i = 1; i < n; i++) {
      const x = Math.round(h[0] + ((f[0] - h[0]) * i) / n), y = Math.round(h[1] + ((f[1] - h[1]) * i) / n);
      if (g.get(x, y)) g.set(x, y, bone);
    }
  }
}

// ------------------------------------------------------------------ 상태 공용

/** 몸 격자. 점프·떨어지기는 위로 크게 나가므로 캔버스 위 끝(-72)까지 덮는다. */
export const bigGrid = () => new Grid(-46, -72, 92, 76);

/** 자세 pose의 발바닥 줄(몸 색 가장 아래 줄)의 가운데 x. 상태마다 한 번 재서 pivot에 맞춘다. */
export function feetCenter(C, S, pose) {
  const g = bigGrid(), base = new Set(C.map((c) => c >>> 0));
  drawAnimal(g, C, S, pose);
  for (let y = g.y0 + g.h - 1; y >= g.y0; y--) {
    let x0 = Infinity, x1 = -Infinity;
    for (let x = g.x0; x < g.x0 + g.w; x++) {
      const c = g.get(x, y);
      if (c && base.has(c >>> 0)) (x0 = Math.min(x0, x)), (x1 = Math.max(x1, x));
    }
    if (x1 > -Infinity) return { y, cx: (x0 + x1) / 2 };
  }
  return { y: 0, cx: 0 };
}

/** 머리 위 이펙트 자리(pivot 기준): 머리 꼭대기(귀 끝)보다 3px 위. */
export function headAnchor(S, pose, dx = 0) {
  const A = layout(pose, S), top = topOf(S, A);
  return [Math.round(A.head[0] + dx), Math.round(top - 3)];
}

/** 머리 꼭대기(귀·리본·두건 귀 끝 포함)의 y. */
export const topOf = (S, A) => A.head[1] - (S.top ?? S.head[1] + (S.ears === "pointy" ? 5 : 1)) * A.k * A.P.sy;

// ------------------------------------------------------------------ 두 발 캐릭터(헬로키티·쿠로미)
//
// 정체성 색(흰 털, 빨간 리본, 노란 코, 검은 두건)은 prop_colors로 고정하고, 세션 색(options.palette)은 몸 일부
// (헬로키티 멜빵바지, 쿠로미 두건 해골과 방울)와 외곽선에만 쓴다. 몸 전체를 물들이면 흰 고양이·검은 두건이
// 아니게 되어 누군지 알아볼 수 없다.

/** 흰 털: 거의 흰색, 오른쪽 아래 가장자리만 옅은 회색 두 단계(가운데를 가르는 띠가 생기지 않게). */
const white = (u, v) => (0.4 * u + 0.9 * v > 0.86 ? K4 : 0.45 * u + 0.89 * v > 0.62 ? K5 : WHITE);
/** 검은 두건: 왼쪽 위 진회색, 나머지 검정, 오른쪽 아래 더 검게. */
const black = (u, v) => (-0.6 * u - 0.8 * v > 0.55 ? K2 : 0.4 * u + 0.9 * v > 0.6 ? K0 : K1);

function drawBiped(g, C, S, pose) {
  const A = layout(pose, S), { P, k } = A, small = k < 0.75;
  const [bx, by, brx, bry] = A.body, [hx, hy] = A.head;
  const hrx = S.head[0] * k * P.sx, hry = S.head[1] * k * P.sy;
  const kit = S.id === "hello-kitty";
  // 꼬리(몸 뒤): 쿠로미는 끝이 스페이드인 가는 검은 꼬리, 키티는 짧은 흰 꼬리
  if (kit) oval(g, bx - brx * 0.95, by + 1.5 * k, 1.8 * k, 1.6 * k, 0, white);
  else {
    const [tx, ty] = A.tail, w = P.tail;
    const pts = [[tx, ty], [tx + 4 * k, ty + (0.5 - w) * k], [tx + (7 + w) * k, ty - (3 + P.tailUp * 2) * k], [tx + (8 + w * 1.5) * k, ty - (6 + P.tailUp * 3) * k]];
    g.tube(pts, Math.max(0.6, 0.7 * k), () => K1);
    const [sx, sy] = pts[3];
    g.poly([[sx - 2 * k, sy + 0.5 * k], [sx + 0.5 * k, sy - 3 * k], [sx + 2.5 * k, sy + 1 * k], [sx + 0.3 * k, sy]], () => K1);
  }
  // 다리와 발(흰색), 몸
  for (const i of [0, 2]) {
    const [h, f] = A.legs[i];
    g.tube([h, f], 1.7 * k, (u, d) => (d > 0.6 && u > 0.3 ? K4 : K5));
    oval(g, f[0] + (i ? 0.6 : -0.6) * k, f[1], 2.5 * k, 1.4 * k, 0, white);
  }
  oval(g, bx, by, brx, bry, 0, (u, v) => {
    if (kit) {
      // 노란 셔츠 위에 세션 색 멜빵바지(허리 아래)
      if (v > -0.15) return -0.6 * u - 0.8 * v > 0.35 ? C[5] : 0.4 * u + 0.9 * v > 0.75 ? C[3] : C[4];
      return u < -0.4 ? F_Y : u > 0.5 ? F_O : F_Y;
    }
    return white(u, v);
  });
  if (kit && !small) {
    // 멜빵 두 줄과 단추
    for (const s of [-1, 1]) {
      const x = Math.round(bx + s * brx * 0.45);
      for (let y = Math.round(by - bry * 0.85); y <= Math.round(by - bry * 0.1); y++) if (g.get(x, y)) g.set(x, y, C[3]);
      g.set(x, Math.round(by - bry * 0.1), WHITE);
    }
  }
  // 팔(키티는 노란 소매, 쿠로미는 흰 팔)과 흰 손
  for (const i of [1, 3]) {
    const [s, h] = A.legs[i];
    g.tube([s, h], 1.3 * k, (u) => (kit ? (u < 0.55 ? F_Y : K5) : K5));
    oval(g, h[0], h[1], 1.7 * k, 1.6 * k, 0, white);
  }
  if (!kit) {
    // 두건 아래 자락이 어깨를 덮고, 목에 세션 색 방울 둘
    oval(g, bx, by - bry * 0.75, brx * 1.15, 2.4 * k, 0, black);
    if (!small) for (const s of [-1, 1]) orb(g, C, bx + s * brx * 0.7, by - bry * 0.35, 1.4 * k);
  }
  if (kit) kittyHead(g, C, S, A, hx, hy, hrx, hry, small);
  else kuromiHead(g, C, S, A, hx, hy, hrx, hry, small);
  bipedFace(g, C, S, A, hx, hy, hrx, hry, small, kit);
  if (P.flash) xray(g, C, S, A, hrx, hry);
  g.outline(C[0]);
  return A;
}

function orb(g, C, x, y, r) {
  oval(g, x, y, r, r, 0, (u, v) => (-0.6 * u - 0.8 * v > 0.4 ? C[5] : C[4]));
}

function kittyHead(g, C, S, A, hx, hy, hrx, hry, small) {
  const { P, k } = A, e = P.ear;
  // 귀: 머리 위 양쪽의 둥근 세모
  for (const s of [-1, 1]) {
    const b0 = [hx + s * hrx * 0.95, hy - hry * 0.45], b1 = [hx + s * hrx * 0.3, hy - hry * 0.92];
    const tip = [hx + s * hrx * (0.78 + Math.max(0, -e) * 0.35), hy - hry * (1.32 + e * 0.12) + Math.max(0, -e) * 2 * k];
    g.poly([b0, tip, b1], () => (s < 0 ? WHITE : K5));
  }
  oval(g, hx, hy, hrx, hry, 0, white);
  // 리본: 키티 왼쪽 귀(보는 쪽에서 오른쪽)에 빨간 고리 둘과 매듭
  const rx = hx + hrx * 0.62, ry = hy - hry * 1.02;
  for (const s of [-1, 1]) oval(g, rx + s * 2.6 * k, ry - 0.3 * k, 2.6 * k, 2.2 * k, s * 0.35, (u, v) => (u * s < -0.45 ? RED : -0.6 * u - 0.8 * v > 0.45 ? PINK : RED));
  oval(g, rx, ry, 1.3 * k, 1.5 * k, 0, () => RED);
  if (!small) g.set(Math.round(rx), Math.round(ry), PINK);
}

const SKULL = [".###.", "#####", "#.#.#", ".###.", ".#.#."];
function kuromiHead(g, C, S, A, hx, hy, hrx, hry, small) {
  const { P, k } = A, e = P.ear;
  // 두건 귀: 위로 솟아 바깥으로 휘고 끝에 세션 색 방울
  for (const s of [-1, 1]) {
    const lift = e * 2, flop = Math.max(0, -e);
    const a = [hx + s * hrx * 0.45, hy - hry * 1.05];
    const m = [hx + s * (hrx * 0.75 + flop * 3 * k), hy - hry * 1.05 - (6 + lift - flop * 4) * k];
    const b = [hx + s * (hrx * 1.15 + flop * 4 * k), hy - hry * 1.05 - (8 + lift - flop * 9) * k];
    g.tube([a, m, b], (u) => (2.6 - u * 1.7) * k, (u, d) => (s < 0 && d < 0.5 && u < 0.6 ? K2 : K1));
    orb(g, C, b[0] + s * 0.8 * k, b[1], 1.6 * k);
  }
  // 두건(검정)과 그 안의 흰 얼굴
  oval(g, hx, hy - 1.2 * k, hrx * 1.12, hry * 1.12, 0, black);
  const fy = hy + 1.4 * k;
  oval(g, hx, fy, hrx * 0.82, hry * 0.72, 0, white);
  // 이마의 세션 색 해골
  if (small) g.set(Math.round(hx), Math.round(hy - hry * 0.75), C[5]);
  else {
    const x0 = Math.round(hx) - 2, y0 = Math.round(hy - hry * 0.98);
    SKULL.forEach((row, r) => [...row].forEach((ch, q) => ch === "#" && g.set(x0 + q, y0 + r, r === 0 && q < 3 ? C[6] : C[5])));
  }
}

function bipedFace(g, C, S, A, hx0, hy0, hrx, hry, small, kit) {
  const { P, k } = A, hx = Math.round(hx0), hy = Math.round(hy0 + (kit ? 0 : 1.4 * k)), [lx, ly] = P.look;
  const ex = kit ? Math.round(hrx * 0.48) : Math.round(hrx * 0.42);
  if (small) {
    for (const s of [-1, 1]) {
      const x = hx + s * Math.max(2, ex) - (s > 0 ? 1 : 0) + Math.round(lx), y = hy - 1 + Math.round(ly);
      g.set(x, y, K0);
      if (P.eye !== "blink" && P.eye !== "happy" && P.eye !== "shut") g.set(x, y - 1, K0);
    }
    g.set(hx, hy + 1, kit ? F_Y : PINK);
    return;
  }
  const b = hy - 1;
  for (const s of [-1, 1]) {
    const x = hx + s * ex - (s > 0 ? 1 : 0) + Math.round(lx), y = b + Math.round(ly);
    switch (P.eye) {
      case "blink":
        g.set(x, b, K0), g.set(x + 1, b, K0);
        break;
      case "happy":
        g.set(x - 1, b, K0), g.set(x, b - 1, K0), g.set(x + 1, b - 1, K0), g.set(x + 2, b, K0);
        break;
      case "shut":
        if (s < 0) g.set(x, b - 2, K0), g.set(x + 1, b - 1, K0), g.set(x, b, K0);
        else g.set(x + 1, b - 2, K0), g.set(x, b - 1, K0), g.set(x + 1, b, K0);
        break;
      case "x":
        g.set(x - 1, b - 2, K0), g.set(x + 1, b - 2, K0), g.set(x, b - 1, K0), g.set(x - 1, b, K0), g.set(x + 1, b, K0);
        break;
      case "squint":
        g.set(x, b, K0), g.set(x + 1, b, K0);
        if (s < 0) g.set(x - 1, b - 2, K0), g.set(x, b - 2, K0), g.set(x + 1, b - 1, K0);
        else g.set(x, b - 1, K0), g.set(x + 1, b - 2, K0), g.set(x + 2, b - 2, K0);
        break;
      case "wide":
        for (let yy = y - 3; yy <= y; yy++) for (let xx = x - 1; xx <= x + 1; xx++) g.set(xx, yy, K0);
        g.set(x, y - 2, WHITE);
        break;
      default:
        if (kit) {
          // 키티: 세로로 긴 까만 타원 눈
          for (let yy = y - 2; yy <= y; yy++) g.set(x, yy, K0), g.set(x + 1, yy, K0);
        } else {
          // 쿠로미: 가늘게 뜬 눈과 바깥쪽 속눈썹, 흰 반짝 점
          g.set(x, y, K0), g.set(x + 1, y, K0), g.set(x, y - 1, K0), g.set(x + 1, y - 1, K0);
          g.set(s < 0 ? x : x + 1, y - 1, WHITE);
          g.set(s < 0 ? x - 1 : x + 2, y - 2, K0);
        }
    }
  }
  if (kit) {
    // 노란 타원 코, 입은 없다. 볼 아래 연한 그늘
    g.set(hx - 1, hy + 1, F_Y), g.set(hx, hy + 1, F_Y), g.set(hx + 1, hy + 1, F_O), g.set(hx, hy + 2, F_O);
    return;
  }
  // 쿠로미: 분홍 코와 장난스러운 입(덧니)
  g.set(hx, hy + 1, PINK);
  const m = P.mouth;
  if (m === "open" || m === "o" || m === "teeth" || m === "tongue") {
    g.set(hx - 1, hy + 3, K0), g.set(hx, hy + 3, K0), g.set(hx + 1, hy + 3, K0), g.set(hx, hy + 4, m === "tongue" ? PINK : K0);
    if (m === "teeth") g.set(hx - 1, hy + 3, WHITE), g.set(hx + 1, hy + 3, WHITE);
  } else {
    g.set(hx - 2, hy + 2, K0), g.set(hx - 1, hy + 3, K0), g.set(hx, hy + 3, K0), g.set(hx + 1, hy + 2, K0);
    g.set(hx - 1, hy + 4, WHITE);
  }
}
