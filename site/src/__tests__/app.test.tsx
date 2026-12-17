import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test } from 'vitest';
import App from '../App';
import { DMG_URL, VERSION } from '../content';
import { LOCALES, type Locale } from '../i18n';
import { LocaleSuggestion } from '../sections/LocaleSuggestion';

const render = (locale: Locale = 'en') => renderToStaticMarkup(<App locale={locale} languages={[]} />);
const codes = LOCALES.map((l) => l.code);
const REPO = 'https://github.com/junjuny0227/busypets';

test('one h1, and every section is titled by an h2, in every language', () => {
  for (const code of codes) {
    const html = render(code);
    expect(html.match(/<h1[\s>]/g), code).toHaveLength(1);
    const sections = html.match(/<section[^>]*aria-labelledby="([^"]+)"/g) ?? [];
    expect(sections.length, code).toBe(7);
    for (const s of sections) {
      const id = s.match(/aria-labelledby="([^"]+)"/)![1];
      expect(html).toMatch(new RegExp(`<h[12] id="${id}"`));
    }
  }
});

test('every image has alt text, and the animated scenes are labelled', () => {
  for (const code of codes) {
    const html = render(code);
    const imgs = html.match(/<img[^>]*>/g) ?? [];
    expect(imgs.length).toBeGreaterThan(0);
    for (const img of imgs) expect(img).toMatch(/ alt="/);
    // The hero stage and the three conflict scenes speak through role="img" + aria-label.
    expect(html.match(/role="img" aria-label="[^"]+"/g), code).toHaveLength(4);
  }
});

test('the hero downloads the latest release and shows the built version', () => {
  for (const code of codes) {
    const html = render(code);
    const hero = html.slice(0, html.indexOf('id="states"'));
    expect(hero).toContain(`class="button primary large" href="${REPO}/releases/latest"`);
    expect(hero).toContain(VERSION);
    expect(hero).toContain(`href="${REPO}/releases/tag/v${VERSION}"`);
  }
  expect(DMG_URL).toBe(`${REPO}/releases/download/v${VERSION}/busypets-${VERSION}.dmg`);
});

test('the install steps keep the unsigned-app instructions and untranslated commands', () => {
  for (const code of codes) {
    const html = render(code);
    const install = html.slice(html.indexOf('id="install"'));
    expect(install).toContain(`href="${DMG_URL}"`);
    expect(install).toContain('<code>xattr -dr com.apple.quarantine &quot;/Applications/busypets.app&quot;</code>');
    expect(install).toContain(`<code>shasum -a 256 -c busypets-${VERSION}.dmg.sha256</code>`);
    expect(install).toContain('<code>≪</code>');
  }
  expect(render('en')).toContain('<strong>Open Anyway</strong>');
  expect(render('ko')).toContain('<strong>그래도 열기</strong>');
});

test('every command on the page is copyable', () => {
  const html = render();
  expect(html).not.toContain('<pre');
  expect(
    html.match(/<div class="command-box"><div class="command-text"><code>[^<]+<\/code><\/div><button/g),
  ).toHaveLength(2);
});

test('all four supported agents and their config files are listed', () => {
  for (const code of codes) {
    const html = render(code);
    for (const name of ['Claude Code', 'Codex CLI', 'GitHub Copilot CLI', 'Antigravity CLI'])
      expect(html, `${code} ${name}`).toContain(`<th scope="row">${name}</th>`);
    for (const file of [
      '~/.claude/settings.json',
      '~/.codex/hooks.json',
      '~/.copilot/hooks/busypets.json',
      '~/.gemini/config/hooks.json',
    ])
      expect(html).toContain(`<code>${file}</code>`);
  }
});

test('credits link pixelfx, Sprite Fusion, Galmuri and the font license shipped with the site', () => {
  for (const code of codes) {
    const footer = render(code).slice(render(code).indexOf('<footer'));
    expect(footer).toContain('href="https://github.com/patch-gg/pixelfx"');
    expect(footer).toContain('href="https://www.spritefusion.com/pixel-art-vfx"');
    expect(footer).toContain('href="https://github.com/quiple/galmuri"');
    expect(footer).toContain('href="/busypets/fonts/OFL.txt"');
    expect(footer).toContain(`href="${REPO}/blob/main/LICENSE"`);
    expect(footer).toContain(`href="${REPO}/blob/main/NOTICE"`);
  }
});

test('only the slime appears: no third-party characters and no removed pets', () => {
  for (const code of codes) {
    const html = render(code).toLowerCase();
    for (const word of ['kitty', 'kuromi', 'sanrio', 'cat', 'dog', '고양이', '강아지'])
      expect(html, `${code} ${word}`).not.toMatch(new RegExp(`(^|[^a-z])${word}([^a-z]|$)`));
    for (const src of html.match(/src="[^"]+"/g) ?? [])
      expect(src).toMatch(/\/busypets\/(sprites\/(fx\/)?[a-z-]+(\.p\d)?\.png|icon-64\.png)"/);
  }
});

test('the animation can be paused, and the page renders still frames without JavaScript', () => {
  const html = render();
  expect(html).toContain('aria-pressed="false"');
  expect(html).toContain('Pause animations');
  // Server markup already places every sprite on a frame.
  expect(html).toMatch(/--fx:\d+;--fy:\d+/);
});

test('every page links to every language, marks its own, and asks for translation help', () => {
  for (const { code } of LOCALES) {
    const html = render(code);
    for (const other of LOCALES)
      expect(html).toContain(`href="${other.path}" hrefLang="${other.code}" lang="${other.code}"`);
    expect(
      html.match(new RegExp(`hrefLang="${code}" lang="${code}" aria-current="page"`, 'g')),
    ).toHaveLength(2); // header menu and footer
    expect(html).toContain(`href="${REPO}/issues/new?title=Translation%3A%20"`);
  }
});

test('pages render their own language', () => {
  expect(render('ko')).toContain('설치와 첫 실행');
  expect(render('ja')).toContain('インストールと初回起動');
  expect(render('zh-Hans')).toContain('安装与首次启动');
});

test('no suggestion is part of the static page; the banner speaks the suggested language', () => {
  expect(render('en')).not.toContain('locale-suggestion');
  const banner = renderToStaticMarkup(<LocaleSuggestion locale="ko" onClose={() => {}} />);
  expect(banner).toContain('lang="ko"');
  expect(banner).toContain('이 페이지는 한국어로도 볼 수 있습니다.');
  expect(banner).toContain('href="/busypets/ko/"');
});
