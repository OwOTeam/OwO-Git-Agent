import { MessagesSquare } from 'lucide-react';
import { useId } from 'react';
import { CodeText } from '../code';
import type { Project, WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENT_NAMES } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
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
import { useKit } from '../../parts/kit';
import { part } from '../../parts/part';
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
        <div className={`actors__groups actors__groups--${way}`}>
          {(way === 'list' || way === 'tiles') && groups.map(({ agent, talks: members }) => (
            <section key={agent} className="actors__group" aria-label={AGENT_NAMES[agent]}>
              <h3>
                <AccountMark of={agent} name={AGENT_NAMES[agent]} />
                {AGENT_NAMES[agent]} <span className={names.muted}>{members.length}</span>
              </h3>
              {way === 'tiles' ? (
                <TalkTiles actors={members} talks={talks} menu={menu} onOpen={open} />
              ) : (
                <ul>
                  {members.map((actor) => (
                    <Line key={actor.id} actor={actor} talks={talks} menu={menu} onOpen={() => open(actor)} />
                  ))}
                </ul>
              )}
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
        <TalkArchive state={state} talks={talks} />
      </section>
      {opened && <Conversation key={`${opened.agent} ${opened.id}`} id={opened} project={project} state={state} talks={talks} menu={menu} />}
    </div>
  );
}

function Line({ actor, talks, menu, onOpen }: { actor: WorkActor; talks: State; menu: TalkMenu; onOpen: () => void }) {
  const { t } = useI18n();
  const { names } = useKit();
  const line = useActorLine();
  const id = useId();
  return (
    <li className="actor" onContextMenu={menu.has(actor) ? (event) => menu.show(event, actor) : undefined}>
      <span className="actor__top">
        <button type="button" className="actor__name" aria-describedby={describedBy(id)} onClick={onOpen}>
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
      <span className={names.muted}>{line(actor, talks.helpers(actor))}</span>
    </li>
  );
}
