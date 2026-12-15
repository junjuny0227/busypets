// dizzy — 연출: 별 고리만. 머리 위(head 자리)에서 노란 별 세 개가 기울어진 고리를 따라 빙글 돈다. 뒤쪽으로 돌아간
// 별은 작고 어둡고, 앞으로 올 때 커지고 밝아지며 반짝이 꼬리를 남긴다. 24fps 반복(계획 3 Task 6).
// error 상태의 대체 규칙(idle + dizzy)에 렌더러가 얹는다. slime/error의 별 고리와 모양·색·박자가 같다.
//
// 기울어진 고리, 앞뒤 깊이, 반짝이 꼬리는 pixelfx src/fx/status/stunned.js(MIT, Copyright (c) 2026 Patch)를 가져와
// 새를 빼고 작게 고쳤다. 별 그리기는 pixelfx src/fx/status/_lib.js의 icon·bitmap을 쓴다(그 파일의 아이콘은
// Sprite Fusion의 heal(https://www.spritefusion.com/pixel-art-vfx/heal, MIT License, Copyright (c) 2026 Hugo Duprez) 각색).
import { fit, rand, sparkle, TAU } from "../../core/index.js";
import { icon, bitmap } from "../status/_lib.js";

export const meta = {
  name: "Dizzy",
  desc: "Three little yellow stars circle above the head on a tilted ring: small and dim behind, big and bright in front, trailing glitter.",
  tags: ["busypets", "dizzy", "stars", "error", "loop"],
  size: [48, 32],
  origin: [24, 26], // pivot = head 자리
  duration: 1.5,
  loop: true,
  fps: 24,
  bg: "ground",
  // 0 진한 주황, 1 주황, 2 노랑, 3 흰색, 4 외곽선(밝은 배경에서도 별 모양이 보이게 진한 갈색)
  options: { palette: ["#ff7a1f", "#ffb42e", "#ffe14d", "#ffffff", "#7a4a2a"], seed: 1 },
};

const D = meta.duration, N = 3;
// 작은 크기에서 돌리면 뭉개지므로 별은 돌리지 않고 깨끗한 비트맵 두 벌(앞 7px, 뒤 5px)을 쓴다
const STAR7 = ["...#...", "..###..", "#######", ".#####.", "..###..", ".##.##.", ".#...#."];
const STAR5 = ["..#..", ".###.", "#####", ".###.", ".#.#."];

/**
 * 고리 위 별 N개를 그린다. layer: "back"(뒤쪽 반) | "front"(앞쪽 반). (cx, cy) = 고리 가운데, rx·ry = 고리 반지름.
 * C = [진한 주황, 주황, 노랑, 흰색, 외곽선]. 한 주기(D)에 한 바퀴 돈다.
 */
export function ring(p, t, C, cx, cy, rx, ry, layer, seed = 1) {
  const far = layer === "back";
  for (let i = 0; i < N; i++) {
    const th = TAU * (t / D + i / N), s = Math.sin(th), near = s >= 0;
    if (near === far) continue;
    const x = cx + Math.cos(th) * rx, y = cy + s * ry, depth = 0.5 + 0.5 * s;
    // 지나온 자리에 남는 반짝이 꼬리
    for (let k = 1; k <= 7; k++) {
      const tk = th - k * 0.14, sk = Math.sin(tk);
      if (sk >= 0 === far || rand(seed, i, k, Math.floor((t / D) * 24)) < 0.3) continue;
      p.dot(cx + Math.cos(tk) * rx, cy + sk * ry, k < 3 ? C[2] : C[1], (1.15 - k / 8) * (far ? 0.6 : 1));
    }
    // 앞 별: 노란 속에 주황 그림자, 가운데 흰 점. 7px 별은 거의 모두 가장자리라 icon의 밝은 면(흰색)을 쓰면 속이 빈다
    if (depth > 0.5) icon(p, x, y - 1, 5, bitmap(STAR7), [C[4], C[1], C[2], C[2]]), p.px(x, y - 1, C[3]);
    else icon(p, x, y - 1, 4, bitmap(STAR5), [0, C[0], C[1], C[2]]);
    // 빛은 별 둘레에만 약하게(세면 별 속이 하얗게 날아가 밝은 배경에서 속 빈 별로 보인다)
    p.glow(x, y - 1, 10 + 4 * depth, C[1], 0.08 + 0.14 * depth);
    // 앞을 지날 때 가운데가 반짝인다
    if (!far && depth > 0.92) sparkle(p, x, y - 1, 1, C[3], C[2], 0.2);
  }
}

export function draw(p, t, o) {
  const C = fit(o.palette, 5);
  ring(p, t, C, 0, -6, 13, 3.5, "back", o.seed);
  ring(p, t, C, 0, -6, 13, 3.5, "front", o.seed);
  p.glow(0, -6, 18, C[1], 0.12);
}
