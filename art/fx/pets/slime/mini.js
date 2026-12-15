// slime/mini — 연출: 본체의 절반 크기 슬라임이 박자에 맞춰 통통 뛴다. 박자(0.5초)마다 한 번 착지해 납작해지고 다시 뛰어오른다.
// conducting과 같은 길이(2초, 24프레임)이고, 착지 프레임 0·6·12·18이 conducting의 meta.pixelfx.beat_frames와 같다.
// 렌더러가 Conducting에서 서브에이전트 수만큼(최대 4) 지휘하는 펫 옆에 나란히 그린다. 12fps 반복(계획 3 Task 5).
//
// 몸 음영은 art/fx/pets/slime/idle.js(pixelfx src/fx/critters/slime.js 기반, MIT, Copyright (c) 2026 Patch)를 작은 몸에 맞게 줄였다.
// 나란히 2–4마리를 그려도 뭉개지지 않게 웅덩이 대신 몸보다 좁은 그림자만 두고, 가장 납작할 때도 몸(외곽선 포함) 너비가 16px이다(review --with-minis 간격 20px에서 4px 띄운다).
// 지휘하는 펫을 보도록 눈이 왼쪽으로 1px 치우쳐 있다(지휘하는 펫이 왼쪽. 반대쪽이면 렌더러가 뒤집는다).
//
// 몸 색은 모두 options.palette(7색)에서 가져오고, 빛은 glow()로 light 버퍼에만 넣는다.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets-slime/에 복사해 굽는다. import는 그 자리 기준이다.
import { fit, seg, TAU } from "../../core/index.js";
import { Grid } from "../critters/_lib.js";

export const meta = {
  name: "Slime mini",
  desc: "A half-size slime hops in time with the conductor: it lands squashed on every beat and springs back up.",
  tags: ["busypets", "slime", "mini", "loop"],
  size: [48, 44],
  origin: [24, 38],
  duration: 2,
  loop: true,
  fps: 12,
  bg: "ground",
  options: { palette: ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], seed: 1 },
  anchors: { head: [0, -17] },
  // conducting과 같은 박자(착지 프레임)
  sheet: { beat_frames: [0, 6, 12, 18] },
};

const D = meta.duration;
const BEAT = 0.5; // 박자 길이(초)
const W0 = 14, H0 = 13, VC = 0.4;
const GROUND = 0.25; // 착지해 있는 시간(박자 비율)
const HOP = 7; // 뛰는 높이(px)
const GRID = new Grid(-16, -34, 32, 36);

// 박자 위상 v(0..1): 0 착지(가장 납작), GROUND까지 바닥에서 펴지며 도약 준비, 그 뒤 공중
function pose(t) {
  const v = ((((t + 1e-6) % BEAT) + BEAT) % BEAT) / BEAT; // 1e-6: i/fps가 박자 경계 바로 앞으로 떨어지지 않게
  let s, h = 0;
  if (v < GROUND) {
    const k = v / GROUND;
    s = -0.12 * Math.cos(k * Math.PI * 0.5) + 0.1 * Math.sin(k * Math.PI * 0.5) ** 3;
  } else {
    const q = (v - GROUND) / (1 - GROUND);
    h = 4 * q * (1 - q) * HOP;
    s = 0.12 * Math.abs(1 - 2 * q) ** 1.5 - 0.02;
  }
  return { s, by: -Math.round(h), W: W0 / Math.sqrt(1 + s), H: H0 * (1 + s), h, v };
}

function halfW(v, P) {
  if (v < 0 || v > 1) return -1;
  const { W, H } = P;
  if (v >= VC) {
    const q = (v - VC) / (1 - VC);
    return (W / 2) * Math.sqrt(1 - q * q);
  }
  const hb = v * H, rc = 2;
  let hw = (W / 2) * Math.sqrt(Math.max(0, 1 - 0.1 * ((VC - v) / VC) ** 2));
  if (hb < rc) hw -= rc - Math.sqrt(rc * rc - (rc - hb) ** 2);
  return hw;
}
const inside = (P, x, y) => {
  const v = (P.by - 1 - y) / P.H, hw = halfW(v, P);
  return hw >= 0 && Math.abs(x) <= hw;
};

// 작은 젤리: 어두운 테두리 띠 1px, 왼쪽 위 밝은 면, 바닥에 고인 빛 한 줄, 반사점 하나
function body(g, C, P) {
  const yb = P.by - 1, half = P.W / 2 + 2;
  const cy = yb - P.H * 0.5, lx = -P.W * 0.2, ly = cy - P.H * 0.3;
  const lit = (x, y, k) => ((x - lx) / (P.W * 0.5 * k)) ** 2 + ((y - ly) / (P.H * 0.62 * k)) ** 2 <= 1;
  g.clear();
  g.shade(-half, yb - P.H - 1, half, yb, (x, y, o) => {
    if (!inside(P, x, y)) return 0;
    o.a = 0.92;
    let i = lit(x, y, 0.45) ? 5 : lit(x, y, 0.85) ? 4 : 3;
    const v = (yb - y) / P.H;
    if (v < 0.2 && Math.abs(x) < P.W * 0.3 && !inside(P, x, y + 1.2)) i = 4;
    if (!inside(P, x + 1, y + 1.2)) (i = 2), (o.a = 1);
    const ang = Math.atan2(y - cy, x * (P.H / P.W));
    if (!inside(P, x - 1, y - 1) && ang > -2.6 && ang < -1.7) (i = 5), (o.a = 1);
    return C[i];
  });
  // 반사점은 눈보다 확실히 위에 둔다(납작할 때 눈 옆으로 내려오면 눈이 셋으로 보인다)
  const hx = Math.round(-P.W * 0.2), hy = Math.round(yb - P.H * 0.8);
  if (inside(P, hx, hy) && inside(P, hx, hy - 1)) g.set(hx, hy, C[6]);
}

// 얼굴: 눈은 세로 2px(착지하며 납작할 때는 1px), 지휘하는 펫(왼쪽) 쪽으로 1px
function face(g, C, P) {
  const yb = P.by - 1, ey = Math.round(yb - P.H * 0.5), flat = P.s < -0.1;
  for (const x of [-4, 1]) {
    g.set(x, ey, C[0]);
    if (!flat) g.set(x, ey + 1, C[0]);
  }
  // 공중 꼭대기에서 입을 벌린다(신난 표정)
  const my = Math.round(yb - P.H * 0.25);
  if (P.h > HOP * 0.8) g.set(-2, my, C[1]), g.set(-1, my, C[1]);
}

export function draw(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t), yb = P.by - 1;
  const g = GRID;
  body(g, C, P);
  face(g, C, P);
  g.outline((x, y, nx, ny) => (ny < 0 && nx <= 0 && y < yb - P.H * 0.5 ? C[1] : C[0]));
  g.draw(p);
  // 착지 순간 발밑이 번쩍인다(박자가 눈에 보이게). 1px 방울은 나란히 그리면 점 노이즈로 보여 빛으로만 둔다
  if (P.v < GROUND * 0.6) p.glow(0, -1, 11, C[5], 0.22 * (1 - seg(P.v, 0, GROUND * 0.6)));
  const br = 0.9 + 0.1 * Math.cos((t / BEAT) * TAU);
  p.glow(0, yb - P.H * 0.5, 14, C[4], 0.14 * br);
  p.glow(0, yb - P.H * 0.4, 7, C[5], 0.1);
  p.glow(0, -1, 9, C[4], 0.12 * (1 - P.h / HOP));
}

// 바닥 그림자: 몸보다 좁고, 뛰어오를수록 줄어든다(옆 mini와 이어지지 않게)
export function drawBack(p, t, o) {
  const C = fit(o.palette, 7), P = pose(t);
  const R = Math.round(6 - P.h * 0.45);
  for (let x = -R; x < R; x++) p.px(x, 0, Math.abs(x + 0.5) > R - 2 ? C[1] : C[2]);
}
