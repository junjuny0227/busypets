import { expect, test } from 'vitest';
import { headTags, noscript } from '../head';
import { LOCALES, messagesFor } from '../i18n';

// The locale pages that Vite builds (index.html, ko/index.html, …).
const pages = import.meta.glob<string>(
  ['../../index.html', '../../*/index.html', '!../../{dist,node_modules,public,build,fonts}/**'],
  { query: '?raw', import: 'default', eager: true },
);

const SITE = 'https://junjuny0227.github.io/busypets/';

test('there is one page per locale, with its lang and the head and noscript slots', () => {
  const byLang = Object.entries(pages).map(([path, html]) => [
    path,
    html.match(/<html lang="([^"]+)"/)?.[1],
  ]);
  expect(byLang.map(([, lang]) => lang).sort()).toEqual(LOCALES.map((l) => l.code).sort());
  for (const [path, lang] of byLang) {
    expect(path, String(lang)).toBe(lang === 'en' ? '../../index.html' : `../../${lang}/index.html`);
    expect(pages[path!]).toContain('<!-- busypets:head -->');
    expect(pages[path!]).toContain('<!-- busypets:noscript -->');
  }
});

test('each page has its title, description, canonical URL, alternates and share card', () => {
  for (const { code, path } of LOCALES) {
    const head = headTags(code);
    const { meta } = messagesFor(code);
    expect(head).toContain(`<title>${meta.title}</title>`);
    expect(head).toContain(`<meta name="description" content="${meta.description}" />`);
    expect(head).toContain(`<link rel="canonical" href="https://junjuny0227.github.io${path}" />`);
    for (const other of LOCALES)
      expect(head).toContain(
        `<link rel="alternate" hreflang="${other.code}" href="https://junjuny0227.github.io${other.path}" />`,
      );
    expect(head).toContain(`<meta property="og:title" content="${meta.title}" />`);
    expect(head).toContain(`<meta property="og:image" content="${SITE}og.png" />`);
    expect(head).toContain('<meta name="twitter:card" content="summary_large_image" />');
    expect(head).toContain('<link rel="icon" type="image/png" sizes="64x64" href="/busypets/icon-64.png" />');
    expect(noscript(code)).toContain(meta.noscriptLink);
  }
});

test('each page preloads only its own font subset', () => {
  for (const { code } of LOCALES) {
    const head = headTags(code);
    expect(head).toContain(`href="/busypets/fonts/galmuri11-${code}.woff2" as="font"`);
    expect(head).toContain(`url("/busypets/fonts/galmuri11-${code}.woff2")`);
    expect(head.match(/galmuri11-/g)).toHaveLength(2);
  }
});

test('x-default points at the English page and the URLs are the published ones', () => {
  expect(headTags('ko')).toContain(`<link rel="alternate" hreflang="x-default" href="${SITE}" />`);
  expect(LOCALES.map((l) => l.path)).toEqual([
    '/busypets/',
    '/busypets/ko/',
    '/busypets/ja/',
    '/busypets/zh-Hans/',
  ]);
});

test('head text is escaped', () => {
  expect(headTags('en')).not.toMatch(/content="[^"]*<[^"]*"/);
});
