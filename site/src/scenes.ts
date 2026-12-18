// What the page animates: which slime sheets play in which agent color, in what order.
// The build (vite-plugins/busypets-assets.ts) reads this list to bake exactly these sheets from assets/pets/slime,
// so art changes flow into the site on the next build. Timings and gaps follow the app
// (crates/pet-render/src/stage: conflict gaps, mini positions, the effect between two pets).

/** Pet sheets the site uses (file names in assets/pets/slime without .png). */
export const PET_SHEETS = [
  'idle',
  'idle-hop',
  'thinking',
  'typing',
  'building',
  'juggling',
  'conducting',
  'mini',
  'waiting',
  'done',
  'error',
  'glare',
  'fight',
  'shocked',
] as const;
export type PetSheet = (typeof PET_SHEETS)[number];

/** Effect sheets drawn between two pets in a conflict (assets/effects). */
export const EFFECT_SHEETS = ['fight-cloud', 'lightning'] as const;
export type EffectSheet = (typeof EFFECT_SHEETS)[number];

/** The agent states the README lists, in its order (Conflict has its own section). */
export const STATE_KEYS = [
  'idle',
  'thinking',
  'typing',
  'building',
  'juggling',
  'conducting',
  'waiting',
  'done',
  'error',
] as const;
export type StateKey = (typeof STATE_KEYS)[number];

export interface Step {
  sheet: PetSheet;
  /** How long this step lasts. One-shot sheets replay inside it. */
  ms: number;
  /** State named under the pet while this step plays. */
  state: StateKey;
  /** Small slimes the conductor leads (Conducting only, at most 4 in the app). */
  minis?: number;
}

export interface HeroPet {
  /** Name tag as the app draws it: `<name> · <branch>`. Illustrative names. */
  tag: string;
  /** Agent color 0–7 (pet.toml agent_palettes). */
  palette: number;
  steps: Step[];
}

const step = (state: StateKey, ms: number, sheet: PetSheet = state, minis?: number): Step =>
  minis ? { sheet, ms, state, minis } : { sheet, ms, state };

/** Four sessions working at once along the bottom of the screen. */
export const HERO: HeroPet[] = [
  {
    tag: 'web · main',
    palette: 0,
    steps: [step('thinking', 3000), step('typing', 4000), step('building', 4000), step('done', 3000)],
  },
  {
    tag: 'web · feat/login',
    palette: 1,
    steps: [step('typing', 3500), step('waiting', 3500), step('typing', 3000), step('thinking', 4000)],
  },
  {
    tag: 'api · main',
    palette: 3,
    steps: [
      step('juggling', 4000),
      step('conducting', 5000, 'conducting', 2),
      step('thinking', 3000),
      step('done', 2000),
    ],
  },
  {
    tag: 'docs · fix/typos',
    palette: 4,
    steps: [step('building', 3000), step('error', 3000), step('thinking', 3000), step('typing', 5000)],
  },
];

/** One card per state, in the default (green) agent color. */
export const STATE_CARDS: Record<StateKey, Step[]> = {
  idle: [step('idle', 3500), step('idle', 1518, 'idle-hop')],
  thinking: [step('thinking', 6000)],
  typing: [step('typing', 6000)],
  building: [step('building', 6000)],
  juggling: [step('juggling', 6000)],
  conducting: [step('conducting', 6000, 'conducting', 3)],
  waiting: [step('waiting', 6000)],
  done: [step('done', 6000)],
  error: [step('error', 6000)],
};
export const CARD_PALETTE = 0;

export interface ConflictScene {
  level: 1 | 2 | 3;
  sheet: PetSheet;
  effect?: EffectSheet;
  /** Distance between the two pets' feet, in sheet pixels (pet-render SCENE_GAP_PX). */
  gap: number;
}

export const CONFLICTS: ConflictScene[] = [
  { level: 1, sheet: 'glare', gap: 64 },
  { level: 2, sheet: 'fight', effect: 'fight-cloud', gap: 44 },
  { level: 3, sheet: 'shocked', effect: 'lightning', gap: 56 },
];
/** Colors of the left and right pet in the conflict scenes. */
export const CONFLICT_PALETTES = [1, 4] as const;

/** First mini's distance from the conductor's feet, then the gap between minis (pet-render). */
export const MINI_FIRST_PX = 30;
export const MINI_GAP_PX = 20;

/** Every (sheet, color) pair the page shows, so the build bakes only those. */
export function bakedPetSheets(): { sheet: PetSheet; palette: number }[] {
  const seen = new Map<string, { sheet: PetSheet; palette: number }>();
  const add = (sheet: PetSheet, palette: number) => seen.set(`${sheet}.p${palette}`, { sheet, palette });
  const addSteps = (steps: Step[], palette: number) => {
    for (const s of steps) {
      add(s.sheet, palette);
      if (s.minis) add('mini', palette);
    }
  };
  for (const pet of HERO) addSteps(pet.steps, pet.palette);
  for (const steps of Object.values(STATE_CARDS)) addSteps(steps, CARD_PALETTE);
  for (const c of CONFLICTS) for (const p of CONFLICT_PALETTES) add(c.sheet, p);
  return [...seen.values()];
}
