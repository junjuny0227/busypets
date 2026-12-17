#!/usr/bin/env node
// 구운 시트를 검사한다(계획 3 Task 1). 어긴 항목을 출력하고 1로 끝난다.
//
//   node art/validate.mjs                    pet.toml·effects.toml에 적힌 시트 전부
//   node art/validate.mjs --only slime/idle  그 시트만(여러 번 줄 수 있다). 펫 상태의 발 위치는 기준 Idle과 비교하므로
//                                            <pet>/idle 시트가 있어야 한다
//
// 규칙(계획 3 Task 1 Interfaces, Review Focus):
//   files          목록의 모든 시트에 PNG와 JSON이 있다. 펫 상태는 <s>.png, <s>.json, <s>.glow.p0–p7.png 10개
//   layers         펫 상태의 color 층과 glow 층 8장의 크기가 같고 JSON meta.size와 같다. glow 픽셀의 A는 0 또는 255
//   palette_purity color 층에서 A > 0인 모든 픽셀의 RGB가 base_palette 7색이나 prop_colors 중 하나다.
//                  prop_colors는 base_palette와 겹치지 않는다. (계획 1의 슬라임 color 층 팔레트 밖 4픽셀은 pixelfx
//                  sparkle()의 가운데 흰 점 #ffffff였다. 이 색은 prop_colors에 넣어 치환하지 않는다. 따로 허용 규칙은 없다)
//   meta           meta.pixelfx에 fps, frames, frameSize, pivot, loop가 있다. 펫 상태는 anchors.head도 있다
//   pivot          pivot은 발바닥 중앙이다: 펫 상태 첫 프레임(meta.pixelfx.feet_frame이 있으면 그 프레임)의 color 층에서
//                  몸(base_palette 색)의 가장 아래 줄이 pivot y와 ±1px, 그 줄의 몸 가운데가 pivot x와 ±1px 안이고,
//                  그 발 위치가 기준 Idle과 ±1px 안이다
//   size           프레임 높이 80px 이하(모든 시트). 펫 상태 시트 픽셀 수(가로 × 세로) 552,000 이하
//   fps            차분한 반복 상태는 12fps 이하, 큰 동작과 이펙트는 24–30fps(계획 3 Global Constraints와 Task 3–7 표)
//   palettes       에이전트 팔레트 8개가 각각 서로 다른 7색, 팔레트끼리 다르고, 0번 = base_palette, prop_colors와 겹치는 색 없음(Task 8)
import { readFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { PETS, EFFECTS, N_PALETTES, parseId, readPet, readPNG, hexKey, keyHex, rgbKey, allSheetIds } from "./lib/common.mjs";

const MAX_FRAME_H = 80, MAX_SHEET_PX = 552000;
// fps 규칙: 계획 3 Global Constraints "fps"와 Task 3–7 표
const CALM = new Set(["idle", "thinking", "typing", "building", "juggling", "conducting", "waiting", "glare", "mini", "held"]);
const BIG = new Set(["walk", "enter", "exit", "idle-hop", "done", "error", "fight", "shocked"]);
const CALM_EFFECTS = new Set(["exclaim", "think-bubble", "vein"]); // 표에서 12fps로 정한 이펙트. 나머지 이펙트는 24–30

const args = process.argv.slice(2), only = [];
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--only" && i + 1 < args.length) only.push(args[++i]);
  else {
    console.error("usage: node art/validate.mjs [--only <pet>/<state> | --only <effect>]...");
    process.exit(2);
  }
}
const listed = allSheetIds(), ids = only.length ? only : listed;
let problems = 0;
const petCache = new Map(), idleFeet = new Map();

for (const id of ids) {
  const errs = [];
  try {
    if (!listed.includes(id)) errs.push("files: pet.toml [states]나 effects.toml에 없는 id다");
    else {
      const p = parseId(id);
      if (p.kind === "pet") checkPet(p, errs);
      else checkEffect(p, errs);
    }
  } catch (e) {
    errs.push(`error: ${e.message}`);
  }
  problems += errs.length;
  console.log(errs.length ? `FAIL  ${id}\n${errs.map((e) => `  - ${e}`).join("\n")}` : `ok    ${id}`);
}
console.log(`\n${ids.length} sheets: ${problems ? `${problems} problems` : "all pass"}`);
process.exit(problems ? 1 : 0);

// ---------------------------------------------------------------- 펫

function pet(name) {
  if (!petCache.has(name)) {
    const t = readPet(name), errs = [];
    const base = new Set((t.base_palette ?? []).map(hexKey)), props = new Set((t.prop_colors ?? []).map(hexKey));
    if (base.size !== 7) errs.push("palette_purity: base_palette가 서로 다른 7색이 아니다");
    for (const k of props) if (base.has(k)) errs.push(`palette_purity: prop_colors ${keyHex(k)}가 base_palette와 겹친다`);
    if (!Array.isArray(t.agent_palettes) || t.agent_palettes.length !== N_PALETTES) errs.push(`layers: agent_palettes가 ${N_PALETTES}개가 아니다`);
    else checkPalettes(t, props, errs);
    petCache.set(name, { t, base, props, errs });
  }
  return petCache.get(name);
}

/**
 * palettes(계획 3 Task 8): 에이전트 팔레트 8개가 각각 서로 다른 7색이고, 팔레트끼리 같지 않고, 0번이 base_palette와 같고,
 * 어느 팔레트의 색도 prop_colors와 겹치지 않는다(겹치면 소품과 몸이 구별되지 않는다).
 */
function checkPalettes(t, props, errs) {
  const keys = t.agent_palettes.map((pal) => (Array.isArray(pal) ? pal.map(hexKey) : []));
  keys.forEach((k, n) => {
    if (k.length !== 7 || new Set(k).size !== 7) errs.push(`palettes: agent_palettes[${n}]가 서로 다른 7색이 아니다`);
    for (const c of k) if (props.has(c)) errs.push(`palettes: agent_palettes[${n}]의 ${keyHex(c)}가 prop_colors와 겹친다`);
    for (let m = 0; m < n; m++) if (k.join() === keys[m].join()) errs.push(`palettes: agent_palettes[${n}]가 [${m}]과 같다`);
  });
  if (keys[0]?.join() !== (t.base_palette ?? []).map(hexKey).join()) errs.push("palettes: agent_palettes[0]이 base_palette와 다르다");
}

function checkPet({ pet: name, state, id }, errs) {
  const P = pet(name), dir = join(PETS, name);
  errs.push(...P.errs);
  const files = [`${state}.png`, `${state}.json`, ...Array.from({ length: N_PALETTES }, (_, n) => `${state}.glow.p${n}.png`)];
  const missing = files.filter((f) => !existsSync(join(dir, f)));
  if (missing.length) return errs.push(`files: 없다 — ${missing.join(", ")}`);

  const json = JSON.parse(readFileSync(join(dir, `${state}.json`), "utf8")), m = json.meta?.pixelfx ?? {};
  checkMeta(m, errs, true);
  const color = readPNG(join(dir, `${state}.png`));
  if (json.meta?.size && (json.meta.size.w !== color.w || json.meta.size.h !== color.h)) errs.push(`layers: color 층 ${color.w}x${color.h}가 JSON meta.size ${json.meta.size.w}x${json.meta.size.h}와 다르다`);
  for (let n = 0; n < N_PALETTES; n++) {
    const g = readPNG(join(dir, `${state}.glow.p${n}.png`));
    if (g.w !== color.w || g.h !== color.h) {
      errs.push(`layers: glow.p${n} ${g.w}x${g.h}가 color 층 ${color.w}x${color.h}와 다르다`);
      continue;
    }
    let bad = 0;
    for (let i = 3; i < g.data.length; i += 4) if (g.data[i] !== 0 && g.data[i] !== 255) bad++;
    if (bad) errs.push(`layers: glow.p${n}에 A가 0도 255도 아닌 픽셀 ${bad}개`);
  }

  // palette_purity
  const off = new Map();
  let offN = 0;
  for (let i = 0; i < color.data.length; i += 4) {
    if (!color.data[i + 3]) continue;
    const k = rgbKey(color.data[i], color.data[i + 1], color.data[i + 2]);
    if (P.base.has(k) || P.props.has(k)) continue;
    offN++;
    if (!off.has(k)) off.set(k, where(json, color.w, i / 4));
  }
  if (offN) errs.push(`palette_purity: 팔레트 밖 픽셀 ${offN}개 — ${[...off].slice(0, 6).map(([k, w]) => `${keyHex(k)} (${w})`).join(", ")}${off.size > 6 ? ` 외 ${off.size - 6}색` : ""}`);

  // size
  if (Array.isArray(m.frameSize) && m.frameSize[1] > MAX_FRAME_H) errs.push(`size: 프레임 높이 ${m.frameSize[1]}px > ${MAX_FRAME_H}`);
  if (color.w * color.h > MAX_SHEET_PX) errs.push(`size: 시트 ${color.w}x${color.h} = ${color.w * color.h}px > ${MAX_SHEET_PX}`);

  checkFps(state, m, CALM.has(state) ? "calm" : BIG.has(state) ? "big" : null, errs);

  // pivot: 발 위치
  if (Array.isArray(m.pivot) && Array.isArray(m.frameSize) && json.frames?.length) {
    const fi = Number.isInteger(m.feet_frame) ? m.feet_frame : 0;
    const feet = footOf(color, json.frames[fi]?.frame, P.base);
    if (!feet) return errs.push(`pivot: 프레임 ${fi}에 몸(base_palette 색) 픽셀이 없다`);
    const dy = feet.y - m.pivot[1], cx = feet.cx - m.pivot[0];
    if (Math.abs(cx) > 1) errs.push(`pivot: 프레임 ${fi} 발바닥 가운데가 pivot x에서 ${cx.toFixed(1)}px 떨어져 있다(±1 허용)`);
    if (Math.abs(dy) > 1) errs.push(`pivot: 프레임 ${fi} 발바닥 줄이 pivot y에서 ${dy}px 떨어져 있다(±1 허용)`);
    if (state === "idle") idleFeet.set(name, dy);
    else {
      const ref = idleFeetOf(name);
      if (ref === undefined) errs.push(`pivot: 기준 ${name}/idle 시트가 없어 발 위치를 비교할 수 없다`);
      else if (Math.abs(dy - ref) > 1) errs.push(`pivot: 프레임 ${fi} 발 위치(pivot 기준 y ${dy})가 기준 Idle(${ref})과 1px보다 많이 다르다`);
    }
  }
}

function idleFeetOf(name) {
  if (idleFeet.has(name)) return idleFeet.get(name);
  const dir = join(PETS, name);
  if (!existsSync(join(dir, "idle.png")) || !existsSync(join(dir, "idle.json"))) return undefined;
  const json = JSON.parse(readFileSync(join(dir, "idle.json"), "utf8")), m = json.meta.pixelfx;
  const feet = footOf(readPNG(join(dir, "idle.png")), json.frames[0].frame, pet(name).base);
  idleFeet.set(name, feet ? feet.y - m.pivot[1] : undefined);
  return idleFeet.get(name);
}

/** 프레임 안에서 몸(base 색, A > 0)의 가장 아래 줄 y(프레임 기준)와 그 줄의 몸 가운데 x. */
function footOf(img, f, base) {
  if (!f) return null;
  for (let y = f.h - 1; y >= 0; y--) {
    let x0 = Infinity, x1 = -Infinity;
    for (let x = 0; x < f.w; x++) {
      const i = ((f.y + y) * img.w + f.x + x) * 4;
      if (img.data[i + 3] && base.has(rgbKey(img.data[i], img.data[i + 1], img.data[i + 2]))) (x0 = Math.min(x0, x)), (x1 = Math.max(x1, x));
    }
    if (x1 >= 0) return { y, cx: (x0 + x1 + 1) / 2 - 0.5 };
  }
  return null;
}

/** 시트 픽셀 번호 → "프레임 n x,y"(pivot 기준이 아니라 프레임 기준). */
function where(json, W, p) {
  const x = p % W, y = Math.floor(p / W);
  const i = json.frames.findIndex(({ frame: f }) => x >= f.x && x < f.x + f.w && y >= f.y && y < f.y + f.h);
  return i < 0 ? `시트 ${x},${y}` : `프레임 ${i} ${x - json.frames[i].frame.x},${y - json.frames[i].frame.y}`;
}

// ---------------------------------------------------------------- 공용 이펙트와 공통 규칙

function checkEffect({ name }, errs) {
  const png = join(EFFECTS, `${name}.png`), js = join(EFFECTS, `${name}.json`);
  const missing = [png, js].filter((f) => !existsSync(f)).map((f) => f.split("/").pop());
  if (missing.length) return errs.push(`files: 없다 — ${missing.join(", ")}`);
  const json = JSON.parse(readFileSync(js, "utf8")), m = json.meta?.pixelfx ?? {}, img = readPNG(png);
  checkMeta(m, errs, false);
  if (json.meta?.size && (json.meta.size.w !== img.w || json.meta.size.h !== img.h)) errs.push(`layers: 시트 ${img.w}x${img.h}가 JSON meta.size와 다르다`);
  if (Array.isArray(m.frameSize) && m.frameSize[1] > MAX_FRAME_H) errs.push(`size: 프레임 높이 ${m.frameSize[1]}px > ${MAX_FRAME_H}`);
  checkFps(name, m, CALM_EFFECTS.has(name) ? "calm" : "big", errs);
}

function checkMeta(m, errs, isPet) {
  for (const k of ["fps", "frames", "frameSize", "pivot", "loop"]) if (m[k] === undefined) errs.push(`meta: meta.pixelfx.${k}가 없다`);
  if (isPet && !(Array.isArray(m.anchors?.head) && m.anchors.head.length === 2)) errs.push("meta: meta.pixelfx.anchors.head가 없다");
}

function checkFps(name, m, kind, errs) {
  if (typeof m.fps !== "number") return;
  if (kind === "calm" && m.fps > 12) errs.push(`fps: ${name}은 차분한 반복이라 12fps 이하여야 한다(${m.fps})`);
  if (kind === "big" && (m.fps < 24 || m.fps > 30)) errs.push(`fps: ${name}은 큰 동작·이펙트라 24–30fps여야 한다(${m.fps})`);
}
