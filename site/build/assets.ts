// Build-time assets for the site, made from the repository's own files on every build so art and
// font changes flow through without copies in site/:
//   sprites/<sheet>.p<color>.png  slime sheets from assets/pets/slime, recolored and lit the way the
//                                 app draws them (art/lib/common.mjs compositeLayers), straight alpha
//   sprites/fx/<name>.png         effect sheets from assets/effects (stored premultiplied; un-premultiplied here)
//   fonts/galmuri11-<locale>.woff2  site/fonts/Galmuri11.woff2 cut down to the characters of that page
//   fonts/OFL.txt                 the font license (assets/fonts/OFL.txt)
//   icon-64.png, icon-256.png     assets/icons/app-icon-1024.png on its 64-pixel grid (exact, nearest)
//   og.png                        1200×630 share image: the slimes in four agent colors
// The page reads sheet frame data and the app version from `virtual:busypets`.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { crc32, deflateSync } from 'node:zlib';
import subsetFont from 'subset-font';
import type { Plugin } from 'vite';
import {
  compositeLayers,
  decodePNG,
  EFFECTS,
  PETS,
  REPO,
  readPet,
} from '../../art/lib/common.mjs';
import { fontFile } from '../src/head.ts';
import { type Locale, LOCALES, messagesFor } from '../src/i18n.ts';
import { bakedPetSheets, EFFECT_SHEETS, HERO, PET_SHEETS, type PetSheet } from '../src/scenes.ts';

const SITE = join(dirname(fileURLToPath(import.meta.url)), '..');
const SLIME = join(PETS, 'slime');

// ------------------------------------------------------------------ PNG

/**
 * RGBA8 PNG with every row unfiltered. For these sheets (flat pixel runs and transparent space)
 * that packs smaller than per-row filters; the build measured both.
 */
export function encodePNG(w: number, h: number, rgba: Uint8Array | Uint8ClampedArray): Buffer {
  const stride = w * 4;
  const raw = Buffer.alloc((stride + 1) * h);
  for (let y = 0; y < h; y++)
    raw.set(rgba.subarray(y * stride, (y + 1) * stride), y * (stride + 1) + 1);
  const idat = deflateSync(raw, { level: 9 });
  const chunk = (type: string, data: Buffer) => {
    const head = Buffer.alloc(8);
    head.writeUInt32BE(data.length, 0);
    head.write(type, 4, 'ascii');
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
    return Buffer.concat([head, data, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr.set([8, 6, 0, 0, 0], 8); // 8-bit RGBA, no interlace
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', idat),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** Premultiplied RGBA → straight RGBA (browsers decode PNG as straight alpha). */
export function unpremultiply(px: Uint8Array | Uint8ClampedArray): Uint8ClampedArray {
  const out = new Uint8ClampedArray(px.length);
  for (let i = 0; i < px.length; i += 4) {
    const a = px[i + 3];
    if (!a) continue;
    out[i] = Math.round((px[i] * 255) / a);
    out[i + 1] = Math.round((px[i + 1] * 255) / a);
    out[i + 2] = Math.round((px[i + 2] * 255) / a);
    out[i + 3] = a;
  }
  return out;
}

// ------------------------------------------------------------------ sheets

/** Frame data the page needs: frame size, pivot (feet), and [x, y, duration ms] per frame. */
export interface SheetMeta {
  fw: number;
  fh: number;
  w: number;
  h: number;
  pivot: [number, number];
  loop: boolean;
  frames: [number, number, number][];
}

interface AsepriteJson {
  frames: { frame: { x: number; y: number }; duration: number }[];
  meta: {
    size: { w: number; h: number };
    pixelfx: { frameSize: [number, number]; pivot: [number, number]; loop: boolean };
  };
}

export function sheetMeta(jsonPath: string): SheetMeta {
  const j = JSON.parse(readFileSync(jsonPath, 'utf8')) as AsepriteJson;
  const { frameSize, pivot, loop } = j.meta.pixelfx;
  return {
    fw: frameSize[0],
    fh: frameSize[1],
    w: j.meta.size.w,
    h: j.meta.size.h,
    pivot,
    loop,
    frames: j.frames.map((f) => [f.frame.x, f.frame.y, f.duration]),
  };
}

interface PetToml {
  base_palette: string[];
  agent_palettes: string[][];
  states: Record<string, string>;
}

const slime = () => readPet('slime') as PetToml;
const petFile = (sheet: PetSheet) => {
  const file = slime().states[sheet];
  if (!file) throw new Error(`assets/pets/slime/pet.toml has no state ${sheet}`);
  return file;
};

/** One pet sheet in agent color n, lit by that color's glow layer, as premultiplied RGBA. */
export function bakePet(sheet: PetSheet, palette: number): { w: number; h: number; px: Uint8ClampedArray } {
  const pet = slime();
  const file = petFile(sheet);
  const color = decodePNG(readFileSync(join(SLIME, `${file}.png`)));
  const glow = decodePNG(readFileSync(join(SLIME, `${file}.glow.p${palette}.png`)));
  return {
    w: color.w,
    h: color.h,
    px: compositeLayers(color.data, glow.data, pet.base_palette, pet.agent_palettes[palette]),
  };
}

// ------------------------------------------------------------------ icons and share image

const readIcon = () => decodePNG(readFileSync(join(REPO, 'assets/icons/app-icon-1024.png')));

/** The 1024 icon is drawn on a 64×64 grid (art/icons.mjs); sample each cell, then scale by `k`. */
export function iconAt(k: number): Buffer {
  const src = readIcon();
  const cell = src.w / 64;
  const n = 64 * k;
  const out = new Uint8Array(n * n * 4);
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      const sx = Math.floor(x / k) * cell + cell / 2;
      const sy = Math.floor(y / k) * cell + cell / 2;
      const s = (sy * src.w + sx) * 4;
      out.set(src.data.subarray(s, s + 4), (y * n + x) * 4);
    }
  return encodePNG(n, n, out);
}

/** 1200×630: the hero's four pets (first frame of their first state) on the dark stage color. */
function shareImage(): Buffer {
  const K = 4;
  const W = 300;
  const H = 158; // ×4 = 1200×632, cropped to 630
  const bg = [0x1e, 0x1e, 0x1e];
  const img = new Uint8ClampedArray(W * H * 4);
  for (let i = 0; i < W * H; i++) img.set([...bg, 255], i * 4);
  const over = (src: Uint8ClampedArray, sw: number, sx: number, sy: number, cw: number, ch: number, x: number, y: number) => {
    for (let yy = 0; yy < ch; yy++)
      for (let xx = 0; xx < cw; xx++) {
        const tx = x + xx;
        const ty = y + yy;
        if (tx < 0 || ty < 0 || tx >= W || ty >= H) continue;
        const s = ((sy + yy) * sw + sx + xx) * 4;
        const a = src[s + 3];
        if (!a) continue;
        const d = (ty * W + tx) * 4;
        for (let c = 0; c < 3; c++) img[d + c] = Math.min(255, src[s + c] + img[d + c] * (1 - a / 255));
      }
  };
  const ground = 118;
  HERO.forEach((pet, i) => {
    const first = pet.steps[0];
    const meta = sheetMeta(join(SLIME, `${petFile(first.sheet)}.json`));
    const baked = bakePet(first.sheet, pet.palette);
    const [fx, fy] = meta.frames[0];
    const cx = Math.round(W / 2 + (i - 1.5) * 64);
    over(baked.px, baked.w, fx, fy, meta.fw, meta.fh, cx - meta.pivot[0], ground - meta.pivot[1]);
  });
  // A one-pixel ground line under the pets.
  for (let x = 24; x < W - 24; x++) img.set([0x3a, 0x3a, 0x3a, 255], ((ground + 2) * W + x) * 4);
  const out = new Uint8Array(1200 * 630 * 4);
  for (let y = 0; y < 630; y++)
    for (let x = 0; x < 1200; x++) {
      const s = (Math.floor(y / K) * W + Math.floor(x / K)) * 4;
      out.set(img.subarray(s, s + 4), (y * 1200 + x) * 4);
    }
  return encodePNG(1200, 630, out);
}

// ------------------------------------------------------------------ fonts

/**
 * Characters the pixel font draws on a page. Galmuri covers Latin, Hangul and Japanese but not
 * Simplified Chinese, so the Chinese page keeps Latin in pixels and lets the system font draw Han
 * text (a word must not mix pixel and smooth glyphs).
 */
export function pixelText(locale: Locale): string {
  const strings: string[] = [];
  const walk = (v: unknown) => {
    if (typeof v === 'string') strings.push(v);
    else if (v && typeof v === 'object') for (const x of Object.values(v)) walk(x);
  };
  walk(messagesFor(locale));
  let text = strings.join('');
  for (let c = 0x20; c < 0x7f; c++) text += String.fromCharCode(c);
  text += '·›…≪⌥⌘—–“”‘’';
  if (locale === 'zh-Hans') text = [...text].filter((ch) => ch.charCodeAt(0) < 0x2e80).join('');
  return [...new Set(text)].sort().join('');
}

// ------------------------------------------------------------------ plugin

export function appVersion(): string {
  const cargo = readFileSync(join(REPO, 'Cargo.toml'), 'utf8');
  const m = cargo.match(/\[workspace\.package\][^[]*?\bversion\s*=\s*"([^"]+)"/);
  if (!m) throw new Error('Cargo.toml has no [workspace.package] version');
  return m[1];
}

async function generate(): Promise<Map<string, Buffer | string>> {
  const files = new Map<string, Buffer | string>();
  for (const { sheet, palette } of bakedPetSheets()) {
    const b = bakePet(sheet, palette);
    files.set(`sprites/${sheet}.p${palette}.png`, encodePNG(b.w, b.h, unpremultiply(b.px)));
  }
  for (const name of EFFECT_SHEETS) {
    const png = decodePNG(readFileSync(join(EFFECTS, `${name}.png`)));
    files.set(`sprites/fx/${name}.png`, encodePNG(png.w, png.h, unpremultiply(png.data)));
  }
  const galmuri = readFileSync(join(SITE, 'fonts/Galmuri11.woff2'));
  for (const { code } of LOCALES)
    files.set(fontFile(code), await subsetFont(galmuri, pixelText(code), { targetFormat: 'woff2' }));
  files.set('fonts/OFL.txt', readFileSync(join(REPO, 'assets/fonts/OFL.txt'), 'utf8'));
  files.set('icon-64.png', iconAt(1));
  files.set('icon-256.png', iconAt(4));
  files.set('og.png', shareImage());
  return files;
}

function virtualModule(): string {
  const sheets = Object.fromEntries(
    PET_SHEETS.map((s) => [s, sheetMeta(join(SLIME, `${petFile(s)}.json`))]),
  );
  const effects = Object.fromEntries(
    EFFECT_SHEETS.map((s) => [s, sheetMeta(join(EFFECTS, `${s}.json`))]),
  );
  return [
    `export const version = ${JSON.stringify(appVersion())};`,
    `export const sheets = ${JSON.stringify(sheets)};`,
    `export const effects = ${JSON.stringify(effects)};`,
  ].join('\n');
}

const TYPES: Record<string, string> = {
  png: 'image/png',
  woff2: 'font/woff2',
  txt: 'text/plain; charset=utf-8',
};

export function busypetsAssets(): Plugin {
  let pending: Promise<Map<string, Buffer | string>> | null = null;
  const files = () => {
    pending ??= generate();
    return pending;
  };
  let base = '/';
  return {
    name: 'busypets-assets',
    configResolved(config) {
      base = config.base;
    },
    resolveId(id) {
      return id === 'virtual:busypets' ? '\0virtual:busypets' : undefined;
    },
    load(id) {
      if (id !== '\0virtual:busypets') return undefined;
      // Rebuild when a sheet, the pet list or the version changes.
      for (const s of PET_SHEETS) this.addWatchFile(join(SLIME, `${petFile(s)}.json`));
      this.addWatchFile(join(REPO, 'Cargo.toml'));
      return virtualModule();
    },
    configureServer(server) {
      server.middlewares.use(async (req, res, next) => {
        const path = req.url?.split('?')[0] ?? '';
        if (!path.startsWith(base)) return next();
        const file = (await files()).get(path.slice(base.length));
        if (file === undefined) return next();
        res.setHeader('Content-Type', TYPES[path.split('.').pop() ?? ''] ?? 'application/octet-stream');
        res.end(file);
      });
    },
    async generateBundle() {
      for (const [fileName, source] of await files()) this.emitFile({ type: 'asset', fileName, source });
    },
  };
}
