#!/usr/bin/env node
// 확인 이미지를 만든다(계획 3 Task 1, Task 2 절차 4번). 결과는 art/review/(커밋하지 않음)에 쓴다.
//
//   node art/review.mjs <id> [--palette <n>] [--all]
//     art/review/<id>/contact-dark.png, contact-light.png   contact sheet(어두운 #1e1e1e, 밝은 #f5f5f5 배경)
//     art/review/<id>/anim-dark.gif, anim-light.gif         2배율 GIF
//     art/review/<id>/anim-flip-dark.gif                    좌우 뒤집은 2배율 GIF(어두운 배경)
//     --palette n(펫만, 기본 0)이면 파일 이름 끝에 .p<n>을 붙인다. --all이면 contact sheet에 모든 프레임
//   node art/review.mjs <pet>/<state> --palettes
//     art/review/<id>/palettes-dark.png, palettes-light.png  에이전트 색 0–7을 한 줄씩(Task 8)
//     art/review/<id>/palettes-dark.gif, palettes-light.gif  8색을 나란히 움직이는 GIF
//   node art/review.mjs <pet>/conducting --with-minis <n>
//     art/review/<id>/minis<n>-dark|light.png|gif   지휘하는 펫 오른쪽에 <pet>/mini n마리(Task 5)
//   node art/review.mjs --scene <glare|fight|lightning> [--pet slime] [--gap <px>]
//     art/review/scene-<name>/scene-dark|light.png|gif   두 펫이 마주 보는 장면(Task 7). 왼쪽 펫은 색 0,
//     오른쪽 펫은 색 1이고 좌우를 뒤집는다. fight는 fight-cloud, lightning은 lightning 이펙트를 두 펫 사이에 얹는다.
//   node art/review.mjs --light-check [--palette <n>]
//     art/review/light-check/light[.p<n>].png, dark[.p<n>].png   light_background_check(Task 8): 목록의 모든 시트를
//     한 장에 한 줄씩(프레임 8개). 밝은 배경에서 뿌연 glow나 지저분한 외곽을 한 번에 찾는다. 어두운 배경은 비교용
//
// 그리는 순서는 앱과 같다(계획 3 Global Constraints): 펫은 color 층의 기준 팔레트 색을 에이전트 팔레트 n으로
// 정확 일치 치환 → glow.p<n> 층과 pixelfx composite 식으로 합성 → premultiplied로 배경 위에 얹기.
// 이펙트 시트는 이미 premultiplied이므로 그대로 premultiplied로 얹는다. straight로 얹지 않는다.
import { readFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ART, PETS, EFFECTS, N_PALETTES, lib, parseId, readPet, readPNG, compositeLayers, overPremul, allSheetIds } from "./lib/common.mjs";

const L = await lib();
const BGS = { dark: [0x1e, 0x1e, 0x1e], light: [0xf5, 0xf5, 0xf5] };
const INK = { dark: [200, 196, 214], light: [70, 66, 84] }, DIM = { dark: [140, 134, 160], light: [120, 116, 136] };

const args = process.argv.slice(2), flags = {}, ids = [];
for (let i = 0; i < args.length; i++) {
  const a = args[i];
  if (!a.startsWith("--")) ids.push(a);
  else if (["palettes", "all", "light-check"].includes(a.slice(2))) flags[a.slice(2)] = true;
  else if (["palette", "with-minis", "scene", "pet", "gap"].includes(a.slice(2)) && i + 1 < args.length) flags[a.slice(2)] = args[++i];
  else usage(`모르는 옵션이거나 값이 없다: ${a}`);
}
function usage(m) {
  if (m) console.error(m);
  console.error("usage: node art/review.mjs <id> [--palette n] [--all] | <pet>/<state> --palettes | <pet>/conducting --with-minis n | --scene glare|fight|lightning [--pet slime] [--gap px] | --light-check [--palette n]");
  process.exit(2);
}


// ---------------------------------------------------------------- 시트 읽기

/**
 * 시트 하나를 앱처럼 premultiplied 프레임으로 읽는다. 펫은 palette n으로 층 합성, 이펙트는 시트 그대로.
 * 반환: { id, w, h, fps, loop, n, pivot, anchors, frame(i) → premultiplied RGBA(w*h*4) }
 */
function loadSprite(id, palette = 0) {
  const p = parseId(id);
  const dir = p.kind === "pet" ? join(PETS, p.pet) : EFFECTS, name = p.kind === "pet" ? p.state : p.name;
  const need = [join(dir, `${name}.png`), join(dir, `${name}.json`)];
  if (p.kind === "pet") need.push(join(dir, `${name}.glow.p${palette}.png`));
  const missing = need.filter((f) => !existsSync(f));
  if (missing.length) throw new Error(`${id}: 시트가 없다(${missing.map((f) => f.slice(ART.length - 3)).join(", ")}). 먼저 node art/bake.mjs ${id}`);
  const json = JSON.parse(readFileSync(need[1], "utf8")), m = json.meta.pixelfx, img = readPNG(need[0]);
  let pm = img.data;
  if (p.kind === "pet") {
    const toml = readPet(p.pet), glow = readPNG(need[2]);
    if (glow.w !== img.w || glow.h !== img.h) throw new Error(`${id}: glow.p${palette} 크기가 color 층과 다르다`);
    if (!(palette >= 0 && palette < N_PALETTES)) throw new Error(`palette는 0–${N_PALETTES - 1}이다`);
    pm = compositeLayers(img.data, glow.data, toml.base_palette, toml.agent_palettes[palette]);
  }
  const [w, h] = m.frameSize;
  return {
    id, w, h, fps: m.fps, loop: m.loop, n: json.frames.length, pivot: m.pivot, anchors: m.anchors ?? {},
    frame(i) {
      const f = json.frames[i].frame, out = new Uint8ClampedArray(w * h * 4);
      for (let y = 0; y < h; y++) out.set(pm.subarray(((f.y + y) * img.w + f.x) * 4, ((f.y + y) * img.w + f.x + w) * 4), y * w * 4);
      return out;
    },
  };
}

// ---------------------------------------------------------------- 장면(여러 시트를 한 캔버스에)

/**
 * items: [{ sprite, x, y, flip }] — (x, y)는 그 시트의 pivot이 놓일 장면 좌표(발바닥 기준선은 y = 0).
 * 앞의 것부터 그린다. 시간 t의 프레임은 시트마다 floor(t * fps)(반복이면 n으로 나눈 나머지, 한 번이면 마지막에서 멈춤).
 */
function composeScene(items) {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const it of items) {
    const { w, h, pivot } = it.sprite, px = it.flip ? w - 1 - pivot[0] : pivot[0];
    it.ox = it.x - px; it.oy = it.y - pivot[1];
    x0 = Math.min(x0, it.ox); y0 = Math.min(y0, it.oy); x1 = Math.max(x1, it.ox + w); y1 = Math.max(y1, it.oy + h);
  }
  const fps = Math.max(...items.map((it) => it.sprite.fps));
  const dur = Math.max(...items.map((it) => it.sprite.n / it.sprite.fps));
  const n = Math.max(1, Math.round(dur * fps)), w = x1 - x0, h = y1 - y0;
  const cache = new Map();
  const get = (s, i) => {
    const k = `${s.id}#${s.palette}#${i}`;
    if (!cache.has(k)) cache.set(k, s.frame(i));
    return cache.get(k);
  };
  return {
    w, h, fps, n, loop: items.every((it) => it.sprite.loop),
    // 배경 bg 위에 i번째 장면 프레임을 그린 불투명 RGBA
    render(i, bg) {
      const out = new Uint8ClampedArray(w * h * 4);
      for (let j = 0; j < w * h; j++) out.set([...bg, 255], j * 4);
      const t = i / fps;
      for (const it of items) {
        const s = it.sprite, k = Math.floor(t * s.fps + 1e-6), fi = s.loop ? k % s.n : Math.min(k, s.n - 1);
        overPremul(out, w, h, get(s, fi), s.w, s.h, it.ox - x0, it.oy - y0, { flip: !!it.flip });
      }
      return out;
    },
  };
}

// ---------------------------------------------------------------- 출력

/** 장면 프레임들의 contact sheet(배율 zoom, 프레임 번호와 시각을 적는다). */
function contact(sc, title, bgName, { all = false, zoom = 3, max = 16 } = {}) {
  const bg = BGS[bgName], idx = all ? [...Array(sc.n).keys()] : L.pickFrames(sc.n, max);
  const cw = sc.w * zoom, ch = sc.h * zoom, pad = 8, label = 16, head = 30;
  const cols = Math.max(1, Math.min(idx.length, Math.floor((1600 - pad) / (cw + pad))));
  const rows = Math.ceil(idx.length / cols);
  const img = L.canvas(pad + cols * (cw + pad), head + rows * (ch + label + pad) + pad, [...bg, 255]);
  img.text(title, pad, 8, 3, INK[bgName]);
  idx.forEach((fi, j) => {
    const x = pad + (j % cols) * (cw + pad), y = head + Math.floor(j / cols) * (ch + label + pad);
    img.text(`${fi}  ${(fi / sc.fps).toFixed(2)}`, x, y, 2, DIM[bgName]);
    pasteOpaque(img, L.upscale(sc.render(fi, bg), sc.w, sc.h, zoom), cw, ch, x, y + label);
  });
  return img.png();
}
function pasteOpaque(img, src, sw, sh, x, y) {
  for (let yy = 0; yy < sh; yy++) img.data.set(src.subarray(yy * sw * 4, (yy + 1) * sw * 4), ((y + yy) * img.w + x) * 4);
}
function gif(file, sc, bgName, k = 2) {
  const frames = Array.from({ length: sc.n }, (_, i) => ({ color: sc.render(i, BGS[bgName]) }));
  if (!L.writeVideo(file, { w: sc.w, h: sc.h, fps: sc.fps, frames }, k, { loops: sc.loop ? 2 : 1 })) throw new Error("ffmpeg가 없어 GIF를 만들지 못했다");
  return file;
}
const save = (file, buf) => (mkdirSync(join(file, ".."), { recursive: true }), writeFileSync(file, buf), file);
const outDir = (id) => join(ART, "review", ...id.split("/"));
const titleOf = (s, extra = "") => `${s.id}  ${s.w}x${s.h}  ${s.n}F @${s.fps}  ${s.loop ? "LOOP" : "ONE-SHOT"}${extra}`;

// ---------------------------------------------------------------- 모드

function single(id) {
  const p = parseId(id), dir = outDir(id), made = [];
  if (flags.palettes) {
    if (p.kind !== "pet") throw new Error("--palettes는 펫 상태에만 쓴다");
    return palettes(id, dir);
  }
  if (flags["with-minis"] !== undefined) {
    if (p.kind !== "pet") throw new Error("--with-minis는 펫 상태(conducting)에만 쓴다");
    return minis(p, +flags["with-minis"], dir);
  }
  const pal = flags.palette === undefined ? 0 : +flags.palette;
  if (p.kind !== "pet" && pal) throw new Error("--palette는 펫 상태에만 쓴다");
  const s = loadSprite(id, pal), sfx = pal ? `.p${pal}` : "";
  const sc = composeScene([{ sprite: s, x: 0, y: 0 }]), flip = composeScene([{ sprite: s, x: 0, y: 0, flip: true }]);
  const title = titleOf(s, p.kind === "pet" ? `  PALETTE ${pal}` : "  EFFECT");
  for (const b of ["dark", "light"]) made.push(save(join(dir, `contact-${b}${sfx}.png`), contact(sc, title, b, { all: flags.all })));
  for (const b of ["dark", "light"]) made.push(gif(join(dir, `anim-${b}${sfx}.gif`), sc, b));
  made.push(gif(join(dir, `anim-flip-dark${sfx}.gif`), flip, "dark"));
  return made;
}

// 에이전트 색 8개: contact는 한 줄에 한 색(프레임 8개), GIF는 8마리를 나란히
function palettes(id, dir) {
  const sprites = Array.from({ length: N_PALETTES }, (_, n) => Object.assign(loadSprite(id, n), { palette: n }));
  const s0 = sprites[0], idx = L.pickFrames(s0.n, 8), zoom = 3, pad = 8, label = 16, head = 30;
  const cw = s0.w * zoom, ch = s0.h * zoom, made = [];
  for (const b of ["dark", "light"]) {
    const img = L.canvas(pad + 40 + idx.length * (cw + pad), head + N_PALETTES * (ch + pad) + label, [...BGS[b], 255]);
    img.text(`${titleOf(s0)}  PALETTES 0-${N_PALETTES - 1}`, pad, 8, 3, INK[b]);
    idx.forEach((fi, j) => img.text(`${fi}`, pad + 40 + j * (cw + pad), head, 2, DIM[b]));
    sprites.forEach((s, n) => {
      const sc = composeScene([{ sprite: s, x: 0, y: 0 }]), y = head + label + n * (ch + pad);
      img.text(`P${n}`, pad, y + ch / 2 - 6, 3, INK[b]);
      idx.forEach((fi, j) => pasteOpaque(img, L.upscale(sc.render(fi, BGS[b]), sc.w, sc.h, zoom), cw, ch, pad + 40 + j * (cw + pad), y));
    });
    made.push(save(join(dir, `palettes-${b}.png`), img.png()));
  }
  const row = composeScene(sprites.map((s, n) => ({ sprite: s, x: n * Math.round(s.w * 0.6), y: 0 })));
  for (const b of ["dark", "light"]) made.push(gif(join(dir, `palettes-${b}.gif`), row, b));
  return made;
}

// 지휘하는 펫 + 작은 슬라임 n마리(렌더러가 하는 배치의 확인용 근사: 오른쪽으로 일정 간격)
function minis(p, count, dir) {
  if (!(count >= 1 && count <= 8)) throw new Error("--with-minis는 1–8이다");
  const pal = flags.palette === undefined ? 0 : +flags.palette;
  const main = Object.assign(loadSprite(p.id, pal), { palette: pal }), mini = Object.assign(loadSprite(`${p.pet}/mini`, pal), { palette: pal });
  const first = 30, step = 20, items = [{ sprite: main, x: 0, y: 0 }];
  for (let i = 0; i < count; i++) items.push({ sprite: mini, x: first + i * step, y: 0 });
  const sc = composeScene(items), made = [], title = `${p.id} + ${count} MINI  ${sc.n}F @${sc.fps}`;
  for (const b of ["dark", "light"]) made.push(save(join(dir, `minis${count}-${b}.png`), contact(sc, title, b, { zoom: 2 })));
  for (const b of ["dark", "light"]) made.push(gif(join(dir, `minis${count}-${b}.gif`), sc, b));
  return made;
}

// 충돌 장면: 왼쪽 펫(색 0, 오른쪽을 봄)과 오른쪽 펫(색 1, 뒤집어 왼쪽을 봄), 사이 이펙트는 위에 얹는다
function scene(name) {
  const SCENES = { glare: { state: "glare", gap: 64 }, fight: { state: "fight", gap: 44, fx: "fight-cloud" }, lightning: { state: "shocked", gap: 56, fx: "lightning" } };
  const S = SCENES[name];
  if (!S) throw new Error(`--scene은 ${Object.keys(SCENES).join("|")} 중 하나다`);
  const pet = flags.pet ?? "slime", gap = flags.gap ? +flags.gap : S.gap, id = `${pet}/${S.state}`;
  const a = Object.assign(loadSprite(id, 0), { palette: 0 }), b = Object.assign(loadSprite(id, 1), { palette: 1 });
  const items = [{ sprite: a, x: -Math.round(gap / 2), y: 0 }, { sprite: b, x: gap - Math.round(gap / 2), flip: true, y: 0 }];
  if (S.fx) {
    const e = Object.assign(loadSprite(S.fx), { palette: "fx" });
    items.push({ sprite: e, x: Math.round((items[0].x + items[1].x) / 2), y: 0 }); // anchor between: 두 pivot의 가운데
  }
  const sc = composeScene(items), dir = join(ART, "review", `scene-${name}`), made = [];
  const title = `SCENE ${name}: ${id} P0 + P1(FLIP)${S.fx ? ` + ${S.fx}` : ""}  GAP ${gap}  ${sc.n}F @${sc.fps}`;
  for (const bg of ["dark", "light"]) made.push(save(join(dir, `scene-${bg}.png`), contact(sc, title, bg, { zoom: 2 })));
  for (const bg of ["dark", "light"]) made.push(gif(join(dir, `scene-${bg}.gif`), sc, bg));
  return made;
}

// light_background_check(Task 8): 목록의 모든 시트를 배경 한 장에 한 줄씩. 펫은 palette n, 이펙트는 시트 그대로
function lightCheck() {
  const pal = flags.palette === undefined ? 0 : +flags.palette, sfx = pal ? `.p${pal}` : "";
  const sprites = allSheetIds().map((id) => Object.assign(loadSprite(id, parseId(id).kind === "pet" ? pal : 0), { palette: pal }));
  const zoom = 2, pad = 8, label = 16, head = 30, per = 8, nameW = 150;
  const cw = Math.max(...sprites.map((s) => s.w)) * zoom, rows = sprites.map((s) => s.h * zoom);
  const dir = join(ART, "review", "light-check"), made = [];
  for (const b of ["light", "dark"]) {
    const H = head + rows.reduce((a, h) => a + h + pad, 0) + pad;
    const img = L.canvas(pad + nameW + per * (cw + pad), H, [...BGS[b], 255]);
    img.text(`LIGHT BACKGROUND CHECK  ${sprites.length} SHEETS  PET PALETTE ${pal}  (${b.toUpperCase()})`, pad, 8, 3, INK[b]);
    let y = head;
    sprites.forEach((s, r) => {
      const sc = composeScene([{ sprite: s, x: 0, y: 0 }]);
      img.text(s.id.toUpperCase(), pad, y + rows[r] / 2 - 6, 2, INK[b]);
      L.pickFrames(sc.n, per).forEach((fi, j) => pasteOpaque(img, L.upscale(sc.render(fi, BGS[b]), sc.w, sc.h, zoom), sc.w * zoom, sc.h * zoom, pad + nameW + j * (cw + pad), y));
      y += rows[r] + pad;
    });
    made.push(save(join(dir, `${b}${sfx}.png`), img.png()));
  }
  return made;
}

// ---------------------------------------------------------------- 실행

try {
  const made = flags["light-check"] ? lightCheck() : flags.scene ? scene(flags.scene) : ids.length === 1 ? single(ids[0]) : usage("id 하나가 필요하다");
  for (const f of made) console.log(f.slice(ART.length - 3));
} catch (e) {
  console.error(`FAILED: ${e.message}`);
  process.exit(1);
}
