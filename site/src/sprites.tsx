// Plays the slime sheets the build baked (vite-plugins/busypets-assets.ts): one <img> per sheet inside a box the
// size of one frame, moved to the current frame with a transform. One shared clock drives every
// visible sprite; it stops for prefers-reduced-motion, the pause button, hidden tabs and sprites
// scrolled out of view. Without JavaScript each sprite shows its first frame.
import { type CSSProperties, useEffect, useRef, useSyncExternalStore } from 'react';
import { effects, type SheetMeta, sheets } from 'virtual:busypets';
import { BASE } from './i18n';
import {
  type EffectSheet,
  MINI_FIRST_PX,
  MINI_GAP_PX,
  type PetSheet,
  type StateKey,
  type Step,
} from './scenes';

/** Clock time every page starts at: one-shot sheets (Done) are mid-sparkle in a still page. */
export const START_MS = 400;
/** Pause after a one-shot sheet before it plays again. */
const REST_MS = 700;
/** Half the conductor's body width, and the width of a mini's body (sheet pixels, measured). */
const MINI_BODY_PX = 26;
/** How long before a playlist step its sheet starts loading. */
const PRELOAD_MS = 1500;

export const petUrl = (sheet: PetSheet, palette: number) => `${BASE}sprites/${sheet}.p${palette}.png`;
export const effectUrl = (sheet: EffectSheet) => `${BASE}sprites/fx/${sheet}.png`;

/** Frame shown `t` ms after the sheet started. Loops wrap; one-shots rest on their last frame, then replay. */
export function frameAt(meta: SheetMeta, t: number): [number, number] {
  const total = meta.frames.reduce((s, f) => s + f[2], 0);
  let tt = meta.loop ? t % total : t % (total + REST_MS);
  for (const [x, y, d] of meta.frames) {
    if (tt < d) return [x, y];
    tt -= d;
  }
  const last = meta.frames[meta.frames.length - 1];
  return [last[0], last[1]];
}

/** The playlist step at time `t`, and how long it has been playing. */
export function stepAt(steps: Step[], t: number): { step: Step; elapsed: number } {
  const total = steps.reduce((s, x) => s + x.ms, 0);
  let tt = t % total;
  for (const step of steps) {
    if (tt < step.ms) return { step, elapsed: tt };
    tt -= step.ms;
  }
  return { step: steps[0], elapsed: 0 };
}

// ------------------------------------------------------------------ clock

type Listener = (t: number) => void;
const listeners = new Set<Listener>();
const motion = { reduced: false, chosen: null as boolean | null };
const motionListeners = new Set<() => void>();
let now = START_MS;
let last = 0;
let raf = 0;

export const isPlaying = () => motion.chosen ?? !motion.reduced;
const notifyMotion = () => {
  for (const l of motionListeners) l();
  kick();
};

function tick(ts: number) {
  // Clamp: a backgrounded tab or a long frame does not jump the scene ahead.
  now += Math.min(100, last ? ts - last : 0);
  last = ts;
  for (const l of listeners) l(now);
  raf = listeners.size && isPlaying() ? requestAnimationFrame(tick) : 0;
  if (!raf) last = 0;
}
function kick() {
  if (!raf && listeners.size && isPlaying() && typeof requestAnimationFrame !== 'undefined')
    raf = requestAnimationFrame(tick);
}

if (typeof window !== 'undefined' && window.matchMedia) {
  const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
  motion.reduced = mq.matches;
  mq.addEventListener?.('change', (e) => {
    motion.reduced = e.matches;
    notifyMotion();
  });
}

/** Play/pause state and the toggle for the pause button. */
export function useMotion(): { playing: boolean; toggle: () => void } {
  const playing = useSyncExternalStore(
    (cb) => {
      motionListeners.add(cb);
      return () => motionListeners.delete(cb);
    },
    isPlaying,
    () => true,
  );
  return {
    playing,
    toggle: () => {
      motion.chosen = !isPlaying();
      notifyMotion();
    },
  };
}

/** Calls `draw(t)` on every frame while `ref` is on screen (and once when it comes into view). */
function useClock(ref: React.RefObject<HTMLElement | null>, draw: Listener) {
  const drawRef = useRef(draw);
  drawRef.current = draw;
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const listener: Listener = (t) => drawRef.current(t);
    const show = (visible: boolean) => {
      if (visible) {
        listeners.add(listener);
        listener(now);
        kick();
      } else listeners.delete(listener);
    };
    if (typeof IntersectionObserver === 'undefined') {
      show(true);
      return () => show(false);
    }
    const io = new IntersectionObserver((entries) => show(entries.some((e) => e.isIntersecting)), {
      rootMargin: '200px',
    });
    io.observe(el);
    return () => {
      io.disconnect();
      show(false);
    };
  }, [ref]);
}

// ------------------------------------------------------------------ sprites

const vars = (o: Record<string, number>) =>
  Object.fromEntries(Object.entries(o).map(([k, v]) => [`--${k}`, v])) as CSSProperties;

function sheetVars(meta: SheetMeta, t: number) {
  const [fx, fy] = frameAt(meta, t);
  return { sw: meta.w, sh: meta.h, fx, fy };
}

function setVars(el: HTMLElement | null, o: Record<string, number>) {
  if (el) for (const [k, v] of Object.entries(o)) el.style.setProperty(`--${k}`, String(v));
}

/**
 * A pet playing a list of states in one agent color. `names` labels the state under the pet
 * (decorative: the surrounding text or the stage label says what is going on).
 */
export function Pet({
  steps,
  palette,
  flip = false,
  eager = false,
  names,
}: {
  steps: Step[];
  palette: number;
  flip?: boolean;
  eager?: boolean;
  names?: Record<StateKey, string>;
}) {
  const root = useRef<HTMLSpanElement>(null);
  const img = useRef<HTMLImageElement>(null);
  const caption = useRef<HTMLSpanElement>(null);
  const miniImgs = useRef<(HTMLImageElement | null)[]>([]);
  const maxMinis = Math.max(0, ...steps.map((s) => s.minis ?? 0));
  const shown = useRef<PetSheet | null>(null);
  const fetched = useRef(new Set<PetSheet>([stepAt(steps, START_MS).step.sheet]));

  const first = stepAt(steps, START_MS);
  const meta = sheets[first.step.sheet];
  const mini = sheets.mini;
  const dir = flip ? -1 : 1;

  useClock(
    root,
    (t) => {
      const { step, elapsed } = stepAt(steps, t);
      const m = sheets[step.sheet];
      // Fetch the next sheet shortly before it plays, not all at once.
      if (step.ms - elapsed < PRELOAD_MS) {
        const next = steps[(steps.indexOf(step) + 1) % steps.length].sheet;
        if (!fetched.current.has(next)) {
          fetched.current.add(next);
          new Image().src = petUrl(next, palette);
        }
      }
      if (img.current && shown.current !== step.sheet) {
        img.current.src = petUrl(step.sheet, palette);
        shown.current = step.sheet;
      }
      const label = names?.[step.state];
      if (caption.current && label && caption.current.textContent !== label)
        caption.current.textContent = label;
      setVars(img.current, sheetVars(m, elapsed));
      miniImgs.current.forEach((el, i) => {
        if (!el) return;
        el.hidden = i >= (step.minis ?? 0);
        setVars(el, sheetVars(mini, elapsed));
      });
    },
  );

  return (
    <span
      className={`pet${flip ? ' flip' : ''}`}
      ref={root}
      style={vars({
        fw: meta.fw,
        fh: meta.fh,
        // With minis, lay out by what is drawn: from the conductor's left side to the last
        // mini's right side (bodies are about 24 px wide), so a centered row keeps them all in view.
        trim: maxMinis ? meta.pivot[0] - MINI_BODY_PX : 0,
        extra: maxMinis
          ? meta.pivot[0] + MINI_FIRST_PX + MINI_GAP_PX * (maxMinis - 1) + MINI_BODY_PX / 2 - meta.fw
          : 0,
      })}
    >
      <span className="frame">
        <img
          ref={(el) => {
            img.current = el;
            if (el && !shown.current) shown.current = first.step.sheet;
          }}
          src={petUrl(first.step.sheet, palette)}
          alt=""
          width={meta.w}
          height={meta.h}
          loading={eager ? 'eager' : 'lazy'}
          decoding="async"
          draggable={false}
          style={vars(sheetVars(meta, first.elapsed))}
        />
      </span>
      {Array.from({ length: maxMinis }, (_, i) => (
        <span
          // biome-ignore lint/suspicious/noArrayIndexKey: minis are a fixed row.
          key={i}
          className="frame mini"
          style={vars({
            fw: mini.fw,
            fh: mini.fh,
            mx: meta.pivot[0] + dir * (MINI_FIRST_PX + MINI_GAP_PX * i) - mini.pivot[0],
            my: meta.pivot[1] - mini.pivot[1],
          })}
        >
          <img
            ref={(el) => {
              miniImgs.current[i] = el;
            }}
            src={petUrl('mini', palette)}
            alt=""
            width={mini.w}
            height={mini.h}
            loading="lazy"
            decoding="async"
            draggable={false}
            hidden={i >= (first.step.minis ?? 0)}
            style={vars(sheetVars(mini, first.elapsed))}
          />
        </span>
      ))}
      {names && (
        <span className="pet-state" ref={caption} aria-hidden="true">
          {names[first.step.state]}
        </span>
      )}
    </span>
  );
}

/** An effect sheet (between two pets in a conflict), looping. Positioned by the caller. */
export function Effect({ sheet, style }: { sheet: EffectSheet; style?: CSSProperties }) {
  const root = useRef<HTMLSpanElement>(null);
  const img = useRef<HTMLImageElement>(null);
  const meta = effects[sheet];
  useClock(root, (t) => setVars(img.current, sheetVars(meta, t)));
  return (
    <span className="frame effect" ref={root} style={{ ...vars({ fw: meta.fw, fh: meta.fh }), ...style }}>
      <img
        ref={img}
        src={effectUrl(sheet)}
        alt=""
        width={meta.w}
        height={meta.h}
        loading="lazy"
        decoding="async"
        draggable={false}
        style={vars(sheetVars(meta, START_MS))}
      />
    </span>
  );
}
