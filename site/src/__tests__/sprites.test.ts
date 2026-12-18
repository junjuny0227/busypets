import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { effects, sheets, version } from 'virtual:busypets';
import { expect, test } from 'vitest';
import { compositeLayers, decodePNG, readPet } from '../../../art/lib/common.mjs';
import {
  appVersion,
  bakePet,
  encodePNG,
  iconAt,
  pixelText,
  sheetMeta,
  unpremultiply,
} from '../../vite-plugins/busypets-assets';
import {
  bakedPetSheets,
  CONFLICTS,
  EFFECT_SHEETS,
  HERO,
  PET_SHEETS,
  STATE_CARDS,
  STATE_KEYS,
} from '../scenes';
import { frameAt, START_MS, stepAt } from '../sprites';

const REPO = join(__dirname, '../../..');

test('the version comes from the Cargo workspace', () => {
  const cargo = readFileSync(join(REPO, 'Cargo.toml'), 'utf8');
  expect(cargo).toContain(`[workspace.package]\nversion = "${version}"`);
  expect(appVersion()).toBe(version);
});

test('every sheet the page uses is a state of the slime pack, and every effect exists', () => {
  const pet = readPet('slime') as { states: Record<string, string> };
  for (const s of PET_SHEETS) expect(Object.keys(pet.states), s).toContain(s);
  for (const s of EFFECT_SHEETS) expect(effects[s].frames.length, s).toBeGreaterThan(0);
  for (const s of PET_SHEETS) expect(sheets[s].frames.length, s).toBeGreaterThan(0);
});

test('every state card, hero step and conflict uses a known sheet, and the build bakes it', () => {
  const baked = new Set(bakedPetSheets().map((b) => `${b.sheet}.p${b.palette}`));
  expect(Object.keys(STATE_CARDS).sort()).toEqual([...STATE_KEYS].sort());
  for (const pet of HERO) for (const s of pet.steps) expect(baked).toContain(`${s.sheet}.p${pet.palette}`);
  for (const c of CONFLICTS) expect(baked).toContain(`${c.sheet}.p1`);
  // Agent colors are pet.toml's 0–7.
  for (const b of bakedPetSheets()) expect(b.palette).toBeLessThan(8);
});

test('frame data matches the Aseprite JSON', () => {
  const meta = sheetMeta(join(REPO, 'assets/pets/slime/typing.json'));
  expect(meta).toMatchObject({ fw: 96, fh: 80, pivot: [48, 72], loop: true });
  expect(sheets.typing).toEqual(meta);
});

test('loops wrap; one-shots hold their last frame, then replay', () => {
  const loop = { fw: 1, fh: 1, w: 2, h: 1, pivot: [0, 0] as [number, number], loop: true, frames: [[0, 0, 100], [1, 0, 100]] as [number, number, number][] };
  expect(frameAt(loop, 0)).toEqual([0, 0]);
  expect(frameAt(loop, 150)).toEqual([1, 0]);
  expect(frameAt(loop, 250)).toEqual([0, 0]);
  const once = { ...loop, loop: false };
  expect(frameAt(once, 250)).toEqual([1, 0]); // resting on the last frame
  expect(frameAt(once, 200 + 700 + 10)).toEqual([0, 0]); // replaying
});

test('a playlist steps through its states and wraps', () => {
  const steps = HERO[0].steps;
  const total = steps.reduce((s, x) => s + x.ms, 0);
  expect(stepAt(steps, 0).step).toBe(steps[0]);
  expect(stepAt(steps, steps[0].ms + 1).step).toBe(steps[1]);
  expect(stepAt(steps, total + 5)).toEqual({ step: steps[0], elapsed: 5 });
  expect(START_MS).toBeLessThan(steps[0].ms);
});

test('PNG encoding round-trips through the art decoder', () => {
  const px = new Uint8Array([255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 0, 0, 1, 2, 3, 4]);
  const png = decodePNG(encodePNG(2, 2, px));
  expect(png.w).toBe(2);
  expect([...png.data]).toEqual([...px]);
});

test('un-premultiplying restores straight colors', () => {
  expect([...unpremultiply(new Uint8Array([64, 32, 0, 128, 0, 0, 0, 0]))]).toEqual([
    128, 64, 0, 128, 0, 0, 0, 0,
  ]);
});

test('a baked sheet is the app composite of its color and glow layers in that agent color', () => {
  const pet = readPet('slime') as { base_palette: string[]; agent_palettes: string[][] };
  const color = decodePNG(readFileSync(join(REPO, 'assets/pets/slime/idle.png')));
  const glow = decodePNG(readFileSync(join(REPO, 'assets/pets/slime/idle.glow.p3.png')));
  const expected = compositeLayers(color.data, glow.data, pet.base_palette, pet.agent_palettes[3]);
  const baked = bakePet('idle', 3);
  expect(baked.w).toBe(color.w);
  expect(Buffer.from(baked.px).equals(Buffer.from(expected))).toBe(true);
  // The recoloring step alone (before the glow lights the body): orange in, green out.
  const recolored = unpremultiply(compositeLayers(color.data, null, pet.base_palette, pet.agent_palettes[3]));
  const opaque = new Set<string>();
  for (let i = 0; i < recolored.length; i += 4)
    if (recolored[i + 3] === 255)
      opaque.add(`#${[0, 1, 2].map((k) => recolored[i + k].toString(16).padStart(2, '0')).join('')}`);
  expect(pet.agent_palettes[3].some((c) => opaque.has(c))).toBe(true);
  expect(pet.base_palette.some((c) => opaque.has(c))).toBe(false);
});

test('icons are sampled from the 64-pixel grid of the app icon', () => {
  const icon = decodePNG(iconAt(1));
  expect([icon.w, icon.h]).toEqual([64, 64]);
  expect(decodePNG(iconAt(4)).w).toBe(256);
});

test('the Chinese page keeps Han text out of the pixel font; others get their own script', () => {
  expect(pixelText('zh-Hans')).not.toMatch(/[\u4e00-\u9fff]/);
  expect(pixelText('zh-Hans')).toContain('b');
  expect(pixelText('ko')).toContain('설');
  expect(pixelText('ja')).toContain('イ');
  expect(pixelText('en')).not.toMatch(/[가-힣]/);
});
