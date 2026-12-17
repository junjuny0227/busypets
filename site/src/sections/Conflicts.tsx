import { effects, sheets } from 'virtual:busypets';
import { useContent } from '../content';
import { CONFLICT_PALETTES, CONFLICTS, type ConflictScene } from '../scenes';
import { Effect, Pet } from '../sprites';

/**
 * Two pets facing each other `gap` sheet pixels apart (feet to feet), with the level's effect
 * between them, laid out the way the app's stage does (pet-render `scene_gap_px`, `Anchor::Between`).
 */
function Scene({ scene, label }: { scene: ConflictScene; label: string }) {
  const pet = sheets[scene.sheet];
  const fx = scene.effect ? effects[scene.effect] : null;
  const mid = pet.pivot[0] + scene.gap / 2;
  const style = (x: number, y: number) =>
    ({ '--x': x, '--y': y }) as React.CSSProperties;
  return (
    <div
      className="scene"
      role="img"
      aria-label={label}
      style={{ '--w': pet.fw + scene.gap, '--h': pet.fh } as React.CSSProperties}
    >
      <span className="scene-pet" style={style(0, 0)}>
        <Pet steps={[{ sheet: scene.sheet, ms: 60000, state: 'idle' }]} palette={CONFLICT_PALETTES[0]} />
      </span>
      <span className="scene-pet" style={style(scene.gap, 0)}>
        <Pet
          steps={[{ sheet: scene.sheet, ms: 60000, state: 'idle' }]}
          palette={CONFLICT_PALETTES[1]}
          flip
        />
      </span>
      {scene.effect && fx && (
        <Effect sheet={scene.effect} style={style(mid - fx.pivot[0], pet.pivot[1] - fx.pivot[1])} />
      )}
    </div>
  );
}

export function Conflicts() {
  const C = useContent();
  return (
    <section className="section" id="conflicts" aria-labelledby="conflicts-title">
      <div className="section-head">
        <h2 id="conflicts-title" className="pixel">
          {C.conflicts.title}
        </h2>
        <p className="lead">{C.conflicts.lead}</p>
      </div>
      <ol className="conflicts">
        {CONFLICTS.map((scene, i) => {
          const level = C.conflicts.levels[i];
          return (
            <li key={scene.level} className="conflict">
              <Scene scene={scene} label={level.scene} />
              <p className="conflict-level pixel">{C.conflicts.level(scene.level)}</p>
              <h3>{level.title}</h3>
              <p>{level.text}</p>
            </li>
          );
        })}
      </ol>
    </section>
  );
}
