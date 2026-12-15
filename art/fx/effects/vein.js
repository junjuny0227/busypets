// vein — 연출: 화난 표시만. 머리 앞쪽 위에 십자 틈을 둘러싼 네 곡선이 심장 박동처럼 두 번(쿵-쿵) 욱신거리고 쉰다.
// 12fps 반복(계획 3 Task 7). anchor head(펫 시트 meta.pixelfx.anchors.head)에 pivot을 맞춘다.
// slime/glare가 그리는 표시와 같은 모양·색이다(대체 규칙이나 다른 펫이 쓴다).
//
// 화난 표시 모양은 pixelfx src/fx/status/rage.js(MIT, Copyright (c) 2026 Patch)의 MARK를 각색했다.
// 그 파일의 표시는 Sprite Fusion의 heal(https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez를 각색한 것이다.
import { fit } from "../../core/index.js";

export const meta = {
  name: "Anger vein",
  desc: "An anger mark at the front of the head: four curved strokes round a cross-shaped gap throb twice like a heartbeat, flash pale on the beat, then rest.",
  tags: ["busypets", "status", "anger", "vein", "loop"],
  size: [32, 32],
  origin: [16, 12],
  duration: 2,
  loop: true,
  fps: 12,
  bg: "dark",
  // 어두운 것부터: 그림자 빨강, 빨강, 분홍, 흰색(slime/glare의 prop_colors와 같은 빨강·분홍)
  options: { palette: ["#7a1220", "#d62f45", "#ff6b7d", "#ffffff"], seed: 1 },
};

// 작은(9px)·큰(11px) 두 크기. 큰 것은 박동 때만
const MARK = [
  ["...#.#...", "...#.#...", "..##.##..", "###...###", ".........", "###...###", "..##.##..", "...#.#...", "...#.#..."],
  ["....#.#....", "....#.#....", "...##.##...", "..##...##..", "###.....###", "...........", "###.....###", "..##...##..", "...##.##...", "....#.#....", "....#.#...."],
];
// anchor head 기준 표시 가운데: 머리 앞쪽(오른쪽) 위 가장자리에 걸친다(idle의 head [0, -31]이면 몸 꼭대기가
// 약 4px 아래다). slime/glare가 그리는 자리와 같다. 왼쪽을 볼 때는 렌더러가 뒤집는다
const AT = [10, 7];
const BEATS = [0.1, 0.35, 1.15, 1.4];

export function draw(p, t, o) {
  const C = fit(o.palette, 4);
  const big = BEATS.some((b) => t >= b && t < b + 0.17);
  const m = MARK[big ? 1 : 0], n = m.length, x0 = AT[0] - (n >> 1), y0 = AT[1] - (n >> 1);
  for (let r = 0; r < n; r++)
    for (let q = 0; q < n; q++) {
      if (m[r][q] !== "#") continue;
      // 바깥쪽 끝의 오른쪽 아래에만 한 픽셀 그림자를 둬 밝은 배경에서도 모양이 선다
      const dx = q - (n >> 1), dy = r - (n >> 1);
      if (Math.abs(dx) + Math.abs(dy) > (big ? 5 : 4) && m[r + 1]?.[q] !== "#") p.px(x0 + q, y0 + r + 1, C[0]);
    }
  // 그 위에 표시를 칠한다(그림자는 표시 밖에만 남는다)
  for (let r = 0; r < n; r++)
    for (let q = 0; q < n; q++) {
      if (m[r][q] !== "#") continue;
      const dx = q - (n >> 1), dy = r - (n >> 1), inner = Math.abs(dx) + Math.abs(dy) <= (big ? 4 : 3);
      p.px(x0 + q, y0 + r, inner ? C[2] : C[1]);
    }
  if (big) p.px(x0 + 3, y0 + 3, C[3]), p.px(x0 + 4, y0 + 2, C[3]);
  // 빛은 넓고 옅게. 가운데 십자 틈이 빛으로 메워지면 보석처럼 보인다
  p.glow(AT[0], AT[1], big ? 14 : 10, C[1], big ? 0.16 : 0.07);
}
