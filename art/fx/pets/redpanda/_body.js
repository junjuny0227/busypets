// 레서판다 펫(오리지널 캐릭터)의 몸 그리기. 큰 귀, 크림색 볼과 눈썹, 줄무늬 꼬리, 목에 두른 스카프.
// 털색은 레서판다답게 고정색(pet.toml prop_colors)이고, 에이전트 색(options.palette)은 스카프와 외곽선에만 쓴다.
import { hex } from "../../core/index.js";
import { layout, face, xray, K0, PINK } from "./_rig.js";

export { layout };
export const NAME = "Redpanda", CREST = "ears";
export const PAL0 = ["#0d3340", "#1f6b7c", "#2389a0", "#2fb4c4", "#7ed4dc", "#aeeaee", "#f0fdfc"];
const D0 = hex("#3a1712"), D1 = hex("#5e281d"), D2 = hex("#7d3a28"), F0 = hex("#a9441f"), F1 = hex("#d0602c"), F2 = hex("#ee8c4c"), M0 = hex("#efc9a0"), M1 = hex("#fff3e2");

export const PINCH = [K0, D0, F0, F1, F1, F2];

export function drawBody(g, C, pose) {
  const A = layout(pose), { P, k } = A, small = k < 0.75;
  const [hx, hy] = A.head, [rx, ry] = A.hr, [bx, by, brx, bry] = A.body;
  const H = (x, y) => [hx + x * k * P.sx, hy + y * k * P.sy];
  // 꼬리(늘 왼쪽 뒤): 끝으로 갈수록 통통한 줄무늬
  const w = P.tail, pts = [[-5, 1], [-12, 1.5], [-18, -2], [-20.5 - w, -9], [-18.5 - w * 2.5, -16]].map(([x, y]) => [bx + x * k, Math.min(by + y * k, P.y - 6.6 * k)]);
  g.tube(pts, (u) => (3 + 2.6 * Math.sin(Math.PI * Math.min(1, u * 0.85 + 0.08))) * k, (u, d) => (u > 0.9 ? D1 : Math.floor(u * 7.5) % 2 ? (d > 0.75 ? M0 : M1) : d > 0.75 ? F0 : F1));
  // 귀(머리 뒤)
  for (const s of [-1, 1]) {
    const up = P.gill * 1.6, out = P.gill < 0 ? -P.gill * 1.6 : 0, fl = P.flutter * 0.4;
    g.poly([H(s * 3.5, -7), H(s * (9.5 + out) + fl, -16.5 - up), H(s * (14 + out) + fl, -15.5 - up), H(s * 15.8, -2)], (x) => (s * (x - hx) > 13.4 * k ? M0 : M1));
    if (!small) g.poly([H(s * 7.5, -8), H(s * (10.8 + out) + fl, -13.5 - up), H(s * 13.4, -6)], D1);
  }
  for (const f of [A.footL, A.footR]) g.ellipse(f[0], f[1], 4.1 * k, 2.4 * k, (u, v) => (v < -0.2 ? D2 : D1));
  g.ellipse(bx, by, brx, bry, (u, v) => (-0.55 * u - 0.85 * v > 0.62 ? F1 : F0));
  g.ellipse(bx + P.turn * 0.4, by + 1 * k, brx * 0.62, bry * 0.76, (u, v) => (v < -0.3 ? D2 : D1));
  const arm = (a, b) => {
    g.tube([a, b], 2.6 * k, () => D0);
    g.tube([a, b], 1.9 * k, () => D1);
    g.ellipse(b[0], b[1], 2.3 * k, 2.1 * k, (u, v) => (v < 0 ? D2 : D1));
  };
  // 스카프: 목띠와 앞으로 늘어진 세모
  const X = bx + P.turn * 0.4, Y = hy + ry;
  g.poly([[X - 9.5 * k, Y - 1], [X + 9.5 * k, Y - 1], [X + 0.6 * P.flutter, Y + 10.5 * k]], (x, y) => (x + 0.35 * (y - Y) > X + 2.5 * k ? C[2] : C[3]));
  g.ellipse(bx, Y + 0.2, 10.6 * k * P.sx, 3.2 * k, (u, v) => (v > 0.45 ? C[1] : v > -0.1 ? C[3] : C[4]));
  if (!small) for (const [x, y] of [[-4, 4], [3, 4], [-1, 7]]) g.set(Math.round(X + x), Math.round(Y + y), C[5]);
  const raised = (h) => h[1] < A.shL[1] - 1;
  if (!raised(A.handL)) arm(A.shL, A.handL);
  if (!raised(A.handR)) arm(A.shR, A.handR);
  // 머리와 얼굴 무늬
  g.shade(hx - rx - 1, hy - ry - 1, hx + rx + 1, hy + ry + 1, (x, y) => {
    const u = (x - hx) / rx, v = (y - hy) / ry;
    if (Math.abs(u) ** 2.2 + Math.abs(v) ** 2.1 > 1) return 0;
    const q = ((u - P.turn * 0.03) * rx) / (k * P.sx), r = (v * ry) / (k * P.sy), a = Math.abs(q);
    if (((a - 12) / 4.6) ** 2 + ((r - 4.4) / 4.6) ** 2 < 1) return r > 6.5 ? M0 : M1; // 볼
    if ((q / 5.6) ** 2 + ((r - 6) / 4.4) ** 2 < 1) return r > 8.6 ? M0 : M1; // 주둥이
    if (!small && ((a - 6.8) / 2.9) ** 2 + ((r + 6) / 1.5) ** 2 < 1) return M1; // 눈썹
    if (a > 5.2 && a < 8.6 && r > 3) return F0; // 눈 밑 줄
    return -0.55 * u - 0.85 * v > 0.62 ? F2 : v > 0.72 ? F0 : F1;
  });
  face(g, C, A, small, { eye: 7, mouthY: 1, ink: D0, cheek: 0 });
  if (!small && !P.flash) {
    const x = Math.round(hx + P.turn) - 1, y = Math.round(hy) + 2;
    for (let i = 0; i < 3; i++) g.set(x - 0 + i - 1, y - 1, K0);
    g.set(x, y, K0);
  }
  const front = (a, b) => {
    g.tube([a, b], 3.4 * k, () => D0), g.ellipse(b[0], b[1], 3.3 * k, 3.1 * k, D0);
    arm(a, b);
    if (!small) g.set(Math.round(b[0]), Math.round(b[1]), PINK);
  };
  if (raised(A.handL)) front(A.shL, A.handL);
  if (raised(A.handR)) front(A.shR, A.handR);
  if (P.flash) xray(g, C, A);
  g.outline(C[0]);
  return A;
}

// 놀라면 두 팔을 번쩍 든다
export const TWEAK = {
  shocked: { pose: (P, t) => (t < 14 / 24 ? P : { ...P, armL: P.armL && [-15, P.armL[1] - 6], armR: P.armR && [15, P.armR[1] - 6] }) },
};
