import { useId } from 'react';
import { CodeText } from '../code';
import type { WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { keyOf } from '../../lib/bonds';
import { AGENT_NAMES } from '../../logic/agents';
import { talkName } from '../../logic/cardWords';
import { useActorLine, type Conversations } from '../../logic/conversations';
import type { TalkMenu } from '../../logic/talkMenu';
import { useKit } from '../../parts/kit';
import { BesideLine } from './Background';
import { ClashLines } from './Bonds';
import { Features } from './Features';
import { MoreOf } from './MoreOf';
import { describedBy, Presence, Reason } from './Presence';
import './talks.css';

interface Props {
  actors: WorkActor[];
  talks: Conversations;
  menu: TalkMenu;
  onOpen: (actor: WorkActor) => void;
  grouped: boolean;
}

/** The same conversations with a few more words each, for keeping an eye on several. */
export function TalkTiles({ actors, talks, menu, onOpen, grouped }: Props) {
  return (
    <ul className="actor-tiles">
      {actors.map((actor) => (
        <Tile key={keyOf(actor)} actor={actor} talks={talks} menu={menu} onOpen={() => onOpen(actor)} grouped={grouped} />
      ))}
    </ul>
  );
}

function Tile({ actor, talks, menu, onOpen, grouped }: { actor: WorkActor; talks: Conversations; menu: TalkMenu; onOpen: () => void; grouped: boolean }) {
  const { t } = useI18n();
  const { names } = useKit();
  const line = useActorLine();
  const about = talks.about(actor);
  const id = useId();
  return (
    <li className="actor" onContextMenu={menu.has(actor) ? (event) => menu.show(event, actor) : undefined}>
      <button type="button" className="actor__name" aria-describedby={describedBy(id)} onClick={onOpen}>
        <CodeText text={talkName(actor, t)} inline />
      </button>
      <span className="actor__state">
        <Presence actor={actor} id={id} roomy />
        <MoreOf actor={actor} menu={menu} />
      </span>
      <Reason actor={actor} id={id} />
      {about && <p className="actor__about"><CodeText text={about} inline /></p>}
      {actor.doing && <span className="actor__doing"><CodeText text={t('talks.now', { what: actor.doing })} inline /></span>}
      <ClashLines actor={actor} talks={talks} />
      <Features names={talks.features(actor)} />
      <BesideLine actor={actor} />
      <span className={names.muted}>
        {!grouped && <><span className="actor__agent">{AGENT_NAMES[actor.agent]}</span> · </>}
        {line(actor, talks.helpers(actor))}
      </span>
    </li>
  );
}
