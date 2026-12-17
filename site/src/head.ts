// <head> tags for each locale page, filled in at build time by the plugin in vite.config.ts,
// so titles and descriptions have one source: the locale JSON files.
import { LOCALES, type Locale, localeInfo, messagesFor, SITE_ORIGIN } from './i18n.ts';

const REPO = 'https://github.com/junjuny0227/busypets';

const escapeHtml = (s: string) =>
  s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
export const pageUrl = (locale: Locale): string => `${SITE_ORIGIN}${localeInfo(locale).path}`;
/** URL of a file the build emits at the site root (icons, fonts, share image). */
export const siteFile = (file: string): string => `${localeInfo('en').path}${file}`;
export const fontFile = (locale: Locale) => `fonts/galmuri11-${locale}.woff2`;

const OG_LOCALE: Record<Locale, string> = { en: 'en_US', ko: 'ko_KR', ja: 'ja_JP', 'zh-Hans': 'zh_CN' };

/**
 * Title, description, canonical URL, hreflang alternates (plus x-default, English), share-card
 * tags, icons, and this page's pixel font: a subset of Galmuri11 holding only its characters.
 */
export function headTags(locale: Locale): string {
  const { meta } = messagesFor(locale);
  const font = siteFile(fontFile(locale));
  return [
    `<title>${escapeHtml(meta.title)}</title>`,
    `<meta name="description" content="${escapeHtml(meta.description)}" />`,
    `<link rel="canonical" href="${pageUrl(locale)}" />`,
    ...LOCALES.map(
      (l) => `<link rel="alternate" hreflang="${l.code}" href="${pageUrl(l.code)}" />`,
    ),
    `<link rel="alternate" hreflang="x-default" href="${pageUrl('en')}" />`,
    `<meta property="og:type" content="website" />`,
    `<meta property="og:site_name" content="busypets" />`,
    `<meta property="og:title" content="${escapeHtml(meta.title)}" />`,
    `<meta property="og:description" content="${escapeHtml(meta.description)}" />`,
    `<meta property="og:url" content="${pageUrl(locale)}" />`,
    `<meta property="og:locale" content="${OG_LOCALE[locale]}" />`,
    `<meta property="og:image" content="${SITE_ORIGIN}${siteFile('og.png')}" />`,
    `<meta property="og:image:width" content="1200" />`,
    `<meta property="og:image:height" content="630" />`,
    `<meta name="twitter:card" content="summary_large_image" />`,
    `<link rel="icon" type="image/png" sizes="64x64" href="${siteFile('icon-64.png')}" />`,
    `<link rel="apple-touch-icon" href="${siteFile('icon-256.png')}" />`,
    `<link rel="preload" href="${font}" as="font" type="font/woff2" crossorigin />`,
    `<style>@font-face{font-family:"Galmuri11";src:url("${font}") format("woff2");font-display:swap}</style>`,
  ].join('\n    ');
}

/** Fallback for visitors without JavaScript. */
export function noscript(locale: Locale): string {
  const { meta } = messagesFor(locale);
  return `<noscript>
      <p style="font-family: system-ui, sans-serif; padding: 24px">
        ${escapeHtml(meta.noscript)}
        <a href="${REPO}/releases/latest">${escapeHtml(meta.noscriptLink)}</a>
      </p>
    </noscript>`;
}
