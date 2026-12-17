import { useContent } from '../content';
import { Glyph } from '../icons';
import { Rich } from '../rich';
import { HERO } from '../scenes';
import { Pet, useMotion } from '../sprites';

/** Four sessions along the bottom of a screen, like the app's overlay band. */
function Stage() {
  const C = useContent();
  const { playing, toggle } = useMotion();
  return (
    <figure className="stage">
      <div className="stage-band" role="img" aria-label={C.hero.stageLabel}>
        {HERO.map((pet, i) => (
          <div key={pet.tag} className="stage-slot">
            <span className="tag pixel" aria-hidden="true">
              {pet.tag}
            </span>
            <Pet steps={pet.steps} palette={pet.palette} eager={i < 4} names={C.states.names} />
          </div>
        ))}
      </div>
      <button type="button" className="button stage-toggle" aria-pressed={!playing} onClick={toggle}>
        <Glyph name={playing ? 'pause' : 'play'} />
        <span>{playing ? C.hero.pause : C.hero.play}</span>
      </button>
    </figure>
  );
}

export function Hero() {
  const C = useContent();
  return (
    <section className="hero" id="top" aria-labelledby="hero-title">
      <h1 id="hero-title" className="pixel">
        {C.name}
      </h1>
      <p className="tagline">{C.tagline}</p>
      <p className="hero-lead">{C.hero.lead}</p>
      <div className="downloads">
        <a className="button primary large" href={C.hero.downloadUrl}>
          <Glyph name="download" />
          {C.hero.download}
        </a>
        <p className="hint">{C.hero.requirements}</p>
      </div>
      <p className="meta">
        <span>{C.hero.version}</span>
        <span aria-hidden="true">·</span>
        <a href={C.hero.releaseUrl}>{C.hero.releaseNotes}</a>
        <span aria-hidden="true">·</span>
        <a href={C.repo}>{C.hero.source}</a>
      </p>
      <p className="beta">
        <Glyph name="warning" />
        <span>
          <strong>{C.hero.beta}</strong>
          {C.gap}
          <Rich text={C.hero.betaNote} />
          {C.gap}
          <a href="#install">{C.hero.howToOpen}</a>
        </span>
      </p>
      <Stage />
    </section>
  );
}
