import { MessagesSquare } from 'lucide-react';
import type { Project, WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENT_NAMES } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { talkName } from '../../logic/cardWords';
import { PARTS, useActorLine, useConversations, type BoardPart, type Conversations as State } from '../../logic/conversations';
import { useKit } from '../../parts/kit';
import { Conversation } from './Conversation';
import { BesideLine } from './Background';
import { Presence } from './Presence';
import { ReadFrom } from './TalkSources';
import { TrashButton } from './Trash';
import './talks.css';

/** On top of the board: its cards, or the conversations behind them. */
export function PartSwitch({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { Views } = useKit();
  return (
    <Views
      label={t('talks.parts')}
      value={state.parts.part}
      options={PARTS.map((part) => ({ id: part, label: t(`talks.part_${part}`) }))}
      onChange={(part) => state.parts.show(part as BoardPart)}
    />
  );
}

/** Who worked in the project, and on what. */
export function Conversations({ project, state }: { project: Project; state: BoardState }) {
  const { t } = useI18n();
  const { Button, Empty, Loading, Problem, names } = useKit();
  const talks = useConversations(project, state);
  const { found, view, groups, all } = talks;
  const { opened, open } = state.parts;
  return (
    <div className="actors">
      <div className="actors__head">
        <p className={names.muted}>{t(all ? 'talks.text_all' : 'talks.text')}</p>
        <ReadFrom state={state.sources} />
      </div>
      {found.error && !view && <Problem error={found.error} onRetry={found.reload} />}
      {!found.error && !view && <Loading />}
      {view && groups.length === 0 && (
        <Empty icon={MessagesSquare} title={t(all ? 'talks.none' : 'talks.none_lately')}>
          <p>{t('talks.none_text')}</p>
        </Empty>
      )}
      <div className="actors__groups">
        {groups.map(({ agent, talks: members }) => (
          <section key={agent} className="actors__group" aria-label={AGENT_NAMES[agent]}>
            <h2>
              {AGENT_NAMES[agent]} <span className={names.muted}>{members.length}</span>
            </h2>
            <ul>
              {members.map((actor) => (
                <Line key={actor.id} actor={actor} talks={talks} onOpen={() => open(actor)} />
              ))}
            </ul>
          </section>
        ))}
      </div>
      {view && (
        <div className="actors__rest">
          {!all && view.older > 0 && (
            <Button busy={found.loading} onClick={talks.showAll}>
              {t('talks.older', { count: view.older })}
            </Button>
          )}
          <TrashButton state={state} />
        </div>
      )}
      {opened && <Conversation key={`${opened.agent} ${opened.id}`} id={opened} project={project} state={state} talks={talks} />}
    </div>
  );
}

function Line({ actor, talks, onOpen }: { actor: WorkActor; talks: State; onOpen: () => void }) {
  const { t } = useI18n();
  const { names } = useKit();
  const line = useActorLine();
  const features = talks.features(actor);
  return (
    <li className="actor">
      <span className="actor__top">
        <button type="button" className="actor__name" onClick={onOpen}>
          {talkName(actor, t)}
        </button>
        <Presence actor={actor} />
      </span>
      {actor.doing && <span className="actor__doing">{t('talks.now', { what: actor.doing })}</span>}
      {features.length > 0 && (
        <span className="card-labels">
          {features.map((name) => (
            <span key={name} className="card-label">
              <span>{name}</span>
            </span>
          ))}
        </span>
      )}
      <BesideLine actor={actor} />
      <span className={names.muted}>{line(actor, talks.helpers(actor))}</span>
    </li>
  );
}
