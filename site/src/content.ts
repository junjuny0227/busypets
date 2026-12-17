// Everything the site shows, for one locale. Sentences come from ./locales/<locale>.json;
// links, product names, file paths and terminal commands stay here because they are not
// translated. Facts come from README.md and the design spec only.
import { createContext, useContext } from 'react';
import { version } from 'virtual:busypets';
import { BASE, format, type Locale, messagesFor } from './i18n';
import { STATE_KEYS, type StateKey } from './scenes';

export const REPO = 'https://github.com/junjuny0227/busypets';
/** The app version this site was built with (the workspace version in Cargo.toml). */
export const VERSION: string = version;
export const LATEST_URL = `${REPO}/releases/latest`;
export const RELEASE_URL = `${REPO}/releases/tag/v${VERSION}`;
export const RELEASES_URL = `${REPO}/releases`;
export const DMG = `busypets-${VERSION}.dmg`;
export const DMG_URL = `${REPO}/releases/download/v${VERSION}/${DMG}`;

export const AGENT_KEYS = ['claude', 'codex', 'copilot', 'antigravity'] as const;
const AGENT_NAMES: Record<(typeof AGENT_KEYS)[number], string> = {
  claude: 'Claude Code',
  codex: 'Codex CLI',
  copilot: 'GitHub Copilot CLI',
  antigravity: 'Antigravity CLI',
};
const AGENT_CONFIG: Record<(typeof AGENT_KEYS)[number], string> = {
  claude: '`~/.claude/settings.json`',
  codex: '`~/.codex/hooks.json`',
  copilot: '`~/.copilot/hooks/busypets.json`',
  antigravity: '`~/.gemini/config/hooks.json`',
};

export const QUARANTINE_COMMAND = 'xattr -dr com.apple.quarantine "/Applications/busypets.app"';
export const CHECKSUM_COMMAND = `shasum -a 256 -c ${DMG}.sha256`;

export function content(locale: Locale) {
  const m = messagesFor(locale);
  return {
    locale,
    // Space between sentences: Japanese and Chinese run sentences together after 。
    gap: locale === 'ja' || locale === 'zh-Hans' ? '' : ' ',
    name: 'busypets',
    tagline: m.tagline,
    skip: m.skip,
    nav: [
      { href: '#states', label: m.nav.states },
      { href: '#conflicts', label: m.nav.conflicts },
      { href: '#agents', label: m.nav.agents },
      { href: '#install', label: m.nav.install },
    ],
    github: 'GitHub',
    repo: REPO,
    sectionsNav: m.sectionsNav,
    projectNav: m.projectNav,
    backToTop: m.backToTop,
    language: m.language,
    copy: m.copy,

    hero: {
      ...m.hero,
      version: format(m.hero.version, { version: VERSION }),
      downloadUrl: LATEST_URL,
      releaseUrl: RELEASE_URL,
    },

    states: {
      ...m.states,
      items: STATE_KEYS.map((key) => ({ key, ...m.states.items[key] })),
      names: Object.fromEntries(STATE_KEYS.map((k) => [k, m.states.items[k].name])) as Record<
        StateKey,
        string
      >,
    },

    conflicts: {
      ...m.conflicts,
      levels: [m.conflicts.levels.file, m.conflicts.levels.function, m.conflicts.levels.merge],
      level: (n: number) => format(m.conflicts.level, { n: String(n) }),
    },

    how: {
      title: m.how.title,
      lead: m.how.lead,
      steps: [m.how.steps.connect, m.how.steps.hooks, m.how.steps.react],
    },

    agents: {
      ...m.agents,
      rows: AGENT_KEYS.map((key) => ({
        key,
        name: AGENT_NAMES[key],
        config:
          key === 'antigravity'
            ? format(m.agents.configEntry, { file: AGENT_CONFIG[key] })
            : AGENT_CONFIG[key],
        ...m.agents.rows[key],
      })),
    },

    privacy: {
      title: m.privacy.title,
      items: (['local', 'network', 'warn', 'backup'] as const).map((key) => ({
        key,
        ...m.privacy.items[key],
      })),
    },

    install: {
      ...m.install,
      download: format(m.install.download, { version: VERSION }),
      dmgUrl: DMG_URL,
      steps: m.install.steps.map((s) => format(s, { version: VERSION })),
      quarantineCommand: QUARANTINE_COMMAND,
      checksumCommand: CHECKSUM_COMMAND,
      releasesUrl: RELEASES_URL,
    },

    footer: {
      summary: m.footer.summary,
      links: [
        { href: REPO, label: 'GitHub' },
        { href: RELEASES_URL, label: m.footer.links.releases },
        { href: `${REPO}/blob/main/LICENSE`, label: m.footer.links.license },
        { href: `${REPO}/blob/main/NOTICE`, label: m.footer.links.notice },
      ],
      credits: m.footer.credits,
      creditLinks: {
        pixelfx: { href: 'https://github.com/patch-gg/pixelfx', label: 'pixelfx' },
        spriteFusion: { href: 'https://www.spritefusion.com/pixel-art-vfx', label: 'Sprite Fusion' },
        galmuri: { href: 'https://github.com/quiple/galmuri', label: 'Galmuri' },
        ofl: { href: `${BASE}fonts/OFL.txt`, label: m.footer.ofl },
      },
      languages: m.footer.languages,
      translate: {
        href: `${REPO}/issues/new?title=${encodeURIComponent('Translation: ')}`,
        label: m.footer.translate,
      },
    },
  };
}

export type Content = ReturnType<typeof content>;
export const ContentContext = createContext<Content>(content('en'));
export const useContent = (): Content => useContext(ContentContext);
