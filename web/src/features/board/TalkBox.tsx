import { useId, type ReactNode } from 'react';
import { CodeText } from '../code';
import type { WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { keyOf } from '../../lib/bonds';
import { talkName } from '../../logic/cardWords';
import { useActorLine } from '../../logic/conversations';
import type { MapState } from '../../logic/talkMap';
import { useKit } from '../../parts/kit';
import { BesideLine } from './Background';
import { ClashLines } from './Bonds';
import { Presence } from './Presence';

/** A conversation or a helper in a map. The whole box opens it. */
export function TalkBox({ actor, map, children }: { actor: WorkActor; map: MapState; children?: ReactNode }) {
  const { t } = useI18n();
  const { names } = useKit();
  const line = useActorLine();
  const id = useId();
  return (
    <div className="talk-node" data-box={keyOf(actor)} data-going={actor.going || undefined}>
      <button type="button" className="actor__name" aria-describedby={id} onClick={() => map.open(actor)}>
        <CodeText text={talkName(actor, t)} inline />
      </button>
      <Presence actor={actor} id={id} />
      <ClashLines actor={actor} talks={map.talks} />
      <BesideLine actor={actor} />
      <span className={names.muted}>{line(actor)}</span>
      {children}
    </div>
  );
}
