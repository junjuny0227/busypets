import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test } from 'vitest';
import { CHECKSUM_COMMAND, ContentContext, content } from '../content';
import { CopyCommand, type CopyStatus, copyCommand } from '../sections/CopyCommand';
import { scrollState } from '../sections/ScrollingCode';

const siteCss = import.meta.glob<string>('../styles/*.css', {
  query: '?raw',
  import: 'default',
  eager: true,
});

const render = (initialStatus: CopyStatus, locale: 'en' | 'ko' = 'en') =>
  renderToStaticMarkup(
    <ContentContext.Provider value={content(locale)}>
      <CopyCommand command={CHECKSUM_COMMAND} initialStatus={initialStatus} />
    </ContentContext.Provider>,
  );

test('copying succeeds only when the clipboard accepts the command', async () => {
  const written: string[] = [];
  const ok = { writeText: async (s: string) => void written.push(s) };
  expect(await copyCommand(ok, CHECKSUM_COMMAND)).toBe('copied');
  expect(written).toEqual([CHECKSUM_COMMAND]);
  const denied = { writeText: () => Promise.reject(new DOMException('denied', 'NotAllowedError')) };
  expect(await copyCommand(denied, CHECKSUM_COMMAND)).toBe('failed');
  expect(await copyCommand(undefined, CHECKSUM_COMMAND)).toBe('failed');
});

test('idle, copied and failed states read right in the page language', () => {
  expect(render('idle')).toContain('aria-label="Copy command"');
  expect(render('copied')).toContain('<span class="visually-hidden">Copied to the clipboard.</span>');
  expect(render('failed')).toContain('Could not copy. Select the command and copy it manually.');
  expect(render('failed', 'ko')).toContain('복사하지 못했습니다.');
});

test('a scrolled command fades only the ends that hide text', () => {
  expect(scrollState(0, 300, 300).thumb.size).toBe(1);
  expect(scrollState(100, 400, 200)).toEqual({
    start: true,
    end: true,
    thumb: { offset: 0.25, size: 0.5 },
  });
});

// An undefined var(--x) silently resolves to nothing; a sprite would lose its size or frame.
const defined = (css: string) => new Set([...css.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
const used = (css: string) => new Set([...css.matchAll(/var\((--[\w-]+)(?=[,)])/g)].map((m) => m[1]));
// Set inline by the sprite components (sprites.tsx, Conflicts.tsx), not in CSS.
const INLINE = new Set(['--extra', '--trim', '--fw', '--fh', '--sw', '--sh', '--fx', '--fy', '--mx', '--my', '--x', '--y', '--w', '--h']);

test('every CSS variable the site uses is defined', () => {
  const css = Object.values(siteCss).join('\n');
  const names = defined(css);
  const missing = [...used(css)].filter((n) => !names.has(n) && !INLINE.has(n));
  expect(missing).toEqual([]);
});

test('the pixel art is scaled without smoothing, and reduced motion is honored in CSS too', () => {
  const css = Object.values(siteCss).join('\n');
  expect(css).toMatch(/\.frame img\s*\{[^}]*image-rendering:\s*pixelated;/);
  expect(css).toMatch(/prefers-reduced-motion: no-preference\)\s*\{\s*html\s*\{\s*scroll-behavior: smooth;/);
});
