// 두 발 펫(우파루파, 레서판다, 펭귄, 용)이 같이 쓰는 뼈대: 자세의 자리, 얼굴, 감전 뼈, 소품 색.
// 몸은 <pet>/_body.js가, 상태 연출은 _states.js가 그린다. bake.mjs가 펫 폴더에 함께 복사한 자리 기준으로 import한다.
// Grid는 pixelfx src/fx/critters/_lib.js(MIT, Copyright (c) 2026 Patch)의 것이다.
import { hex } from "../../core/index.js";
import { Grid } from "../critters/_lib.js";

export const K0 = hex("#14151b"), K1 = hex("#2b2d38"), K2 = hex("#4a4e5e"), K3 = hex("#7d8296"), K4 = hex("#b9bdcb"), K5 = hex("#eceef4");
export const WHITE = hex("#ffffff"), SCREEN = hex("#bfe6ff"), RED = hex("#d62f45"), PINK = hex("#ff6b7d");

export const HEAD = [15.5, 11.5]; // 머리 반지름
export const REST = {
  x: 0, y: 0, sx: 1, sy: 1, k: 1,
  hx: 0, hy: 0, // 머리를 더 옮긴다
  turn: 0, // 얼굴이 옆을 보는 정도(px, 오른쪽이 양수)
  armL: null, armR: null, // 손 자리(발바닥 가운데 기준). null이면 몸 옆에 내린다
  footL: [0, 0], footR: [0, 0],
  long: 0, // 몸통을 아래로 늘인다(px, held)
  tail: 0, // 꼬리 흔들림(-1..1)
  gill: 0, // 아가미: -1 처짐 .. 1 활짝
  flutter: 0, // 아가미 끝 물결
  eye: "open", look: [0, 0], mouth: "smile", blush: 1, flash: null,
};

/** 자세의 몸 부분 자리. */
export function layout(pose, { hand = [9.5, -7], shoulder = [6, -12] } = {}) {
  const P = { ...REST, ...pose }, k = P.k;
  const T = (x, y) => [P.x + x * P.sx * k, P.y + y * P.sy * k];
  return {
    P, k,
    head: T(P.hx, -25 + P.hy),
    hr: [HEAD[0] * k * P.sx, HEAD[1] * k * P.sy],
    body: [...T(0, -8.5 + P.long), (8.8 - P.long * 0.4) * k * P.sx, (8 + P.long) * k * P.sy],
    handL: P.armL ? T(...P.armL) : T(-hand[0], hand[1]), handR: P.armR ? T(...P.armR) : T(...hand),
    shL: T(-shoulder[0], shoulder[1]), shR: T(...shoulder),
    footL: T(-5 + P.footL[0], -1.6 + P.footL[1]), footR: T(5 + P.footR[0], -1.6 + P.footR[1]),
  };
}
/** 정수리의 y(아가미 제외). */
export const topOf = (A) => A.head[1] - A.hr[1];

/** 왼쪽 위가 밝고 아래가 어두운 살. */
export const skin = (C) => (u, v) => (-0.55 * u - 0.85 * v > 0.62 ? C[5] : 0.3 * u + 0.95 * v > 0.62 ? C[3] : C[4]);

/**
 * 얼굴. 눈 간격 eye, 눈 높이 eyeY, 입 높이 mouthY, 입 선 색 ink, 볼 색 cheek(0이면 볼 아래 줄을 그리지 않는다).
 * mouth가 false면 입을 그리지 않는다(부리처럼 종마다 따로 그린다).
 */
export function face(g, C, A, small, { eye = 8, eyeY = 0, mouthY = 0, ink = C[1], cheek = C[2], mouth = true } = {}) {
  const { P } = A, hx = Math.round(A.head[0] + P.turn), hy = Math.round(A.head[1]), [lx, ly] = P.look.map(Math.round);
  if (small) {
    for (const x of [hx - 4, hx + 3]) {
      g.set(x, hy + 1, K0);
      if (P.eye !== "happy" && P.eye !== "blink") g.set(x, hy, K0);
    }
    if (mouth) g.set(hx - 1, hy + 2, ink), g.set(hx, hy + 2, ink);
    g.set(hx - 6, hy + 2, PINK), g.set(hx + 5, hy + 2, PINK);
    return;
  }
  const put = (x, y, rows, pal) => rows.forEach((r, j) => [...r].forEach((c, i) => pal[c] && g.set(x + i, y + j, pal[c])));
  const pal = { "#": K0, "+": K1, w: WHITE, o: ink, s: K2 };
  const E = {
    open: [".##.", "#ww#", "#w##", "####", "+##+", ".s+."],
    blink: ["....", "....", "....", "....", "#..#", ".##."],
    happy: ["....", "....", ".##.", "#..#", "#..#", "...."],
    x: ["....", "#..#", ".##.", ".##.", "#..#", "...."],
    wide: [".##.", "#ww#", "wwww", "w##w", "#ww#", ".##."],
  };
  // 옆을 보면 먼 쪽 눈과 볼이 가운데로 모인다
  const near = Math.round(Math.abs(P.turn) * 0.75), eyeX = (s) => s * (s * P.turn > 0 ? eye - near : eye);
  for (const s of [-1, 1]) {
    const x = hx + eyeX(s) - 2 + lx, y = hy - 3 + ly + eyeY;
    if (P.eye === "shut") put(x, y, s < 0 ? ["....", "#...", ".##.", "...#", ".##.", "#..."] : ["....", "...#", ".##.", "#...", ".##.", "...#"], pal);
    else if (P.eye === "squint") put(x, y, s < 0 ? ["##..", ".###", "..##", "#w##", ".##.", "...."] : ["..##", "###.", "##..", "#w##", ".##.", "...."], pal);
    else put(x, y, E[P.eye], pal);
  }
  if (P.blush) for (const s of [-1, 1]) for (let i = 0; i < 3; i++) g.set(hx + eyeX(s) + s * 3 - 1 + i, hy + 4 + eyeY, PINK), cheek && i < 2 && g.set(hx + eyeX(s) + s * 3 - 1 + i + (s > 0 ? 0 : 1), hy + 5 + eyeY, cheek);
  if (!mouth) return;
  const mx = hx + Math.round(lx * 0.5), my = hy + 3 + mouthY + Math.round(ly * 0.5), l = ink;
  const M = {
    smile: ["o....o", ".oooo."],
    open: ["oooooo", "orrrro", ".oppo.", "..oo.."],
    o: ["..oo..", ".orro.", ".orro.", "..oo.."],
    frown: ["......", ".oooo.", "o....o"],
    wavy: ["......", "oo..o.", "..oo.o"],
    teeth: ["oooooo", "owowwo", "oooooo"],
  }[P.mouth];
  put(mx - 3, my, M, { o: l, r: RED, p: PINK, w: WHITE });
}

/** 감전 때 비치는 뼈. */
export function xray(g, C, A) {
  const bright = A.P.flash === "bright", bone = bright ? K0 : K5, [hx, hy] = A.head.map(Math.round), [bx, by] = A.body.map(Math.round);
  g.recolor(() => (bright ? C[6] : C[1]));
  for (let a = 0; a < Math.PI * 2; a += 0.05) g.set(Math.round(hx + Math.cos(a) * (A.hr[0] - 4)), Math.round(hy + Math.sin(a) * (A.hr[1] - 3)), bone);
  for (const s of [-1, 1]) g.ellipse(hx + s * 5 + 0.5, hy, 2.6, 2.6, bone);
  for (let x = -4; x <= 4; x += 2) g.set(hx + x, hy + 5, bone), g.set(hx + x, hy + 6, bone);
  g.line(bx, by - 5, bx, by + 5, bone);
  for (const y of [-2, 0, 2]) g.line(bx - 4, by + y, bx + 4, by + y, bone);
}

/** 캔버스 전체를 덮는 격자. */
export const bigGrid = () => new Grid(-48, -72, 96, 80);
