import { useContent } from '../content';
import { Glyph, type GlyphName } from '../icons';
import { Rich } from '../rich';

export function HowItWorks() {
  const C = useContent();
  return (
    <section className="section" id="how" aria-labelledby="how-title">
      <div className="section-head">
        <h2 id="how-title" className="pixel">
          {C.how.title}
        </h2>
        <p className="lead">{C.how.lead}</p>
      </div>
      <ol className="steps">
        {C.how.steps.map((s, i) => (
          <li key={s.title} className="step">
            <span className="step-number pixel" aria-hidden="true">
              {i + 1}
            </span>
            <div>
              <h3>{s.title}</h3>
              <p>{s.text}</p>
            </div>
          </li>
        ))}
      </ol>
    </section>
  );
}

export function Agents() {
  const C = useContent();
  return (
    <section className="section" id="agents" aria-labelledby="agents-title">
      <div className="section-head">
        <h2 id="agents-title" className="pixel">
          {C.agents.title}
        </h2>
        <p className="lead">{C.agents.lead}</p>
      </div>
      <div className="table-scroll">
        <table className="agents">
          <thead>
            <tr>
              <th scope="col">{C.agents.columns.agent}</th>
              <th scope="col">{C.agents.columns.level}</th>
              <th scope="col">{C.agents.columns.config}</th>
              <th scope="col">{C.agents.columns.after}</th>
            </tr>
          </thead>
          <tbody>
            {C.agents.rows.map((r) => (
              <tr key={r.key}>
                <th scope="row">{r.name}</th>
                <td data-label={C.agents.columns.level}>{r.level}</td>
                <td data-label={C.agents.columns.config}>
                  <Rich text={r.config} />
                </td>
                <td data-label={C.agents.columns.after}>
                  <Rich text={r.after} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="footnote">
        <Rich text={C.agents.note} />
      </p>
    </section>
  );
}

export function Privacy() {
  const C = useContent();
  return (
    <section className="section" id="privacy" aria-labelledby="privacy-title">
      <div className="section-head">
        <h2 id="privacy-title" className="pixel">
          {C.privacy.title}
        </h2>
      </div>
      <ul className="principles">
        {C.privacy.items.map((p) => (
          <li key={p.key} className="principle">
            <span className={`tile tile-${p.key}`} aria-hidden="true">
              <Glyph name={p.key as GlyphName} />
            </span>
            <h3>{p.title}</h3>
            <p>
              <Rich text={p.text} />
            </p>
          </li>
        ))}
      </ul>
    </section>
  );
}
