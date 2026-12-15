#!/usr/bin/env node
// 층 굽기 확인과 합성 fixture(계획 3 Task 1 Step 2, 계획 4 Task 2가 쓴다).
//
//   node art/fixtures/composite/make.mjs
//
// 1) pixelfx가 팔레트 1(파랑)로 직접 구운 시트: `node tools/render.mjs busypets-slime/idle --sheet --opts {palette}`
// 2) 앱 방식: assets/pets/slime/idle.png(color 층)를 팔레트 1로 정확 일치 치환하고 idle.glow.p1.png와 합성(premultiplied)
// 두 시트를 모든 프레임에서 바이트 단위로 비교한다. 다르면 1로 끝난다.
// 그리고 프레임 0을 잘라 이 폴더에 쓴다:
//   color.png     color 층(straight RGBA, 기준 팔레트 = 초록)
//   glow.p1.png   파랑 glow 층(빛이 있으면 RGB = 빛, A = 255)
//   baked.p1.png  pixelfx가 파랑으로 구운 합성(premultiplied RGBA)
// 먼저 `node art/bake.mjs slime/idle`로 idle을 구워 둔다(소스가 art/.pixelfx 안에 복사된다).
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { join, dirname } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { PFX, PETS, lib, readPet, readPNG, compositeLayers } from "../../lib/common.mjs";

const HERE = dirname(fileURLToPath(import.meta.url)), N = 1;
const L = await lib(), pet = readPet("slime"), palette = pet.agent_palettes[N];
const tmp = mkdtempSync(join(process.env.TMPDIR ?? tmpdir(), "busypets-composite-"));
try {
  const r = spawnSync("node", ["tools/render.mjs", "busypets-slime/idle", "--sheet", "--opts", JSON.stringify({ palette }), "--out", tmp], { cwd: PFX, encoding: "utf8" });
  if (r.status !== 0) throw new Error(`render.mjs 실패: ${r.stderr}`);
  const baked = readPNG(join(tmp, "busypets-slime/idle/idle.png"));
  const color = readPNG(join(PETS, "slime/idle.png")), glow = readPNG(join(PETS, `slime/idle.glow.p${N}.png`));
  if (baked.w !== color.w || baked.h !== color.h) throw new Error(`크기가 다르다: pixelfx ${baked.w}x${baked.h}, color 층 ${color.w}x${color.h}`);
  const app = compositeLayers(color.data, glow.data, pet.base_palette, palette);
  let diff = 0, maxd = 0;
  for (let i = 0; i < app.length; i += 4) {
    let d = 0;
    for (let c = 0; c < 4; c++) d = Math.max(d, Math.abs(app[i + c] - baked.data[i + c]));
    if (d) diff++, (maxd = Math.max(maxd, d));
  }
  console.log(`팔레트 ${N}: 앱 방식 합성과 pixelfx 직접 굽기가 다른 픽셀 ${diff} / ${app.length / 4}, 최대 채널 차 ${maxd}`);

  const json = JSON.parse(readFileSync(join(PETS, "slime/idle.json"), "utf8")), f = json.frames[0].frame;
  const crop = (img) => {
    const out = new Uint8Array(f.w * f.h * 4);
    for (let y = 0; y < f.h; y++) out.set(img.data.subarray(((f.y + y) * img.w + f.x) * 4, ((f.y + y) * img.w + f.x + f.w) * 4), y * f.w * 4);
    return L.encodePNG(f.w, f.h, out);
  };
  writeFileSync(join(HERE, "color.png"), crop(color));
  writeFileSync(join(HERE, `glow.p${N}.png`), crop(glow));
  writeFileSync(join(HERE, `baked.p${N}.png`), crop(baked));
  console.log(`프레임 0 (${f.w}x${f.h}) -> art/fixtures/composite/color.png, glow.p${N}.png, baked.p${N}.png`);
  process.exitCode = diff ? 1 : 0;
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
