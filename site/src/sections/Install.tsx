import { useContent } from '../content';
import { Glyph } from '../icons';
import { Rich } from '../rich';
import { CopyCommand } from './CopyCommand';

export function Install() {
  const C = useContent();
  const I = C.install;
  return (
    <section className="section" id="install" aria-labelledby="install-title">
      <div className="section-head">
        <h2 id="install-title" className="pixel">
          {I.title}
        </h2>
        <p className="lead">{I.lead}</p>
      </div>
      <div className="install">
        <div>
          <ol className="launch">
            {I.steps.map((s, i) => (
              <li key={s}>
                <span className="step-number small pixel" aria-hidden="true">
                  {i + 1}
                </span>
                <div>
                  <p>
                    <Rich text={s} />
                  </p>
                  {i === 0 && (
                    <p className="step-action">
                      <a className="button" href={I.dmgUrl}>
                        <Glyph name="download" />
                        {I.download}
                      </a>
                    </p>
                  )}
                  {i === 2 && (
                    <div className="step-extra">
                      <p>{I.quarantine}</p>
                      <CopyCommand command={I.quarantineCommand} />
                    </div>
                  )}
                </div>
              </li>
            ))}
          </ol>
          <div className="footnote">
            <p>
              <Rich text={I.unsigned} />
            </p>
            <CopyCommand command={I.checksumCommand} />
            <p>
              <a href={I.releasesUrl}>{I.allReleases}</a>
            </p>
          </div>
        </div>
        <div className="install-side">
          <div className="panel">
            <h3 className="pixel">{I.updatesTitle}</h3>
            <p>
              <Rich text={I.updates} />
            </p>
          </div>
          <div className="panel">
            <h3 className="pixel">{I.uninstallTitle}</h3>
            <p>
              <Rich text={I.uninstall} />
            </p>
          </div>
        </div>
      </div>
    </section>
  );
}
