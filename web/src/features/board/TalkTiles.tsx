import type { WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { talkName } from '../../logic/cardWords';
import { useActorLine, type Conversations } from '../../logic/conversations';
import { useKit } from '../../parts/kit';
import { BesideLine } from './Background';
import { ClashLines } from './Bonds';
import { Features } from './Features';
import { Presence } from './Presence';
import './talks.css';

/** The same conversations with a few more words each, for keeping an eye on several. */
export function TalkTiles({ actors, talks, onOpen }: { actors: WorkActor[]; talks: Conversations; onOpen: (actor: WorkActor) => void }) {
  return (
    <ul className="actor-tiles">
      {actors.map((actor) => (
        <Tile key={actor.id} actor={actor} talks={talks} onOpen={() => onOpen(actor)} />
      ))}
    </ul>
  );
}

function Tile({ actor, talks, onOpen }: { actor: WorkActor; talks: Conversations; onOpen: () => void }) {
  const { t } = useI18n();
  const { names } = useKit();
  const line = useActorLine();
  const about = talks.about(actor);
  return (
    <li className="actor">
      <button type="button" className="actor__name" onClick={onOpen}>
        {talkName(actor, t)}
      </button>
      <span className="actor__top">
        <Presence actor={actor} />
      </span>
      {about && <p className="actor__about">{about}</p>}
      {actor.doing && <span className="actor__doing">{t('talks.now', { what: actor.doing })}</span>}
      <ClashLines actor={actor} talks={talks} />
      <Features names={talks.features(actor)} />
      <BesideLine actor={actor} />
      <span className={names.muted}>{line(actor, talks.helpers(actor))}</span>
    </li>
  );
}
