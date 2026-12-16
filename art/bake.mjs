#!/usr/bin/env node
// 펫 상태와 공용 이펙트를 pixelfx로 굽는다(계획 3 Task 1).
//
//   node art/bake.mjs                 pet.toml·effects.toml에 적힌 것 전부
//   node art/bake.mjs slime/idle      펫 상태 하나: assets/pets/slime/idle.png, idle.glow.p0–p7.png, idle.json
//   node art/bake.mjs poof            공용 이펙트 하나: assets/effects/poof.png, poof.json
//
// 소스를 art/.pixelfx/src/fx/ 안에 복사해서 pixelfx로 굽는다(art/.pixelfx는 sh art/fetch-pixelfx.sh로 받는다).
//   art/fx/pets/<pet>/<state>.js  → src/fx/busypets-<pet>/<state>.js   (pixelfx id busypets-<pet>/<state>)
//   art/fx/effects/<name>.js      → src/fx/busypets/<name>.js           (pixelfx id busypets/<name>)
// 같은 폴더의 `_`로 시작하는 도우미(.js)도 함께 복사한다. 소스 안의 import는 복사된 자리 기준이다
// (pixelfx core는 "../../core/index.js", critters 도우미는 "../critters/_lib.js").
//
// 펫 상태(계획 3 Global Constraints "에이전트 색 층", eff3f4f:spikes/layers.mjs와 같은 형식):
//   <state>.png          color 층. renderFrames의 raw(color 버퍼)를 합성하지 않고 그대로 쓴 straight RGBA
//   <state>.glow.p<n>.png  pet.toml agent_palettes[n]으로 구운 light 버퍼. 빛이 있으면 RGB = 빛, A = 255. 없으면 0
//   <state>.json         spriteSheet의 Aseprite JSON. meta.pixelfx에 anchors(소스 meta.anchors, head 필수)와
//                        소스 meta.sheet의 값(stride_px, beat_frames 등)을 더한다
// 공용 이펙트: `node tools/render.mjs busypets/<name> --sheet`와 같은 합성 시트(spriteSheet, RGB는 premultiplied).
import { mkdirSync, copyFileSync, readdirSync, existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ART, PFX, PETS, EFFECTS, N_PALETTES, lib, parseId, readPet, allSheetIds } from "./lib/common.mjs";

const L = await lib();
const args = process.argv.slice(2);
if (args.some((a) => a.startsWith("-"))) {
  console.error("usage: node art/bake.mjs [<pet>/<state> | <effect>]...");
  process.exit(2);
}
const ids = args.length ? args : allSheetIds();
const listed = new Set(allSheetIds());
let failed = 0;

for (const id of ids) {
  try {
    if (!listed.has(id)) throw new Error("pet.toml [states]나 effects.toml에 없는 id다");
    const p = parseId(id);
    const out = p.kind === "pet" ? await bakePet(p) : await bakeEffect(p);
    console.log(`${id}  ${out}`);
  } catch (e) {
    failed++;
    console.error(`${id}  FAILED: ${e.message}`);
  }
}
process.exit(failed ? 1 : 0);

/**
 * 소스와 같은 폴더의 `_*.js` 도우미를 pixelfx 안에 복사하고 pixelfx id를 돌려준다. shared가 있으면 그 폴더의
 * `_*.js`(펫끼리 같이 쓰는 art/fx/pets/_*.js)도 같은 자리에 복사한다(펫 폴더의 같은 이름 파일이 이긴다).
 */
function install(srcDir, file, category, shared = null) {
  const src = join(srcDir, file);
  if (!existsSync(src)) throw new Error(`소스가 없다: ${src.slice(ART.length - 3)}`);
  const dst = join(PFX, "src", "fx", category);
  mkdirSync(dst, { recursive: true });
  for (const dir of shared ? [shared, srcDir] : [srcDir])
    for (const f of readdirSync(dir)) if (f.startsWith("_") && f.endsWith(".js")) copyFileSync(join(dir, f), join(dst, f));
  copyFileSync(src, join(dst, file));
  return `${category}/${file.slice(0, -3)}`;
}

async function bakePet({ pet, state }) {
  const toml = readPet(pet), pals = toml.agent_palettes;
  if (!Array.isArray(pals) || pals.length !== N_PALETTES) throw new Error(`pet.toml agent_palettes가 ${N_PALETTES}개가 아니다`);
  const fx = await L.loadEffect(install(join(ART, "fx", "pets", pet), `${state}.js`, `busypets-${pet}`, join(ART, "fx", "pets")));
  const head = fx.meta.anchors?.head;
  if (!Array.isArray(head) || head.length !== 2) throw new Error("소스 meta.anchors.head([x, y], pivot 기준)가 없다");
  const renders = pals.map((palette) => L.renderFrames(fx, { options: { palette } }));
  const r0 = renders[0], { w, h, frames } = r0;
  const s = L.spriteSheet(fx, r0, state); // 배치(열 수)와 JSON
  const cols = s.json.meta.pixelfx.columns, W = cols * w, H = Math.ceil(frames.length / cols) * h;
  s.json.meta.pixelfx.anchors = { ...fx.meta.anchors };
  Object.assign(s.json.meta.pixelfx, fx.meta.sheet ?? {});

  // key: "raw"(color 층) 또는 "light"(glow 층)
  const layer = (frs, key) => {
    const img = new Uint8Array(W * H * 4);
    frs.forEach((f, i) => {
      const ox = (i % cols) * w, oy = Math.floor(i / cols) * h;
      for (let y = 0; y < h; y++)
        for (let x = 0; x < w; x++) {
          const v = f[key][y * w + x], d = ((oy + y) * W + ox + x) * 4;
          if (key === "raw") (img[d] = v & 255), (img[d + 1] = (v >>> 8) & 255), (img[d + 2] = (v >>> 16) & 255), (img[d + 3] = v >>> 24);
          else if (v & 0xffffff) (img[d] = v & 255), (img[d + 1] = (v >>> 8) & 255), (img[d + 2] = (v >>> 16) & 255), (img[d + 3] = 255);
        }
    });
    return L.encodePNG(W, H, img);
  };
  const dir = join(PETS, pet);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${state}.png`), layer(frames, "raw"));
  renders.forEach((r, n) => writeFileSync(join(dir, `${state}.glow.p${n}.png`), layer(r.frames, "light")));
  writeFileSync(join(dir, `${state}.json`), JSON.stringify(s.json, null, 1) + "\n");
  return `${frames.length} frames ${w}x${h} @${r0.fps}, sheet ${W}x${H} -> assets/pets/${pet}/${state}.png, .glow.p0–p${N_PALETTES - 1}.png, .json`;
}

async function bakeEffect({ name }) {
  const fx = await L.loadEffect(install(join(ART, "fx", "effects"), `${name}.js`, "busypets"));
  const r = L.renderFrames(fx, {});
  const s = L.spriteSheet(fx, r, name);
  mkdirSync(EFFECTS, { recursive: true });
  writeFileSync(join(EFFECTS, `${name}.png`), s.png);
  writeFileSync(join(EFFECTS, `${name}.json`), JSON.stringify(s.json, null, 1) + "\n");
  return `${r.n} frames ${r.w}x${r.h} @${r.fps} -> assets/effects/${name}.png, .json`;
}
