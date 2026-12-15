#!/usr/bin/env node
// 앱 아이콘과 메뉴바 템플릿 아이콘을 만든다(계획 3 Task 8 Step 3). 같은 입력이면 같은 바이트가 나온다.
//
//   node art/icons.mjs [--review]
//     assets/icons/app-icon-1024.png         1024×1024. 64×64 픽셀 격자로 그린 둥근 사각 배경 위에 slime/idle 첫 프레임
//                                            (에이전트 색 0, 앱과 같은 층 합성)을 얹고 16배 nearest로 키운다(픽셀 유지)
//     assets/icons/menubar-template.png      18×18, 검정과 투명만 쓰는 템플릿 이미지(macOS가 다크·라이트에 맞춰 칠한다)
//     assets/icons/menubar-template@2x.png   36×36, 같은 실루엣을 2배 격자에서 다시 그린 것
//     --review: art/review/icons/icons-dark.png, icons-light.png (앱 아이콘 1024·128·32, 메뉴바 1x·2x를 배경 위에)
//
// 앱 아이콘은 계획 5가 .icns로 바꾼다. 슬라임 그림은 assets/pets/slime/idle.png·idle.glow.p0.png를 그대로 쓰므로
// idle을 다시 구우면 이 스크립트도 다시 돌린다(bake.mjs 다음).
import { mkdirSync, writeFileSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ART, PETS, ASSETS, lib, readPet, readPNG, compositeLayers, overPremul, hexRGB } from "./lib/common.mjs";

const L = await lib();
const OUT = join(ASSETS, "icons");

// ---------------------------------------------------------------- 앱 아이콘

const G = 64, K = 1024 / G; // 64×64 격자, 16배
// macOS 아이콘 격자(1024 중 824 사각, 반지름 약 185)를 64 격자로: 6..57(52칸), 반지름 11
const SQ0 = 6, SQ1 = 57, RAD = 11;
// 배경: 위가 밝고 아래가 어두운 남색 띠 4단(디더 없이 줄로), 안쪽 위 테두리는 밝게, 아래 테두리는 어둡게
const BANDS = ["#2c3150", "#252944", "#1f2239", "#191b2e"].map(hexRGB);
const RIM_TOP = hexRGB("#3b4268"), RIM_BOTTOM = hexRGB("#121320");
const PIVOT = [32, 48], HALF = 21; // 슬라임 발바닥 자리(격자 좌표), 남길 몸 둘레 반폭

/** 둥근 사각 안인가(칸 가운데 기준). */
function inSquare(x, y) {
  if (x < SQ0 || x > SQ1 || y < SQ0 || y > SQ1) return false;
  const cx = Math.min(Math.max(x + 0.5, SQ0 + RAD), SQ1 + 1 - RAD), cy = Math.min(Math.max(y + 0.5, SQ0 + RAD), SQ1 + 1 - RAD);
  return Math.hypot(x + 0.5 - cx, y + 0.5 - cy) <= RAD;
}

function appIcon() {
  const img = new Uint8ClampedArray(G * G * 4);
  for (let y = 0; y < G; y++)
    for (let x = 0; x < G; x++) {
      if (!inSquare(x, y)) continue;
      const band = BANDS[Math.min(BANDS.length - 1, Math.floor(((y - SQ0) / (SQ1 - SQ0 + 1)) * BANDS.length))];
      const top = !inSquare(x, y - 1), bottom = !inSquare(x, y + 1);
      img.set([...(top ? RIM_TOP : bottom ? RIM_BOTTOM : band), 255], (y * G + x) * 4);
    }
  // 슬라임: idle 첫 프레임을 앱처럼 합성(에이전트 색 0)해 premultiplied로 얹는다. 사각 밖으로 나간 빛은 버린다
  const pet = readPet("slime"), json = JSON.parse(readFileSync(join(PETS, "slime", "idle.json"), "utf8"));
  const color = readPNG(join(PETS, "slime", "idle.png")), glow = readPNG(join(PETS, "slime", "idle.glow.p0.png"));
  const f = json.frames[0].frame, [px, py] = json.meta.pixelfx.pivot;
  // 웅덩이 끝과 포자는 사각 가장자리에 닿아 답답해 보여서 몸 둘레(pivot ±HALF)만 남긴다
  // 몸에서 멀리 떨어진 포자의 빛(오른쪽의 옅은 얼룩)도 뺀다
  const body = Uint8ClampedArray.from(color.data), light = Uint8ClampedArray.from(glow.data);
  for (let y = 0; y < f.h; y++)
    for (let x = 0; x < f.w; x++) {
      const lim = HALF - Math.max(0, y - (py - 2)), i = ((f.y + y) * color.w + f.x + x) * 4; // 잘린 웅덩이 끝을 아래로 갈수록 한 칸씩 줄여 둥글게
      if (Math.abs(x - px) > lim) body[i + 3] = 0;
      if (Math.abs(x - px) > HALF + 3) light[i + 3] = 0;
    }
  const pm = compositeLayers(body, light, pet.base_palette, pet.agent_palettes[0]);
  overPremul(img, G, G, pm, color.w, color.h, PIVOT[0] - px, PIVOT[1] - py, { sx: f.x, sy: f.y, cw: f.w, ch: f.h });
  for (let i = 0; i < G * G; i++) if (!inSquare(i % G, Math.floor(i / G))) img.fill(0, i * 4, i * 4 + 4);
  return L.upscale(img, G, G, K);
}

// ---------------------------------------------------------------- 메뉴바 템플릿

// 18×18: 둥근 머리, 평평한 바닥, 양옆으로 퍼진 웅덩이 한 줄. 눈은 뚫린 구멍(템플릿은 한 색이라 구멍으로 얼굴을 낸다)
const MENU_1X = [
  "..................",
  "..................",
  "..................",
  "......######......",
  "....##########....",
  "...############...",
  "..##############..",
  "..##############..",
  ".################.",
  ".####.######.####.",
  ".####.######.####.",
  ".################.",
  ".################.",
  ".################.",
  ".################.",
  "##################",
  "..................",
  "..................",
];
// 36×36: 같은 실루엣을 2배 격자에서. 머리는 반지름 15의 원, 바닥은 평평, 웅덩이는 양옆으로 2칸 더 퍼진 2줄,
// 눈은 2×4 구멍, 왼쪽 위에 반달 모양 하이라이트 구멍(1배에서는 칸이 모자라 뺐다)
// 하이라이트 구멍: 머리 왼쪽 위 안쪽의 1px 호(칸을 손으로 찍는다 — 식으로 그리면 굵기가 들쭉날쭉했다)
const HIGHLIGHT = [[12, 10], [13, 10], [14, 10], [10, 11], [11, 11], [9, 12], [8, 13], [8, 14]];
function menu2x() {
  const N = 36, rows = [];
  const cx = 18, top = 6, R = 15, bodyBottom = 29, eyes = [[11, 12], [23, 24]];
  for (let y = 0; y < N; y++) {
    let row = "";
    for (let x = 0; x < N; x++) {
      const X = x + 0.5, Y = y + 0.5;
      let on = false;
      if (Y >= top && Y < bodyBottom) {
        const dy = Math.max(0, top + R - Y); // 머리 원 중심 아래는 곧은 옆면
        on = Math.abs(X - cx) <= Math.sqrt(R * R - dy * dy);
      }
      if (y >= 29 && y <= 30) on = x >= 1 && x <= 34; // 웅덩이
      if (y >= 17 && y <= 20 && eyes.some(([a, b]) => x === a || x === b)) on = false; // 눈
      if (HIGHLIGHT.some(([a, b]) => a === x && b === y)) on = false;
      row += on ? "#" : ".";
    }
    rows.push(row);
  }
  return rows;
}

function template(rows) {
  const n = rows.length, data = new Uint8ClampedArray(n * n * 4);
  rows.forEach((r, y) => [...r].forEach((c, x) => c === "#" && data.set([0, 0, 0, 255], (y * n + x) * 4)));
  return { n, data };
}

// ---------------------------------------------------------------- 실행

const app = appIcon(), m1 = template(MENU_1X), m2 = template(menu2x());
mkdirSync(OUT, { recursive: true });
writeFileSync(join(OUT, "app-icon-1024.png"), L.encodePNG(1024, 1024, app));
writeFileSync(join(OUT, "menubar-template.png"), L.encodePNG(m1.n, m1.n, m1.data));
writeFileSync(join(OUT, "menubar-template@2x.png"), L.encodePNG(m2.n, m2.n, m2.data));
console.log("assets/icons/app-icon-1024.png, menubar-template.png (18), menubar-template@2x.png (36)");

if (process.argv.includes("--review")) {
  // 확인 이미지: 앱 아이콘 1024(그대로), 128·32(nearest로 줄임 — Finder·Dock 크기 근사), 메뉴바 1x·2x를 6배로.
  // 메뉴바 템플릿은 macOS처럼 배경에 맞춰 칠한다(어두운 메뉴바는 흰색, 밝은 메뉴바는 검정)
  const BG = { dark: [0x1e, 0x1e, 0x1e], light: [0xf5, 0xf5, 0xf5] }, dir = join(ART, "review", "icons");
  mkdirSync(dir, { recursive: true });
  const down = (src, s) => {
    const k = 1024 / s, out = new Uint8ClampedArray(s * s * 4);
    for (let y = 0; y < s; y++) for (let x = 0; x < s; x++) out.set(src.subarray(((y * k + (k >> 1)) * 1024 + x * k + (k >> 1)) * 4, ((y * k + (k >> 1)) * 1024 + x * k + (k >> 1)) * 4 + 4), (y * s + x) * 4);
    return out;
  };
  for (const b of ["dark", "light"]) {
    const W = 1024 + 40 + 128 + 40 + 32 + 40 + 18 * 6 + 40 + 36 * 6 + 40, H = 1024 + 80;
    const img = L.canvas(W, H, [...BG[b], 255]);
    const put = (src, w, h, x0, y0) => {
      for (let y = 0; y < h; y++)
        for (let x = 0; x < w; x++) {
          const s = (y * w + x) * 4, a = src[s + 3] / 255, d = ((y0 + y) * W + x0 + x) * 4;
          for (let c = 0; c < 3; c++) img.data[d + c] = Math.round(src[s + c] * a + img.data[d + c] * (1 - a));
        }
    };
    const tint = (t, k) => {
      const ink = b === "dark" ? 255 : 0, out = new Uint8ClampedArray(t.n * k * t.n * k * 4);
      const up = L.upscale(t.data, t.n, t.n, k);
      for (let i = 0; i < out.length; i += 4) if (up[i + 3]) out.set([ink, ink, ink, 255], i);
      return out;
    };
    let x = 20;
    put(app, 1024, 1024, x, 40), (x += 1024 + 40);
    put(down(app, 128), 128, 128, x, 40), (x += 128 + 40);
    put(down(app, 32), 32, 32, x, 40), (x += 32 + 40);
    put(tint(m1, 6), 18 * 6, 18 * 6, x, 40), (x += 18 * 6 + 40);
    put(tint(m2, 6), 36 * 6, 36 * 6, x, 40);
    img.text(`ICONS  APP 1024 / 128 / 32  MENUBAR 18 / 36 (x6)  ${b.toUpperCase()}`, 20, 10, 3, b === "dark" ? [200, 196, 214] : [70, 66, 84]);
    writeFileSync(join(dir, `icons-${b}.png`), img.png());
    console.log(`art/review/icons/icons-${b}.png`);
  }
}
