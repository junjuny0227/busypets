// exclaim — 연출: 느낌표만. 머리 위(head 자리)에서 느낌표가 통통 튄다: 솟을 때 늘어나고, 떨어져 내려앉을 때
// 납작해지고, 내려앉는 순간 양옆으로 놀람 선이 튀어나온다. 12fps 반복(계획 3 Task 6).
// waiting 상태의 대체 규칙(idle + exclaim)과, 커서 쪽으로 걸을 때(walk + exclaim) 렌더러가 얹는다.
//
// 외곽선 있는 느낌표와 놀람 선은 pixelfx src/fx/ui/exclamation.js(MIT, Copyright (c) 2026 Patch)의 그리는 법을
// 가져와 작게(1배율 약 16px) 고쳤다. slime/waiting(art/fx/pets/slime/waiting.js)의 느낌표와 모양·색·박자가 같다.
// 색은 pet.toml prop_colors의 느낌표 색(#d62f45, #ff6b7d)과 흰색, 외곽선 #14151b, 놀람 선 #ffe14d다.
import { fit, seg, ease } from "../../core/index.js";

export const meta = {
  name: "Exclaim",
  desc: "A bold red ! hops on the spot above the head: it stretches as it springs up, squashes as it lands, and surprise ticks flick out on each landing.",
  tags: ["busypets", "alert", "emote", "loop"],
  size: [32, 40],
  origin: [16, 38], // pivot = head 자리
  duration: 1,
  loop: true,
  fps: 12,
  bg: "ground",
  // 0 외곽선, 1 진한 빨강, 2 밝은 빨강, 3 흰색, 4 놀람 선
  options: { palette: ["#14151b", "#d62f45", "#ff6b7d", "#ffffff", "#ffe14d"], seed: 1 },
};

const D = meta.duration;

/**
 * 시간 t(0..D)의 느낌표 자세. y: 발(점 아래 끝)의 높이(0 = 쉬는 자리, 음수 = 위), sx·sy: 늘이기·누르기,
 * tick: 놀람 선 진행(0..1, 없으면 -1), flash: 내려앉는 순간(속이 하얗게).
 * 박자: 0–0.12 웅크림 → 0.12–0.42 솟음 → 0.42–0.62 떨어짐 → 0.62 착지(납작) → 0.62–1.0 되돌아와 쉼.
 */
export function bangPose(t) {
  const u = ((t % D) + D) % D;
  let y = 0, sx = 1, sy = 1;
  if (u < 0.12) {
    const k = ease.inOutQuad(seg(u, 0, 0.12));
    (sx = 1 + 0.18 * k), (sy = 1 - 0.18 * k);
  } else if (u < 0.62) {
    const k = seg(u, 0.12, 0.62), h = 4 * k * (1 - k); // 포물선 0 → 1 → 0
    y = -7 * h;
    const up = k < 0.5 ? 1 - k * 2 : 0, down = k >= 0.5 ? (k - 0.5) * 2 : 0;
    (sx = 1 - 0.22 * up - 0.12 * down), (sy = 1 + 0.32 * up + 0.2 * down);
  } else {
    const k = seg(u, 0.62, 1), sq = Math.exp(-k * 7) * Math.cos(k * 11);
    (sx = 1 + 0.3 * sq), (sy = 1 - 0.3 * sq);
  }
  const tk = u >= 0.62 && u < 0.9 ? seg(u, 0.62, 0.9) : -1;
  return { y, sx, sy, tick: tk, flash: u >= 0.62 && u < 0.7 };
}

/**
 * 느낌표 하나를 발(x, y)에 그린다. 막대는 위가 넓고 아래로 가늘어지며, 점은 둥글다. 1px 외곽선, 왼쪽에 빛.
 * C = [외곽선, 진한 빨강, 밝은 빨강, 흰색]
 */
export function bang(p, C, x, y, sx, sy, flash) {
  const hw = (V) => 1.85 + (-V - 6.5) * 0.09;
  const inBar = (U, V) => V > -19 && V < -7.2 && Math.abs(U) < hw(V);
  const inDot = (U, V) => (U / 2.05) ** 4 + ((V + 2.3) / 2.05) ** 4 < 1; // 모서리가 둥근 네모 점
  const inside = (U, V) => inBar(U, V) || inDot(U, V);
  p.shade(x - 10, y - 27, x + 10, y + 4, (px, py) => {
    const u = (px - x) / sx, v = (py - y) / sy, ex = 1 / sx, ey = 1 / sy;
    if (!inside(u, v)) {
      if (inside(u - ex, v) || inside(u + ex, v) || inside(u, v - ey) || inside(u, v + ey)) return C[0];
      // 외곽선 밖 흰 테두리 1px(스티커처럼): 어두운 배경과 빨강·분홍 몸 위에서도 느낌표가 떨어져 보인다.
      // 밝은 배경에서는 안쪽의 어두운 외곽선이 보인다(계획 3 Task 8)
      const ring = [[2, 0], [-2, 0], [0, 2], [0, -2], [1, 1], [1, -1], [-1, 1], [-1, -1]];
      return ring.some(([a, b]) => inside(u + a * ex, v + b * ey)) ? C[3] : undefined;
    }
    // 착지 순간에는 속이 하얗게 번쩍인다(외곽선은 그대로라 밝은 배경에서도 보인다)
    if (inDot(u, v)) return flash ? (u < 0.6 ? C[3] : C[2]) : Math.hypot(u + 0.9, v + 3.1) < 0.9 ? C[3] : u < 0.3 ? C[2] : C[1];
    const q = (u + hw(v)) / (2 * hw(v));
    if (flash) return q < 0.7 ? C[3] : C[2];
    if (q < 0.34) return v < -14.5 ? C[3] : C[2];
    return C[1];
  });
}

/** 놀람 선: 착지할 때 느낌표 양옆 위로 세 줄씩 튀어나왔다가 짧아진다. */
export function ticks(p, c, cx, cy, k) {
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

export function draw(p, t, o) {
  const C = fit(o.palette, 5), B = bangPose(t), fy = -3 + B.y;
  ticks(p, C[4], 0, -12, B.tick);
  bang(p, C, 0, fy, B.sx, B.sy, B.flash);
  // 빛: 느낌표 둘레의 붉은 빛, 착지하면 잠깐 밝아진다
  const pulse = B.tick >= 0 ? 1 - B.tick : 0;
  p.glow(0, fy - 9, 15, C[1], 0.42 + 0.25 * pulse);
  p.glow(0, fy - 9, 6, C[2], 0.25 + 0.2 * pulse);
}
