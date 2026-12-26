import { useId, type CSSProperties } from 'react';
import type { WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { keyOf } from '../../lib/bonds';
import { talkName } from '../../logic/cardWords';
import type { MapState } from '../../logic/talkMap';
import { useKit } from '../../parts/kit';
import { ClashTag } from './Bonds';
import { Presence } from './Presence';

/** The room for one box with its margin, in the size of the letters. */
const CELL = { width: 17, height: 10 };

/** Every conversation where its lines pull it. Those with much in common come together by themselves. */
export function FreeMap({ map }: { map: MapState }) {
  const most = (axis: 'x' | 'y') => Math.max(0, ...map.places.map(({ place }) => place[axis])) + 1;
  const size: CSSProperties = { width: `${most('x') * CELL.width}rem`, height: `${most('y') * CELL.height}rem` };
  return (
    <ul className="talk-free" style={size}>
      {map.places.map(({ actor, place }) => (
        <li key={keyOf(actor)} style={{ left: `${place.x * CELL.width}rem`, top: `${place.y * CELL.height}rem` }}>
          <Place actor={actor} map={map} />
        </li>
      ))}
    </ul>
  );
}

function Place({ actor, map }: { actor: WorkActor; map: MapState }) {
  const { t, ago } = useI18n();
  const { names } = useKit();
  const id = useId();
  return (
    <div className="talk-node" data-box={keyOf(actor)} data-going={actor.going || undefined}>
      <button type="button" className="actor__name" title={talkName(actor, t)} aria-describedby={id} onClick={() => map.open(actor)}>
        {talkName(actor, t)}
      </button>
      <Presence actor={actor} id={id} />
      {!actor.going && <span className={names.muted}>{t('talks.active', { ago: ago(actor.active_at) })}</span>}
      {map.talks.ties(actor).some(({ bond }) => bond.clash) && <ClashTag />}
    </div>
  );
}
