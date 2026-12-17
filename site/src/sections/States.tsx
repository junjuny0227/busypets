import { useContent } from '../content';
import { Rich } from '../rich';
import { CARD_PALETTE, STATE_CARDS } from '../scenes';
import { Pet } from '../sprites';

export function States() {
  const C = useContent();
  return (
    <section className="section" id="states" aria-labelledby="states-title">
      <div className="section-head">
        <h2 id="states-title" className="pixel">
          {C.states.title}
        </h2>
        <p className="lead">{C.states.lead}</p>
      </div>
      <ul className="states">
        {C.states.items.map((s) => (
          <li key={s.key} className="state-card">
            <div className="state-art">
              <Pet steps={STATE_CARDS[s.key]} palette={CARD_PALETTE} />
            </div>
            <h3 className="pixel">{s.name}</h3>
            <p className="state-does">
              <Rich text={s.does} />
            </p>
            <p className="state-when">
              <span className="visually-hidden">{C.states.when}: </span>
              {s.when}
            </p>
          </li>
        ))}
      </ul>
      <p className="footnote">
        <Rich text={C.states.menu} />
      </p>
    </section>
  );
}
