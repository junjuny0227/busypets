import { useEffect, useMemo, useState } from 'react';
import { ContentContext, content } from './content';
import { type Locale, STORAGE_KEY, suggestion } from './i18n';
import { Conflicts } from './sections/Conflicts';
import { Footer } from './sections/Footer';
import { Header } from './sections/Header';
import { Hero } from './sections/Hero';
import { Install } from './sections/Install';
import { LocaleSuggestion } from './sections/LocaleSuggestion';
import { Agents, HowItWorks, Privacy } from './sections/Overview';
import { States } from './sections/States';

function savedLocale(): string | null {
  try {
    return localStorage.getItem(STORAGE_KEY);
  } catch {
    return null; // Storage unavailable: behave as if nothing was chosen.
  }
}

export default function App({
  locale = 'en',
  languages,
}: {
  locale?: Locale;
  /** Browser languages; the browser's own list when not given (tests pass one). */
  languages?: readonly string[];
}) {
  const c = useMemo(() => content(locale), [locale]);
  // Decided after the first paint: the static HTML never depends on the visitor's browser languages.
  const [suggested, setSuggested] = useState<Locale | null>(null);

  useEffect(() => {
    setSuggested(suggestion(locale, savedLocale(), languages ?? globalThis.navigator?.languages ?? []));
  }, [locale, languages]);

  return (
    <ContentContext.Provider value={c}>
      <Header />
      {suggested !== null && (
        <LocaleSuggestion locale={suggested} onClose={() => setSuggested(null)} />
      )}
      <main id="main">
        <Hero />
        <States />
        <Conflicts />
        <HowItWorks />
        <Agents />
        <Privacy />
        <Install />
      </main>
      <Footer />
    </ContentContext.Provider>
  );
}
