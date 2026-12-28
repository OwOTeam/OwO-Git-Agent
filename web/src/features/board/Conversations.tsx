import { MessagesSquare } from 'lucide-react';
import { useId, useState } from 'react';
import { CodeText } from '../code';
import type { Project, WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { keyOf } from '../../lib/bonds';
import { AGENT_NAMES } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { conversationsFor, type TalkFilter } from '../../logic/board.talks';
import { talkName } from '../../logic/cardWords';
import {
  PARTS,
  useActorLine,
  useConversations,
  useWay,
  WAYS,
  type BoardPart,
  type Conversations as State,
  type Way,
} from '../../logic/conversations';
import { useTalkMenu, type TalkMenu } from '../../logic/talkMenu';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { part } from '../../parts/part';
import { RESULTS } from '../../parts/results';
import { Tick } from '../../parts/Tick';
import { AccountMark } from '../usage/AccountMark';
import { ProjectTokens } from '../usage/ProjectTokens';
import { ClashLines } from './Bonds';
import { Conversation } from './Conversation';
import { Features } from './Features';
import { BesideLine, Week } from './Background';
import { MoreOf } from './MoreOf';
import { describedBy, Presence, Reason } from './Presence';
import { TalkArchive } from './TalkArchive';
import { TalkTiles } from './TalkTiles';
import { TrashButton } from './Trash';
import './talks.css';

const TalkMap = part(() => import('./TalkMap'));
const TalkTimeline = part(() => import('./TalkTimeline'));

/** On top of the board: its cards, the conversations behind them, or who sits at which desk. */
export function PartSwitch({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { Views } = useKit();
  return (
    <div className="board-parts" data-tour="board-parts">
      <Views
        label={t('talks.parts')}
        value={state.parts.part}
        options={PARTS.map((part) => ({ id: part, label: t(`talks.part_${part}`) }))}
        onChange={(part) => state.parts.show(part as BoardPart)}
      />
    </div>
  );
}

/** Who worked in the project, and on what. */
export function Conversations({ project, state }: { project: Project; state: BoardState }) {
  const { t } = useI18n();
  const { Button, Empty, Loading, Problem, Views, names } = useKit();
  const { way, choose } = useWay();
  const talks = useConversations(project, state);
  const { found, view, groups, all } = talks;
  const menu = useTalkMenu(project, state, talks);
  const { opened, open } = state.parts;
  const count = groups.reduce((sum, group) => sum + group.talks.length, 0);
  return (
    <div className="actors">
      <div className="facts-row">
        <ProjectTokens project={project} sources={state.sources} onOpen={open} />
        {view && <Week times={view.week} />}
      </div>
      <section className="actors__part" aria-label={t('talks.part_talks')}>
        <header className="actors__head">
          <div>
            <h2>
              {t('talks.part_talks')} {count > 0 && <span className={names.muted}>{count}</span>}
            </h2>
            <p className={names.muted}>{t(all ? 'talks.text_all' : 'talks.text')}</p>
          </div>
          {groups.length > 0 && (
            <div className="actors__ways">
              <Views
                label={t('talks.ways')}
                value={way}
                options={WAYS.map((id) => ({ id, label: t(`talks.way_${id}`) }))}
                onChange={(id) => choose(id as Way)}
              />
            </div>
          )}
        </header>
        {found.error && !view && <Problem error={found.error} onRetry={found.reload} />}
        {!found.error && !view && <Loading />}
        {view && groups.length === 0 && (
          <Empty icon={MessagesSquare} title={t(all ? 'talks.none' : 'talks.none_lately')}>
            <p>{t('talks.none_text')}</p>
          </Empty>
        )}
        {way === 'map' && groups.length > 0 && <TalkMap project={project} state={state} talks={talks} />}
        {way === 'time' && groups.length > 0 && <TalkTimeline project={project} state={state} onOpen={open} />}
        {way === 'list' && count > 0 && <List talks={talks} menu={menu} onOpen={open} />}
        {way === 'tiles' && (
          <div className="actors__groups actors__groups--tiles">
            {groups.map(({ agent, talks: members }) => (
              <section key={agent} className="actors__group" aria-label={AGENT_NAMES[agent]}>
                <Heading agent={agent} count={members.length} />
                <TalkTiles actors={members} talks={talks} menu={menu} onOpen={open} />
              </section>
            ))}
          </div>
        )}
        {view && (
          <div className="actors__rest">
            {!all && view.older > 0 && (
              <Button kind="quiet" busy={found.loading} onClick={talks.showAll}>
                {t('talks.older', { count: view.older })}
              </Button>
            )}
            <TrashButton state={state} />
          </div>
        )}
        <TalkArchive state={state} talks={talks} />
      </section>
      {opened && <Conversation key={`${opened.agent} ${opened.id}`} id={opened} project={project} state={state} talks={talks} menu={menu} />}
    </div>
  );
}

function Heading({ agent, count }: { agent: WorkActor['agent']; count: number }) {
  const { names } = useKit();
  return (
    <h3>
      <AccountMark of={agent} name={AGENT_NAMES[agent]} />
      {AGENT_NAMES[agent]} <span className={names.muted}>{count}</span>
    </h3>
  );
}

interface ListProps {
  talks: State;
  menu: TalkMenu;
  onOpen: (actor: WorkActor) => void;
}

function List({ talks, menu, onOpen }: ListProps) {
  const { t } = useI18n();
  const { Views, Button, Empty, names } = useKit();
  const [filter, setFilter] = useState<TalkFilter>('all');
  const [grouped, setGrouped] = useState(false);
  const { shown, waiting, failed } = conversationsFor(talks.groups, filter, grouped);
  return (
    <>
      <div className="actors__filters">
        <Views
          label={t('board.kind_state')}
          value={filter}
          options={[
            { id: 'all', label: t('talks.range_all') },
            { id: 'waiting', label: <><RESULTS.approval.icon size={16} aria-hidden data-waits={waiting || undefined} /> {t('talks.waiting_count', { count: waiting })}</> },
            { id: 'failed', label: <><RESULTS.failed.icon size={16} aria-hidden data-failed={failed || undefined} /> {t('talks.failed_count', { count: failed })}</> },
          ]}
          onChange={(id) => setFilter(id as TalkFilter)}
        />
        <label className={names.check}>
          <Tick type="checkbox" checked={grouped} onChange={(event) => setGrouped(event.target.checked)} />
          {t('talks.by_agent')}
        </label>
      </div>
      {shown.length === 0 && (
        <Empty icon={MessagesSquare} title={t('board.find_none')}>
          <Button kind="quiet" onClick={() => setFilter('all')}>{t('desks.show_all')}</Button>
        </Empty>
      )}
      <div className="actors__groups actors__groups--list">
        {shown.map(({ agent, talks: members }) => (
          <section key={agent ?? 'all'} className="actors__group" aria-label={agent ? AGENT_NAMES[agent] : t('talks.way_list')}>
            {agent && <Heading agent={agent} count={members.length} />}
            <Gliding flock="board-talks">
              {members.map((actor) => (
                <Line key={keyOf(actor)} actor={actor} talks={talks} menu={menu} onOpen={onOpen} grouped={grouped} />
              ))}
            </Gliding>
          </section>
        ))}
      </div>
    </>
  );
}

function Line({ actor, talks, menu, onOpen, grouped }: ListProps & { actor: WorkActor; grouped: boolean }) {
  const { t } = useI18n();
  const { names } = useKit();
  const line = useActorLine();
  const id = useId();
  return (
    <li className="actor" data-key={keyOf(actor)} onContextMenu={menu.has(actor) ? (event) => menu.show(event, actor) : undefined}>
      <span className="actor__top">
        <button type="button" className="actor__name" aria-describedby={describedBy(id)} onClick={() => onOpen(actor)}>
          <CodeText text={talkName(actor, t)} inline />
        </button>
        <span className="actor__state">
          <Presence actor={actor} id={id} roomy />
          <MoreOf actor={actor} menu={menu} />
        </span>
      </span>
      <Reason actor={actor} id={id} />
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
