import { useContent } from '../content';
import { BASE } from '../i18n';
import { Glyph } from '../icons';
import { Rich } from '../rich';
import { LanguageLinks } from './LanguageMenu';

export function Footer() {
  const C = useContent();
  const links = Object.fromEntries(
    Object.entries(C.footer.creditLinks).map(([k, l]) => [k, <a href={l.href}>{l.label}</a>]),
  );
  return (
    <footer className="site-footer">
      <div className="bar">
        <div className="footer-brand">
          <img className="pixelated" src={`${BASE}icon-64.png`} alt="" width={32} height={32} />
          <div>
            <p className="footer-name pixel">{C.name}</p>
            <p>{C.footer.summary}</p>
          </div>
        </div>
        <nav aria-label={C.projectNav}>
          <ul>
            {C.footer.links.map((l) => (
              <li key={l.href}>
                <a href={l.href}>{l.label}</a>
              </li>
            ))}
          </ul>
        </nav>
      </div>
      <div className="bar footer-credits">
        <p>
          <Rich text={C.footer.credits} vars={links} />
        </p>
      </div>
      <div className="bar footer-languages">
        <nav aria-label={C.footer.languages}>
          <Glyph name="globe" />
          <LanguageLinks />
        </nav>
        <a href={C.footer.translate.href}>{C.footer.translate.label}</a>
      </div>
    </footer>
  );
}
