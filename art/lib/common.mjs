// art/ 스크립트(bake, review, validate)가 같이 쓰는 것: 경로, 목록(toml) 읽기, PNG 읽기, 층 합성.
// Node 내장 모듈만 쓴다. pixelfx 모듈은 art/.pixelfx에서 그때 불러온다(lib()).
import { readFileSync, existsSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { inflateSync } from "node:zlib";

export const REPO = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
export const ART = join(REPO, "art");
export const PFX = join(ART, ".pixelfx");
export const ASSETS = join(REPO, "assets");
export const PETS = join(ASSETS, "pets");
export const EFFECTS = join(ASSETS, "effects");
export const N_PALETTES = 8;

/** pixelfx의 fxlib.mjs와 png.mjs. art/fetch-pixelfx.sh를 먼저 돌려야 한다. */
export async function lib() {
  if (!existsSync(join(PFX, "tools/lib/fxlib.mjs"))) {
    console.error("art/.pixelfx가 없다. 먼저 `sh art/fetch-pixelfx.sh`를 실행한다.");
    process.exit(2);
  }
  const fx = await import(pathToFileURL(join(PFX, "tools/lib/fxlib.mjs")).href);
  const png = await import(pathToFileURL(join(PFX, "tools/lib/png.mjs")).href);
  return { ...fx, encodePNG: png.encodePNG };
}

// ---------------------------------------------------------------- 목록

/** id 풀이: "<pet>/<state>"는 펫 상태, "<name>"은 공용 이펙트. */
export function parseId(id) {
  const parts = id.split("/");
  if (parts.length === 2 && parts[0] && parts[1]) return { kind: "pet", pet: parts[0], state: parts[1], id };
  if (parts.length === 1 && parts[0]) return { kind: "effect", name: parts[0], id };
  throw new Error(`id는 <pet>/<state> 또는 <effect>여야 한다: ${id}`);
}

/** 펫 목록: assets/pets/<pet>/pet.toml이 있는 폴더. */
export function petIds() {
  if (!existsSync(PETS)) return [];
  return readdirSync(PETS).filter((p) => existsSync(join(PETS, p, "pet.toml"))).sort();
}

export const readPet = (pet) => parseToml(readFileSync(join(PETS, pet, "pet.toml"), "utf8"));
export const readEffects = () => parseToml(readFileSync(join(EFFECTS, "effects.toml"), "utf8"));

/** 전체 시트 id 목록(pet.toml [states]의 시트 이름, effects.toml의 sheet). 중복 없이. */
export function allSheetIds() {
  const ids = [];
  for (const pet of petIds()) for (const sheet of new Set(Object.values(readPet(pet).states ?? {}))) ids.push(`${pet}/${sheet}`);
  if (existsSync(join(EFFECTS, "effects.toml"))) for (const e of Object.values(readEffects().effects ?? {})) ids.push(e.sheet);
  return [...new Set(ids)];
}

/**
 * 이 저장소의 pet.toml·effects.toml을 읽을 만큼의 TOML 부분 집합:
 * 주석, [표], [표.이름], key = 값(문자열, 정수·실수, 불리언, 여러 줄 배열, 인라인 표). 키는 bare(-, _ 포함) 또는 "따옴표".
 */
export function parseToml(src) {
  let i = 0;
  const root = {};
  let cur = root;
  const err = (m) => {
    const line = src.slice(0, i).split("\n").length;
    throw new Error(`toml ${line}행: ${m}`);
  };
  const ws = (nl) => {
    for (;;) {
      const c = src[i];
      if (c === " " || c === "\t" || c === "\r" || (nl && c === "\n")) i++;
      else if (c === "#") while (i < src.length && src[i] !== "\n") i++;
      else break;
    }
  };
  const key = () => {
    ws(false);
    if (src[i] === '"') return str();
    const m = /^[A-Za-z0-9_-]+/.exec(src.slice(i));
    if (!m) err("키가 없다");
    i += m[0].length;
    return m[0];
  };
  const keyPath = () => {
    const ks = [key()];
    for (ws(false); src[i] === "."; ws(false)) (i++, ks.push(key()));
    return ks;
  };
  const str = () => {
    i++;
    let s = "";
    while (src[i] !== '"') {
      if (i >= src.length || src[i] === "\n") err("문자열이 닫히지 않았다");
      if (src[i] === "\\") {
        const e = src[++i];
        s += { n: "\n", t: "\t", '"': '"', "\\": "\\" }[e] ?? err(`모르는 escape \\${e}`);
        i++;
      } else s += src[i++];
    }
    i++;
    return s;
  };
  const value = () => {
    ws(false);
    const c = src[i];
    if (c === '"') return str();
    if (c === "[") {
      i++;
      const arr = [];
      for (;;) {
        ws(true);
        if (src[i] === "]") return (i++, arr);
        arr.push(value());
        ws(true);
        if (src[i] === ",") i++;
        else if (src[i] !== "]") err("배열에 , 나 ] 가 없다");
      }
    }
    if (c === "{") {
      i++;
      const obj = {};
      ws(false);
      if (src[i] === "}") return (i++, obj);
      for (;;) {
        const ks = keyPath();
        ws(false);
        if (src[i++] !== "=") err("= 가 없다");
        setPath(obj, ks, value());
        ws(false);
        if (src[i] === ",") i++;
        else if (src[i] === "}") return (i++, obj);
        else err("인라인 표에 , 나 } 가 없다");
      }
    }
    const m = /^(true|false|[+-]?[0-9][0-9_]*(\.[0-9]+)?([eE][+-]?[0-9]+)?)/.exec(src.slice(i));
    if (!m) err("값을 읽을 수 없다");
    i += m[0].length;
    return m[1] === "true" ? true : m[1] === "false" ? false : Number(m[0].replace(/_/g, ""));
  };
  const setPath = (obj, ks, v) => {
    let o = obj;
    for (const k of ks.slice(0, -1)) o = o[k] ??= {};
    const last = ks[ks.length - 1];
    if (last in o) err(`키가 두 번 나온다: ${ks.join(".")}`);
    o[last] = v;
  };
  for (;;) {
    ws(true);
    if (i >= src.length) return root;
    if (src[i] === "[") {
      i++;
      const ks = keyPath();
      ws(false);
      if (src[i++] !== "]") err("] 가 없다");
      cur = root;
      for (const k of ks) cur = cur[k] ??= {};
    } else {
      const ks = keyPath();
      ws(false);
      if (src[i++] !== "=") err("= 가 없다");
      setPath(cur, ks, value());
    }
    ws(false);
    if (i < src.length && src[i] !== "\n") err("줄 끝에 남은 글자가 있다");
  }
}

// ---------------------------------------------------------------- PNG

/** 8비트 RGBA·비인터레이스 PNG(pixelfx encodePNG가 쓰는 형식)를 읽는다. { w, h, data: Uint8Array(w*h*4) } */
export function decodePNG(buf) {
  if (buf.readUInt32BE(0) !== 0x89504e47) throw new Error("PNG가 아니다");
  let p = 8, w, h;
  const idat = [];
  while (p < buf.length) {
    const len = buf.readUInt32BE(p), type = buf.toString("ascii", p + 4, p + 8), d = buf.subarray(p + 8, p + 8 + len);
    if (type === "IHDR") {
      w = d.readUInt32BE(0);
      h = d.readUInt32BE(4);
      if (d[8] !== 8 || d[9] !== 6 || d[12] !== 0) throw new Error(`8비트 RGBA 비인터레이스만 읽는다(depth ${d[8]}, type ${d[9]}, interlace ${d[12]})`);
    } else if (type === "IDAT") idat.push(d);
    else if (type === "IEND") break;
    p += 12 + len;
  }
  const raw = inflateSync(Buffer.concat(idat)), stride = w * 4, out = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)], src = y * (stride + 1) + 1, dst = y * stride;
    for (let x = 0; x < stride; x++) {
      const a = x >= 4 ? out[dst + x - 4] : 0, b = y > 0 ? out[dst - stride + x] : 0, c = x >= 4 && y > 0 ? out[dst - stride + x - 4] : 0;
      let v = raw[src + x];
      if (f === 1) v += a;
      else if (f === 2) v += b;
      else if (f === 3) v += (a + b) >> 1;
      else if (f === 4) {
        const pp = a + b - c, pa = Math.abs(pp - a), pb = Math.abs(pp - b), pc = Math.abs(pp - c);
        v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      } else if (f !== 0) throw new Error(`모르는 PNG filter ${f}`);
      out[dst + x] = v & 255;
    }
  }
  return { w, h, data: out };
}
export const readPNG = (file) => decodePNG(readFileSync(file));

// ---------------------------------------------------------------- 색과 층

export const hexRGB = (h) => {
  const m = /^#([0-9a-fA-F]{6})$/.exec(h);
  if (!m) throw new Error(`색은 #rrggbb여야 한다: ${h}`);
  const v = parseInt(m[1], 16);
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
};
export const rgbKey = (r, g, b) => (r << 16) | (g << 8) | b;
export const hexKey = (h) => rgbKey(...hexRGB(h));
export const keyHex = (k) => "#" + k.toString(16).padStart(6, "0");

/**
 * 앱이 하는 펫 합성(스펙 6.5, 계획 3 Global Constraints "에이전트 색 층"):
 * 1) color 층(straight RGBA)에서 기준 팔레트 색과 정확히 같은 RGB를 에이전트 팔레트의 같은 단계로 바꾼다.
 * 2) glow 층(A가 255인 픽셀의 RGB = 더하는 빛)과 pixelfx src/core/fx.js `composite`(bg = null, lightK = 1, MIT)와
 *    같은 식으로 합성한다(straight RGBA, 0–255 정수로 반올림).
 * 3) premultiplied로 바꾼다(pixelfx tools/lib/fxlib.mjs `spriteSheet`가 rgb*a로 얹는 것과 같은 반올림).
 * 결과는 pixelfx가 그 팔레트로 직접 구운 `--sheet` 시트와 바이트 단위로 같아야 한다(계획 3 Task 1 Step 2).
 * 반환: premultiplied RGBA(Uint8ClampedArray, color와 같은 크기).
 */
export function compositeLayers(color, glow, base, palette) {
  const map = new Map(base.map((h, i) => [hexKey(h), hexRGB(palette[i])]));
  const n = color.length / 4, out = new Uint8ClampedArray(color.length), px = new Uint8ClampedArray(4);
  for (let i = 0; i < n; i++) {
    const j = i * 4;
    let r = color[j], g = color[j + 1], b = color[j + 2], a = color[j + 3];
    if (a) {
      const to = map.get(rgbKey(r, g, b));
      if (to) [r, g, b] = to;
    }
    // pixelfx composite(bg = null): 불투명은 빛을 더하고, 투명 위에서는 premultiply해서 빛을 더한 뒤 새 알파로 나눈다
    if (glow && glow[j + 3]) {
      const lr = glow[j], lg = glow[j + 1], lb = glow[j + 2];
      if (lr | lg | lb) {
        if (a < 255) {
          const pa = a / 255, pr = r * pa + lr, pg = g * pa + lg, pb = b * pa + lb;
          const na = Math.min(1, Math.max(pa, Math.max(lr, lg, lb) / 255));
          if (na > 0) (r = Math.min(255, pr / na)), (g = Math.min(255, pg / na)), (b = Math.min(255, pb / na)), (a = na * 255);
        } else (r = Math.min(255, r + lr)), (g = Math.min(255, g + lg)), (b = Math.min(255, b + lb));
      }
    }
    // composite가 Uint8ClampedArray에 쓰며 한 번 반올림하고, spriteSheet가 rgb*a를 다시 Uint8ClampedArray에 쓴다
    px[0] = r; px[1] = g; px[2] = b; px[3] = a;
    const k = px[3] / 255;
    out[j] = px[0] * k; out[j + 1] = px[1] * k; out[j + 2] = px[2] * k; out[j + 3] = px[3];
  }
  return out;
}

/** premultiplied RGBA를 불투명 배경 위에 얹는다(dst는 불투명 RGBA, 제자리). 위치 (x, y), flip이면 좌우를 뒤집어 얹는다. */
export function overPremul(dst, dw, dh, src, sw, sh, x, y, { flip = false, sx = 0, sy = 0, cw = sw, ch = sh } = {}) {
  for (let yy = 0; yy < ch; yy++) {
    const ty = y + yy;
    if (ty < 0 || ty >= dh) continue;
    for (let xx = 0; xx < cw; xx++) {
      const tx = x + xx;
      if (tx < 0 || tx >= dw) continue;
      const s = ((sy + yy) * sw + sx + (flip ? cw - 1 - xx : xx)) * 4, a = src[s + 3];
      if (!a) continue;
      const d = (ty * dw + tx) * 4, k = 1 - a / 255;
      dst[d] = Math.min(255, src[s] + dst[d] * k);
      dst[d + 1] = Math.min(255, src[s + 1] + dst[d + 1] * k);
      dst[d + 2] = Math.min(255, src[s + 2] + dst[d + 2] * k);
      dst[d + 3] = 255;
    }
  }
}
