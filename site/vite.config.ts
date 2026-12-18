import react from '@vitejs/plugin-react';
import { defineConfig, type Plugin } from 'vitest/config';
import { busypetsAssets } from './vite-plugins/busypets-assets.ts';
import { headTags, noscript } from './src/head.ts';
import { BASE, isLocale, LOCALES } from './src/i18n.ts';

// One static page per locale. Each HTML file only sets <html lang>; the plugin fills in the
// translated <title>, description, canonical and hreflang links, share tags and the page font.
function localePages(): Plugin {
  return {
    name: 'busypets-locale-pages',
    transformIndexHtml: {
      // After Vite's own HTML pass: these tags point at files the build emits (fonts, icons),
      // which Vite cannot resolve while it bundles.
      order: 'post',
      handler(html) {
        const lang = html.match(/<html lang="([^"]+)"/)?.[1];
        if (!isLocale(lang)) throw new Error(`Unknown page language: ${lang}`);
        return html
          .replace('<!-- busypets:head -->', headTags(lang))
          .replace('<!-- busypets:noscript -->', noscript(lang));
      },
    },
  };
}

// Served from https://junjuny0227.github.io/busypets/, so every asset URL needs the repo prefix.
export default defineConfig({
  base: BASE,
  plugins: [react(), localePages(), busypetsAssets()],
  build: {
    rollupOptions: {
      // Relative to the site root (site/): index.html, ko/index.html, …
      input: Object.fromEntries(
        LOCALES.map((l) => [l.code, l.code === 'en' ? 'index.html' : `${l.code}/index.html`]),
      ),
    },
  },
  server: { port: 1431, strictPort: true },
  preview: { port: 1431, strictPort: true },
  // tokens.test.ts reads stylesheets as text; Vitest blanks CSS unless asked not to.
  test: { css: true },
});
