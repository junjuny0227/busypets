// pixelfx 슬라임을 color 층과 light(glow) 층으로 나눠 굽는다(질문 7, 팔레트 방식 C 검토).
// pixelfx는 그릴 때 두 버퍼를 따로 둔다: color(팔레트 색을 그대로 넣고 반투명은 디더로), light(glow를 더하는 RGB).
// `render.mjs --sheet`는 둘을 합성해 한 장으로 굽는다. 여기서는 합성하지 않고 따로 쓴다.
//
// usage: node spikes/layers.mjs <pixelfx dir> <out dir> [<이름>=<#7색,쉼표로> ...]
//   <out>/slime-color.png         color 층(straight RGBA, RGB는 기준 팔레트 색 그대로)
//   <out>/slime-light.png         light 층, 기준 팔레트(RGB = 더하는 빛, 빛이 있으면 A=255, 없으면 0)
//   <out>/slime-light-<이름>.png  같은 light 층을 그 팔레트로 구운 것(에이전트 색마다 glow를 따로 굽기)
//   <out>/slime.json              시트 JSON(render.mjs --sheet와 같은 배치)
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { writeFileSync, mkdirSync } from "node:fs";

const [PFX, OUT, ...extra] = process.argv.slice(2);
if (!PFX || !OUT) {
  console.error("usage: node spikes/layers.mjs <pixelfx dir> <out dir> [<이름>=<#7색,쉼표로> ...]");
  process.exit(2);
}
const lib = await import(pathToFileURL(join(PFX, "tools/lib/fxlib.mjs")));
const { encodePNG } = await import(pathToFileURL(join(PFX, "tools/lib/png.mjs")));
mkdirSync(OUT, { recursive: true });

const fx = await lib.loadEffect("critters/slime");
const r = lib.renderFrames(fx, {});
const { w, h, frames } = r;
const s = lib.spriteSheet(fx, r, "slime"); // 같은 배치(열 수)를 쓰려고 JSON만 가져온다
const cols = s.json.meta.pixelfx.columns, rows = Math.ceil(frames.length / cols), W = cols * w, H = rows * h;

// key: "raw"(color 층) 또는 "light"
const layer = (frs, key) => {
  const out = new Uint8Array(W * H * 4);
  frs.forEach((f, i) => {
    const ox = (i % cols) * w, oy = Math.floor(i / cols) * h;
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) {
        const v = f[key][y * w + x], d = ((oy + y) * W + ox + x) * 4;
        if (key === "raw") out.set([v & 255, (v >>> 8) & 255, (v >>> 16) & 255, v >>> 24], d);
        else if (v & 0xffffff) out.set([v & 255, (v >>> 8) & 255, (v >>> 16) & 255, 255], d);
      }
  });
  return out;
};
writeFileSync(join(OUT, "slime-color.png"), encodePNG(W, H, layer(frames, "raw")));
writeFileSync(join(OUT, "slime-light.png"), encodePNG(W, H, layer(frames, "light")));
for (const arg of extra) {
  const [name, pal] = arg.split("=");
  const rr = lib.renderFrames(fx, { options: { palette: pal.split(",") } });
  writeFileSync(join(OUT, `slime-light-${name}.png`), encodePNG(W, H, layer(rr.frames, "light")));
}
writeFileSync(join(OUT, "slime.json"), JSON.stringify(s.json, null, 1));
console.log(`${frames.length} frames ${w}x${h}, sheet ${W}x${H} -> ${OUT}: slime-color.png, slime-light.png, ${extra.length} slime-light-<name>.png, slime.json`);
