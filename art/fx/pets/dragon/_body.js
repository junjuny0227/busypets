// 꼬마 용 펫(오리지널 캐릭터)의 몸 그리기. 작은 뿔, 귀 지느러미, 짧은 날개, 배 비늘, 화살 모양이 아닌 잎 모양 꼬리 끝.
// 몸 색은 모두 에이전트 색(options.palette 7색)이고, 뿔·날개·배의 노란색만 고정색(pet.toml prop_colors)이다.
import { hex } from "../../core/index.js";
import { layout, skin, face, xray } from "./_rig.js";

export { layout };
export const NAME = "Dragon", CREST = "ear fins";
export const PAL0 = ["#0f3330", "#1f6a5c", "#2f9c80", "#4cc09a", "#7ddfb8", "#b4f3d6", "#effff6"];
const Y0 = hex("#c98a2b"), Y1 = hex("#f2bf55"), Y2 = hex("#ffe6a3"), Y3 = hex("#fff8e0");
const F_R = hex("#ff7a1f"), F_O = hex("#ffb42e"), F_Y = hex("#ffe14d");

export function drawBody(g, C, pose) {
  const A = layout(pose), { P, k } = A, small = k < 0.75, S = skin(C);
  const [hx, hy] = A.head, [rx, ry] = A.hr, [bx, by, brx, bry] = A.body;
  const H = (x, y) => [hx + x * k * P.sx, hy + y * k * P.sy], B = (x, y) => [bx + x * k * P.sx, by + y * k * P.sy];
  // 꼬리(왼쪽 뒤)와 잎 모양 끝
  const w = P.tail, tip = B(-25 - w * 1.5, 0);
  g.tube([B(-4, 3), B(-12, 3.5), B(-19 - w, 3), tip], (u) => (4 - 2.6 * u) * k, (u, d) => (d > 0.62 ? C[3] : C[4]));
  g.poly([[tip[0] - 3 * k, tip[1] - 8 * k], [tip[0] + 3 * k, tip[1] - 2.5 * k], [tip[0] + 1.5 * k, tip[1] + 2 * k], [tip[0] - 4.5 * k, tip[1] - 0.5 * k]], (x) => (x > tip[0] - 0.5 * k ? Y0 : Y1));
  // 날개: gill로 퍼덕인다
  for (const s of [-1, 1]) {
    const f = P.gill * 3.2;
    g.poly([B(s * 5, -5.5), B(s * 13, -14 - f), B(s * 20.5, -12 - f * 1.3), B(s * 18, -8 - f * 0.8), B(s * 19, -4 - f * 0.6), B(s * 14.5, -4 - f * 0.2), B(s * 11, 0)], Y1);
    if (!small) g.line(...B(s * 7, -5), ...B(s * 19, -11.4 - f * 1.3), Y0), g.line(...B(s * 8, -4.5), ...B(s * 17.5, -4.5 - f * 0.6), Y0);
  }
  for (const f of [A.footL, A.footR]) g.ellipse(f[0], f[1], 4.1 * k, 2.4 * k, (u, v) => (v > 0.35 ? C[3] : v < -0.3 ? C[5] : C[4]));
  g.ellipse(bx, by, brx, bry, S);
  g.ellipse(bx + P.turn * 0.4, by + 1 * k, brx * 0.64, bry * 0.78, (u, v) => (v > 0.7 ? Y1 : Y2));
  if (!small) for (const y of [-1.5, 1.5, 4.5]) g.line(bx + P.turn * 0.4 - 3.6, by + y, bx + P.turn * 0.4 + 3.6, by + y, Y1);
  const arm = (a, b) => {
    g.tube([a, b], 2.6 * k, (u, d) => (d > 0.72 ? C[2] : C[3]));
    g.tube([a, b], 1.9 * k, () => C[4]);
    g.ellipse(b[0], b[1], 2.3 * k, 2.1 * k, (u, v) => (v < 0 ? C[5] : C[4]));
  };
  const raised = (h) => h[1] < A.shL[1] - 1;
  if (!raised(A.handL)) arm(A.shL, A.handL);
  if (!raised(A.handR)) arm(A.shR, A.handR);
  // 귀 지느러미와 뿔(머리 뒤)
  const fl = P.flutter * 0.6, dr = -P.gill * 2.4;
  for (const s of [-1, 1]) {
    g.poly([H(s * 11, -5), H(s * 21, -7.5 + dr + s * fl), H(s * 19.6, -2 + dr + s * fl), H(s * 20, 2 + dr * 0.8), H(s * 13, 4)], C[3]);
    if (!small) g.line(...H(s * 14, -1.5), ...H(s * 19, -5.5 + dr + s * fl), C[2]), g.line(...H(s * 14, 0.5), ...H(s * 18.5, 0.4 + dr * 0.8), C[2]);
    g.tube([H(s * 6.5, -9), H(s * 9.2, -14), H(s * 8.4, -18)], (u) => (2.9 - 1.9 * u) * k, (u) => (u > 0.55 ? Y3 : u > 0.2 ? Y2 : Y1));
  }
  for (const [x, h] of [[0, 4.4]]) g.poly([H(x - 3.4, -10.5), H(x, -11 - h), H(x + 3.4, -10.5)], Y1);
  g.shade(hx - rx, hy, hx + rx, hy + ry + 2 * k, (x, y) => (((x - hx) / (rx * 0.8)) ** 2 + ((y - hy - 1.3 * k) / ry) ** 2 < 1 && g.get(x, y) ? C[2] : 0));
  g.shade(hx - rx - 1, hy - ry - 1, hx + rx + 1, hy + ry + 1, (x, y) => {
    const u = (x - hx) / rx, v = (y - hy) / ry;
    if (Math.abs(u) ** 2.2 + Math.abs(v) ** 2.1 > 1) return 0;
    const q = (x - hx - P.turn) / (8.2 * k * P.sx), r = (y - hy - 5.8 * k) / (4.6 * k);
    return q * q + r * r < 1 ? (r > 0.55 ? C[4] : C[5]) : S(u * 0.92, v * 0.98);
  });
  face(g, C, A, small, { mouthY: 2 });
  if (!small && !P.flash) {
    const x = Math.round(hx + P.turn), y = Math.round(hy) + 3;
    g.set(x - 3, y, C[1]), g.set(x + 2, y, C[1]);
    if (P.mouth === "smile") g.set(x + 1, y + 4, Y3); // 송곳니 하나
  }
  const front = (a, b) => {
    g.tube([a, b], 3.3 * k, () => C[1]), g.ellipse(b[0], b[1], 3.3 * k, 3.1 * k, C[1]);
    arm(a, b);
  };
  if (raised(A.handL)) front(A.shL, A.handL);
  if (raised(A.handR)) front(A.shR, A.handR);
  if (P.flash) xray(g, C, A);
  g.outline((x, y, nx, ny) => (P.flash === "dark" ? C[0] : ny < 0 ? C[1] : C[0]));
  return A;
}

// 화나면 콧김 자리에서 작은 불을 뿜는다
export const TWEAK = {
  glare: {
    front: (p, t, C, A) => {
      const u = (t - 1.25) / 0.6;
      if (u < 0 || u >= 1) return;
      const grow = Math.min(1, u * 3), fade = u > 0.7 ? 1 - (u - 0.7) / 0.3 : 1, x0 = A.head[0] + 15, y0 = A.head[1] + 6;
      for (const [c, r0, len] of [[F_R, 4.2, 15], [F_O, 3, 12], [F_Y, 1.8, 8]])
        for (let i = 0; i <= 8; i++) {
          const q = i / 8, d = q * len * grow;
          const cx = x0 + d, cy = y0 + Math.sin(q * 5 - t * 26) * 1.2 * q - q * 1.5, R = r0 * fade * (0.35 + 0.65 * Math.sin(Math.PI * (0.2 + q * 0.75)));
          for (let y = Math.floor(cy - R); y <= cy + R; y++) for (let x = Math.floor(cx - R); x <= cx + R; x++) if (Math.hypot(x + 0.5 - cx, y + 0.5 - cy) <= R) p.px(x, y, c);
        }
      p.glow(x0 + 7, y0, 14, F_O, 0.4 * fade);
    },
  },
};
