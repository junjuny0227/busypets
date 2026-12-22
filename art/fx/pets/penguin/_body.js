// 목도리 펭귄 펫(오리지널 캐릭터)의 몸 그리기. 머리와 몸이 이어진 통통한 몸, 삐친 머리, 날개 팔, 목도리.
// 깃털·부리 색은 고정색(pet.toml prop_colors)이고, 에이전트 색(options.palette)은 목도리와 외곽선에만 쓴다.
import { hex } from "../../core/index.js";
import { layout as rig, face, xray, K0, RED, PINK } from "./_rig.js";

export const NAME = "Penguin", CREST = "tuft";
export const PAL0 = ["#2e0d18", "#7c1a30", "#b3283f", "#dc3d50", "#f27a80", "#fbb4b2", "#fff0ee"];
const N0 = hex("#1a2747"), N1 = hex("#2c4270"), N2 = hex("#3f5f99"), N3 = hex("#6f94cf"), W0 = hex("#d5e0ee"), W1 = hex("#fbfdff"), O0 = hex("#dd7f1c"), O1 = hex("#ffb42e"), O2 = hex("#ffe14d");

// 몸이 넓어서 옆에 내린 날개는 바깥으로 민다
const wide = (a, s) => (a && s * a[0] > 7.5 && s * a[0] < 12.5 && a[1] > -13 ? [a[0] + s * 4.5, a[1]] : a);
export const layout = (pose) => rig({ ...pose, armL: wide(pose.armL, -1), armR: pose.turn && pose.armR?.[0] > 9 ? pose.armR : wide(pose.armR, 1) }, { hand: [15.5, -6], shoulder: [11, -14] });

export const PINCH = [K0, N0, N1, N2, N2, N3];

export function drawBody(g, C, pose) {
  const A = layout(pose), { P, k } = A, small = k < 0.75;
  const [hx, hy] = A.head, [rx, ry] = [A.hr[0] * 0.92, A.hr[1]], [bx, by] = A.body, bw = 12.8 * k * P.sx, bh = A.body[3] * 1.28;
  // 꽁지
  g.poly([[bx - 9 * k, by + 1 * k], [bx - 16 * k, by + (6 - P.tail * 1.5) * k], [bx - 6 * k, by + 7 * k]], N1);
  // 삐친 머리
  for (const [x, l] of [[-3, 3.4], [0, 5.6], [3.2, 2.8]]) {
    const L = l * (P.tuft ?? 1) * (1 + 0.25 * P.gill);
    g.tube([[hx, hy - ry + 1.5 * k], [hx + (x + P.flutter * 0.5) * k * 0.9, hy - ry - L * k]], 1.3 * k, () => N2);
  }
  for (const f of [A.footL, A.footR]) g.ellipse(f[0], f[1], 4.6 * k, 2.3 * k, (u, v) => (v > 0.2 ? O0 : O1));
  const B = (u, v) => (u > 0.68 || v > 0.8 ? N1 : -0.6 * u - 0.6 * v > 0.66 ? N3 : N2), cy = by - 1.8 * k;
  g.ellipse(bx, cy, bw, bh, B);
  g.ellipse(bx + P.turn * 0.6, cy + 2 * k, bw * 0.76, bh * 0.82, (u, v) => (v > 0.68 ? W0 : W1));
  const wing = (a, b, near) => {
    g.tube([a, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], b], (u) => (3.5 - 1.3 * u) * k, near ? () => N0 : (u, d) => (d > 0.7 ? N0 : N1));
    if (near) g.tube([a, b], (u) => (2.6 - 1.1 * u) * k, () => N1);
  };
  const raised = (h) => h[1] < A.shL[1] - 1 || (Math.abs(h[0] - bx) < 6 * k && h[1] < by - 2 * k); // 턱을 괸 날개도 목도리 앞에 그린다
  if (!raised(A.handL)) wing(A.shL, A.handL, Math.abs(A.handL[0] - bx) < 13 * k);
  if (!raised(A.handR)) wing(A.shR, A.handR, Math.abs(A.handR[0] - bx) < 13 * k);
  // 머리와 흰 얼굴(하트 모양)
  g.shade(hx - rx - 1, hy - ry - 1, hx + rx + 1, hy + ry + 1, (x, y) => {
    const u = (x - hx) / rx, v = (y - hy) / ry;
    if (Math.abs(u) ** 2.2 + Math.abs(v) ** 2.1 > 1) return 0;
    const q = (x - hx - P.turn * 0.7) / (k * P.sx), r = (y - hy) / (k * P.sy), a = Math.abs(q);
    if (((a - 5.4) / 6) ** 2 + ((r - 1) / 6.6) ** 2 < 1 || (q / 9.6) ** 2 + ((r - 4.6) / 5) ** 2 < 1) return r > 8 ? W0 : W1;
    return -0.55 * u - 0.85 * v > 0.66 ? N3 : u > 0.8 ? N1 : N2;
  });
  face(g, C, A, small, { eye: 6, ink: N0, cheek: 0, mouth: false });
  beak(g, A, small);
  // 목도리: 목띠와 바람에 날리는 끝자락
  const Y = hy + ry - 1.5 * k, X = bx + 6 * k + P.turn * 0.3, sw = P.flutter * 1.4 + P.tail * 0.8;
  const knit = (x, d) => (Math.floor((x - bx + 60) / 3) % 4 === 0 ? C[5] : d > 0.5 ? C[2] : d < -1 ? C[4] : C[3]);
  g.tube([[X, Y], [X + 1 * k, Y + 4 * k], [X + (1 + sw) * k, Y + 8.5 * k]], 3.3 * k, () => C[1]);
  g.tube([[X, Y], [X + 1 * k, Y + 4 * k], [X + (1 + sw) * k, Y + 8 * k]], 2.4 * k, (u) => (u > 0.72 && u < 0.9 ? C[5] : C[3]));
  g.shade(bx - 13 * k * P.sx, Y - 4 * k, bx + 13 * k * P.sx, Y + 4 * k, (x, y) => {
    const u = (x - (hx + bx) / 2) / (12.8 * k * P.sx), d = (y - Y - 1.6 * k * (1 - u * u) + 0.6) / k;
    return Math.abs(u) > 1 || Math.abs(d) > 2.3 ? 0 : d > 1.6 ? C[1] : knit(x, d);
  });
  const front = (a, b) => {
    g.tube([a, b], (u) => (4.4 - 1.2 * u) * k, () => N0);
    g.tube([a, b], (u) => (3.4 - 1.2 * u) * k, (u, d) => (u > 0.75 && d < 0.6 ? N3 : N2));
  };
  if (raised(A.handL)) front(A.shL, A.handL);
  if (raised(A.handR)) front(A.shR, A.handR);
  if (P.flash) xray(g, C, A);
  g.outline(C[0]);
  return A;
}

function beak(g, A, small) {
  const { P } = A, x = Math.round(A.head[0] + P.turn * 1.2 + P.look[0] * 0.5), y = Math.round(A.head[1]) + 2;
  if (small) return g.set(x - 1, y, O0), g.set(x, y, O0);
  const rows = {
    smile: [".yoooo.", "ooooooo", ".ddddd.", "..ddd.."], open: [".yooo..", "ooooooo", ".rrrrr.", ".rpppr.", "..ddd.."], o: ["..yoo..", ".ooooo.", "..rrr..", "..ddd.."],
    frown: ["..yoo..", ".ooooo.", "ooddooo", "dd...dd"], wavy: [".yoooo.", "oodoodo", "ddoddod"], teeth: [".yoooo.", "ooooooo", "dwdwdwd", ".ddddd."],
  }[P.mouth], pal = { y: O2, o: O1, d: O0, r: RED, p: PINK, w: W1 };
  rows.forEach((r, j) => [...r].forEach((c, i) => pal[c] && g.set(x - 3 + i, y + j, pal[c])));
}

// 뒤뚱뒤뚱: 걸을 때 머리와 날개가 좌우로 크게 기운다
// 머리 위 표시가 뜨는 동안은 삐친 머리를 눕히고, 놀라면 날개를 번쩍 든다
const flat = (P) => ({ ...P, tuft: 0.15 });
export const TWEAK = {
  waiting: { pose: flat }, glare: { pose: flat },
  shocked: { pose: (P) => ({ ...P, armL: P.armL && [-19, P.armL[1] - 7], armR: P.armR && [19, P.armR[1] - 7] }) },
  walk: { pose: (P, t) => { const s = Math.sin((t / 0.75) * Math.PI * 2); return { ...P, x: 1.6 * s, hx: 1.6 * s, armL: [-16, -8 - 2.5 * s], armR: [16, -8 + 2.5 * s] }; } },
};
