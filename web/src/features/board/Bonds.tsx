import { MessageSquare, TriangleAlert } from 'lucide-react';
import { useId } from 'react';
import { CodeText } from '../code';
import type { WorkActor, WorkBond } from '../../api/types';
import { useI18n } from '../../i18n';
import { isSame, type ActorId } from '../../lib/actors';
import type { BoardState } from '../../logic/board';
import { useClashWords, useReasons } from '../../logic/bonds';
import { talkName } from '../../logic/cardWords';
import type { Conversations } from '../../logic/conversations';
import { useKit } from '../../parts/kit';
import { Presence } from './Presence';
import { Thing, Things } from './Things';
import './talks.css';

/** So many are named. More of them at once are rare, and all are in the details. */
const NAMED = 2;

/** Who else changes the same right now. Nothing is shown for one that nobody disturbs. */
export function ClashLines({ actor, talks }: { actor: WorkActor; talks: Conversations }) {
  const { t } = useI18n();
  const words = useClashWords();
  const clashes = talks.ties(actor).filter(({ bond }) => bond.clash);
  const rest = clashes.length - NAMED;
  return clashes.slice(0, NAMED).map((tie, at) => (
    <span key={`${tie.other.agent} ${tie.other.id}`} className="clash-line" title={tie.bond.files.join('\n') || undefined}>
      <TriangleAlert size={14} aria-hidden />
      <span>
        <CodeText text={words(tie)} inline />
        {at === NAMED - 1 && rest > 0 && ` ${t('talks.clash_more', { count: rest })}`}
      </span>
    </span>
  ));
}

function Reasons({ bond, state }: { bond: WorkBond; state: BoardState }) {
  const reasons = useReasons(state)(bond);
  return (
    <ul className="bond-reasons">
      {reasons.map(({ icon: Icon, text }) => (
        <li key={text}>
          <Icon size={14} aria-hidden />
          <span><CodeText text={text} inline /></span>
        </li>
      ))}
    </ul>
  );
}

export function ClashTag() {
  const { t } = useI18n();
  const { Tag } = useKit();
  return <Tag tone="warning">{t('talks.clash')}</Tag>;
}

/** In the details: every other conversation that has something in common with this one. */
export function Related({ actor, state, talks }: { actor: WorkActor; state: BoardState; talks: Conversations }) {
  const { t } = useI18n();
  const { Card, names } = useKit();
  const ties = talks.ties(actor);
  if (!ties.length) return null;
  return (
    <Card title={t('talks.related_title', { count: ties.length })}>
      <Things>
        {ties.map(({ bond, other }) => (
          <Thing
            key={`${other.agent} ${other.id}`}
            icon={MessageSquare}
            onOpen={() => state.parts.open(other)}
            note={bond.clash && <ClashTag />}
            below={<Reasons bond={bond} state={state} />}
          >
            <CodeText text={talkName(other, t)} inline />
          </Thing>
        ))}
      </Things>
      <p className={names.muted}>{t('talks.related_note')}</p>
    </Card>
  );
}

interface Props {
  bond: WorkBond;
  state: BoardState;
  talks: Conversations;
  onOpen: (id: ActorId) => void;
  onClose: () => void;
}

/** What a line in the map stands for. */
export function BondWindow({ bond, state, talks, onOpen, onClose }: Props) {
  const { t } = useI18n();
  const { Window, names } = useKit();
  const list = useId();
  const ends = bond.between.flatMap((end) => talks.actors.filter((actor) => isSame(actor, end)));
  return (
    <Window title={t('talks.bond')} onClose={onClose}>
      <div className="bond">
        {bond.clash && <ClashTag />}
        <Things>
          {ends.map((actor) => (
            <Thing
              key={`${actor.agent} ${actor.id}`}
              icon={MessageSquare}
              onOpen={() => onOpen(actor)}
              describedBy={`${list}${actor.id}`}
              note={<Presence actor={actor} id={`${list}${actor.id}`} />}
            >
              <CodeText text={talkName(actor, t)} inline />
            </Thing>
          ))}
        </Things>
        <Reasons bond={bond} state={state} />
        <p className={names.muted}>{t(bond.clash ? 'talks.clash_note' : 'talks.related_note')}</p>
      </div>
    </Window>
  );
}
