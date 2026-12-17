import { expect, test } from 'vitest';
import { bestLocale, LOCALES, suggestion } from '../i18n';

// Every locale file must match en.json so no page shows a missing or raw placeholder.
const files = import.meta.glob<Record<string, unknown>>('../locales/*.json', {
  eager: true,
  import: 'default',
});
const locales = Object.fromEntries(
  Object.entries(files).map(([path, json]) => [path.match(/([\w-]+)\.json$/)![1], json]),
);

function flatten(obj: unknown, prefix = ''): [string, string][] {
  if (typeof obj === 'string') return [[prefix, obj]];
  return Object.entries(obj as Record<string, unknown>).flatMap(([k, v]) =>
    flatten(v, prefix ? `${prefix}.${k}` : k),
  );
}
const placeholders = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
const backticks = (s: string) => [...s.matchAll(/`([^`]+)`/g)].map((m) => m[1]).sort();
const en = new Map(flatten(locales.en));

test('every locale file is registered, and every registered locale has a file', () => {
  expect(Object.keys(locales).sort()).toEqual(LOCALES.map((l) => l.code).sort());
});

test('every locale has exactly the keys of en.json', () => {
  for (const [code, json] of Object.entries(locales)) {
    expect(
      flatten(json)
        .map(([k]) => k)
        .sort(),
      code,
    ).toEqual([...en.keys()].sort());
  }
});

test('placeholders match en.json', () => {
  for (const [code, json] of Object.entries(locales)) {
    for (const [key, value] of flatten(json))
      expect(placeholders(value), `${code} ${key}`).toEqual(placeholders(en.get(key)!));
  }
});

// Paths and commands in `code` are the same in every language (the README does the same),
// except where a translation names the folder in its own words.
const LOCALIZED_CODE = new Set(['install.steps.1', 'install.steps.2', 'install.updates']);

test('inline code matches en.json', () => {
  for (const [code, json] of Object.entries(locales)) {
    for (const [key, value] of flatten(json)) {
      if (LOCALIZED_CODE.has(key)) continue;
      expect(backticks(value), `${code} ${key}`).toEqual(backticks(en.get(key)!));
    }
  }
});

test('no empty strings', () => {
  for (const [code, json] of Object.entries(locales)) {
    for (const [key, value] of flatten(json)) expect(value.trim(), `${code} ${key}`).not.toBe('');
  }
});

// State names the README keeps in English in every language.
const SAME = new Set(
  ['idle', 'thinking', 'typing', 'building', 'juggling', 'conducting'].map(
    (s) => `states.items.${s}.name`,
  ),
);

test('every message is translated', () => {
  for (const [code, json] of Object.entries(locales)) {
    if (code === 'en') continue;
    const same = flatten(json).filter(([key, value]) => en.get(key) === value && !SAME.has(key));
    expect(
      same.map(([key]) => key),
      code,
    ).toEqual([]);
  }
});

test('bestLocale picks the first supported browser language', () => {
  expect(bestLocale(['ko-KR', 'en'])).toBe('ko');
  expect(bestLocale(['ja'])).toBe('ja');
  expect(bestLocale(['zh-CN'])).toBe('zh-Hans');
  expect(bestLocale(['zh'])).toBe('zh-Hans');
  expect(bestLocale(['zh-TW'])).toBe('en');
  expect(bestLocale(['en-GB', 'ko'])).toBe('en');
  expect(bestLocale(['fr', 'de'])).toBe('en');
  expect(bestLocale([])).toBe('en');
});

test('only the English page suggests, once, and only another language', () => {
  expect(suggestion('en', null, ['ko-KR'])).toBe('ko');
  expect(suggestion('en', null, ['en-US', 'ko'])).toBeNull();
  expect(suggestion('en', 'en', ['ko-KR'])).toBeNull();
  expect(suggestion('ko', null, ['ja'])).toBeNull();
});
