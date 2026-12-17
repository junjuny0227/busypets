import { useContent } from '../content';
import { BASE } from '../i18n';
import { LanguageMenu } from './LanguageMenu';

export function Header() {
  const C = useContent();
  return (
    <header className="site-header">
      <a className="skip-link" href="#main">
        {C.skip}
      </a>
      <div className="bar">
        <a className="brand" href="#top" aria-label={C.backToTop}>
          <img className="pixelated" src={`${BASE}icon-64.png`} alt="" width={32} height={32} />
          <span className="pixel">{C.name}</span>
        </a>
        <div className="header-end">
          <nav aria-label={C.sectionsNav}>
            <ul>
              {C.nav.map((n) => (
                <li key={n.href} className="section-link">
                  <a href={n.href}>{n.label}</a>
                </li>
              ))}
              <li>
                <a href={C.repo}>{C.github}</a>
              </li>
            </ul>
          </nav>
          <LanguageMenu />
        </div>
      </div>
    </header>
  );
}
