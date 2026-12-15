// think-bubble — 연출: 머리 위에 작은 생각 거품 세 개가 차례로 떠올랐다 사라진다(slime/thinking의 거품만 따로,
// 대체 규칙 thinking = idle + think-bubble용). 12fps 반복(계획 3 Task 4).
//
// 그림과 시각은 art/fx/pets/slime/thinking.js의 거품과 같다(둘을 함께 고친다). pivot(origin)이 펫의 머리 앵커
// (meta.pixelfx.anchors.head)에 붙는다. 색은 pet.toml prop_colors의 무채색만 쓴다. 공용 이펙트라 에이전트 색이 없다.
// 이 파일은 bake.mjs가 art/.pixelfx/src/fx/busypets/에 복사해 굽는다. import는 그 자리 기준이다.
import { seg, ease, hex, TAU } from "../../core/index.js";

export const meta = {
  name: "Think bubble",
  desc: "Three thought bubbles rise one after another from a head anchor, small, medium and a cloud with dots that pop in and hop, then all burst.",
  tags: ["busypets", "effect", "thinking", "loop"],
  size: [56, 48],
  origin: [10, 44],
  duration: 3,
  loop: true,
  fps: 12,
  bg: "dark",
  options: { seed: 1 },
};

const D = meta.duration;

// pet.toml prop_colors의 무채색: 외곽선, 그늘, 몸, 반사점, 점. 빛은 노트북 화면색으로 아주 약하게
const INK = hex("#4a4e5e"), SHADE = hex("#b9bdcb"), FILL = hex("#eceef4"), SHINE = hex("#ffffff"), DOT = hex("#2b2d38");
const GLOW = hex("#bfe6ff");
// 거품 셋: 작은 것 → 중간 → 구름. [나타나는 시각, 터지는 시각(12fps 프레임 바로 앞), 앵커 기준 중심 x, y, 반지름(0 = 구름)]
const BUBBLES = [
  [0.16, 2.16, 6, -4, 2.3],
  [0.41, 2.33, 11, -11, 3.2],
  [0.74, 2.49, 20, -23, 0],
];
const CLOUD = [[-5.6, 0.8, 4.2], [-1.6, -1.8, 4.8], [2.8, -1.4, 4.6], [6, 1, 3.8], [0, 2.2, 4.6]];
const DOTS = [1.08, 1.33, 1.58];
const POP = 2 / 12; // 터짐 두 프레임(터지는 시각은 프레임 바로 앞에 둔다)

// lumps([dx, dy, r] 원들의 합집합)를 크기 k로 그린다
function blob(p, cx, cy, k, lumps, glowK) {
  if (k <= 0.05) return;
  const L = lumps.map(([dx, dy, r]) => [cx + dx * k, cy + dy * k, r * k]);
  const inS = (x, y) => L.some(([X, Y, r]) => (x - X) ** 2 + (y - Y) ** 2 <= r * r);
  const x0 = Math.floor(Math.min(...L.map(([X, , r]) => X - r))) - 1, x1 = Math.ceil(Math.max(...L.map(([X, , r]) => X + r))) + 1;
  const y0 = Math.floor(Math.min(...L.map(([, Y, r]) => Y - r))) - 1, y1 = Math.ceil(Math.max(...L.map(([, Y, r]) => Y + r))) + 1;
  for (let y = y0; y <= y1; y++)
    for (let x = x0; x <= x1; x++) {
      const px = x + 0.5, py = y + 0.5;
      if (!inS(px, py)) continue;
      // 바깥에 닿은 칸은 외곽선, 오른쪽 아래 안쪽 테는 그늘, 왼쪽 위 안쪽 테는 반사
      const edge = !inS(px + 1, py) || !inS(px - 1, py) || !inS(px, py + 1) || !inS(px, py - 1);
      let c = FILL;
      if (edge) c = INK;
      else if (!inS(px + 1, py + 1) || !inS(px + 0.5, py + 1.5)) c = SHADE;
      else if (!inS(px - 1.2, py - 1.2)) c = SHINE;
      p.px(x, y, c);
    }
  p.glow(cx, cy, 6 + 6 * k * (lumps.length > 1 ? 1.4 : 0.6), GLOW, glowK);
}

// 거품 하나의 크기: 톡 부풀어 오르며(조금 넘쳤다 가라앉음) 나타나고, 터지기 전까지 그대로
function bubbleK(t, t0, t1) {
  if (t < t0 || t >= t1) return 0;
  return t < t0 + 0.25 ? ease.outBack(seg(t, t0, t0 + 0.25)) : 1;
}

function thoughts(p, t, hx, hy) {
  BUBBLES.forEach(([t0, t1, bx, by, r], i) => {
    // 떠오름: 나타날 때 3px 아래에서 올라오고, 떠 있는 동안 0–1px 오르내린다
    const rise = t < t0 + 0.33 ? 3 * (1 - ease.outCubic(seg(t, t0, t0 + 0.33))) : 0;
    const bob = Math.round(0.6 * Math.sin(((t - t0) / D) * TAU * 2 + i));
    const cx = hx + bx, cy = hy + by + Math.round(rise) + bob;
    if (t >= t1 && t < t1 + POP) {
      // 터짐: 두 프레임. 거품 테두리 자리에서 점 고리가 퍼지고, 둘째 프레임에는 반만 남아 흐려진다
      const q = seg(t, t1, t1 + POP), n = r ? 6 : 10, s = (r ? r + 0.8 : 7.5) * (1 + q * 0.7);
      for (let j = 0; j < n; j++) {
        if (q >= 0.5 && j % 2) continue;
        const a = (j / n) * TAU + i;
        // 흰 점과 외곽선 색 점을 섞어 어두운 배경과 밝은 배경 모두에서 보이게 한다
        p.px(Math.round(cx + Math.cos(a) * s), Math.round(cy + Math.sin(a) * s * 0.75), q >= 0.5 ? SHADE : j % 2 ? INK : SHINE);
      }
      p.glow(cx, cy, s * 2 + 4, GLOW, 0.12 * (1 - q));
      return;
    }
    const k = bubbleK(t, t0, t1);
    if (!k) return;
    // 둥근 거품은 픽셀 가운데에 중심을 둬야 홀수 지름의 동그라미가 된다(모서리에 두면 네모로 보인다)
    // 부풀 때도 동그라미로 보이는 반지름(3·5·7px 지름)만 쓴다. 중간 크기로 줄이면 네모나 마름모가 된다
    if (r) blob(p, cx + 0.5, cy + 0.5, 1, [[0, 0, [1.2, 2.3, 3.2].filter((v) => v <= r * k + 0.45).pop() ?? 1.2]], 0.05);
    // 구름도 처음 한 프레임은 작은 동그라미로 시작한다(작게 줄인 구름은 뾰족한 덩어리로 보인다)
    else if (k < 0.45) blob(p, cx + 0.5, cy + 0.5, 1, [[0, 0, 3.2]], 0.06);
    else blob(p, cx, cy, k, CLOUD, 0.09);
    if (!r && k >= 1) {
      // 구름 속 2×2 점 세 개(말줄임표)가 차례로 찍히고, 다 찍히면 하나씩 돌아가며 한 칸 뛴다
      DOTS.forEach((td, j) => {
        if (t < td) return;
        const hop = t >= DOTS[2] + 0.17 && Math.floor((t - DOTS[2] - 0.17) / 0.17) % 3 === j ? 1 : 0;
        p.rect(cx - 5 + j * 4, cy - hop, 2, 2, DOT);
      });
    }
  });
}

export function draw(p, t) {
  thoughts(p, t, 0, 0);
}
