// 우파루파 펫(오리지널 캐릭터)의 몸 그리기. 큰 머리, 깃털 아가미 여섯 갈래, 짧은 팔다리, 지느러미 꼬리.
// 몸 색은 모두 options.palette(7색)에서 가져온다: C[0] 외곽선, C[1] 안쪽 선, C[2] 아가미, C[3] 그늘, C[4] 살,
// C[5] 밝은 살, C[6] 배와 하이라이트. 소품·얼굴의 고정색은 pet.toml prop_colors 색만 쓴다.
import { layout, skin, face, xray } from "./_rig.js";

export { layout };
export const NAME = "Axolotl", CREST = "gills";
export const PAL0 = ["#3d1430", "#8a2f5c", "#e85a8a", "#f59ab4", "#ffc0cf", "#ffdbe2", "#fff4f3"];

// 깃털 아가미 한 갈래: 뿌리(x,y)에서 각도 an으로 len만큼. 가운데 줄기 + 톱니처럼 난 술
function gill(g, C, x, y, an, len, bend, k) {
  const small = k < 0.75, pts = [];
  for (let i = 0; i <= 6; i++) {
    const u = i / 6, a = an + bend * u;
    pts.push([x + Math.cos(a) * len * u, y + Math.sin(a) * len * u]);
  }
  g.tube(pts, (u) => (small ? 1.1 : 1.5 + 1.1 * Math.sin(Math.PI * Math.min(1, u * 0.85 + 0.1))) , () => C[2], 1);
  if (small) return;
  for (let i = 1; i <= 5; i++) {
    const [px, py] = pts[i], a = an + bend * (i / 6), r = 3.3 - Math.abs(i - 3) * 0.45;
    for (const s of [-1, 1]) {
      const b = a + s * 1.0;
      g.line(px, py, px + Math.cos(b) * r, py + Math.sin(b) * r, s * Math.cos(a) < 0 ? C[2] : C[3]);
    }
  }
  g.line(pts[0][0], pts[0][1], pts[5][0], pts[5][1], C[1]);
}

function tail(g, C, A) {
  const { P, k } = A, w = P.tail, [bx, by] = [A.body[0] + 5 * k * P.sx, A.body[1] + 1.5 * k];
  const pts = [[bx, by], [bx + 6 * k, by + 1 * k], [bx + (10 + w) * k, by - 2.5 * k], [bx + (11 + w * 2.5) * k, by - 8 * k]];
  // 지느러미(넓고 진한 술) 위에 살
  g.tube(pts, (u) => (3.8 - u * 1.9) * k, (u, d) => (d > 0.62 ? C[2] : d > 0.4 ? C[3] : C[4]));
}

export function drawBody(g, C, pose) {
  const A = layout(pose), { P, k } = A, small = k < 0.75, S = skin(C);
  const [hx, hy] = A.head, [rx, ry] = A.hr, [bx, by, brx, bry] = A.body;
  tail(g, C, A);
  // 아가미(머리 뒤): 양쪽 세 갈래
  const lift = P.gill * 0.32;
  for (const s of [-1, 1])
    [[-0.78, 0.62, 10.5], [-0.24, 0.9, 11], [0.3, 0.88, 9]].forEach(([a, r, len], i) => {
      const e = a - lift * (1 - i * 0.2), ca = Math.cos(e), sa = Math.sin(e);
      const rootX = hx + s * rx * r * 0.95, rootY = hy + ry * [-0.62, -0.2, 0.25][i];
      gill(g, C, rootX, rootY, s > 0 ? Math.atan2(sa, ca) : Math.atan2(sa, -ca), len * k, s * (-0.28 + 0.16 * P.flutter * (i % 2 ? -1 : 1)), k);
    });
  // 발
  for (const f of [A.footL, A.footR]) g.ellipse(f[0], f[1], 4.1 * k, 2.4 * k, (u, v) => (v > 0.35 ? C[3] : v < -0.3 ? C[5] : C[4]));
  // 몸통과 배
  g.ellipse(bx, by, brx, bry, S);
  if (!small) for (const [f, s] of [[A.footL, -1], [A.footR, 1]]) g.line(f[0] - 2.5, f[1] - 2.6, f[0] + 1.5, f[1] - 2.6, C[3]);
  g.ellipse(bx + P.turn * 0.4, by + 1 * k, brx * 0.6, bry * 0.72, (u, v) => (v > 0.7 ? C[5] : C[6]));
  // 팔
  const arm = (a, b) => {
    g.tube([a, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + 0.6 * k], b], 2.5 * k, (u, d) => (d > 0.72 ? C[2] : C[3]));
    g.tube([a, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + 0.2 * k], b], 1.9 * k, () => C[4]);
    g.ellipse(b[0], b[1], 2.2 * k, 2.1 * k, (u, v) => (v < 0 ? C[5] : C[4]));
  };
  const raised = (h) => h[1] < A.shL[1] - 1; // 든 팔은 머리 앞에 그린다
  if (!raised(A.handL)) arm(A.shL, A.handL);
  if (!raised(A.handR)) arm(A.shR, A.handR);
  // 턱 밑 그늘
  g.shade(hx - rx, hy, hx + rx, hy + ry + 2 * k, (x, y) => (((x - hx) / (rx * 0.8)) ** 2 + ((y - hy - 1.3 * k) / ry) ** 2 < 1 && g.get(x, y) ? C[2] : 0));
  // 머리: 볼이 넓은 둥근 네모
  g.shade(hx - rx - 1, hy - ry - 1, hx + rx + 1, hy + ry + 1, (x, y) => {
    const u = (x - hx) / rx, v = (y - hy) / ry;
    if (Math.abs(u) ** 2.2 + Math.abs(v) ** 2.1 > 1) return 0;
    return S(u * 0.92, v * 0.98);
  });
  if (!small) {
    // 정수리 반짝임
    const x = Math.round(hx - rx * 0.5), y = Math.round(hy - ry * 0.72);
    g.set(x, y, C[6]), g.set(x + 1, y, C[6]), g.set(x + 2, y - 1, C[6]), g.set(x - 1, y + 1, C[6]);
  }
  face(g, C, A, small);
  // 든 팔: 머리 앞이라 둘레에 안쪽 선을 둔다
  const front = (a, b) => {
    g.tube([a, b], 3.2 * k, () => C[1]), g.ellipse(b[0], b[1], 3.2 * k, 3.1 * k, C[1]);
    arm(a, b);
  };
  if (raised(A.handL)) front(A.shL, A.handL);
  if (raised(A.handR)) front(A.shR, A.handR);
  if (P.flash) xray(g, C, A);
  g.outline((x, y, nx, ny) => (P.flash === "dark" ? C[0] : ny < 0 ? C[1] : C[0]));
  return A;
}
