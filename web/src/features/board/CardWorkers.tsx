import { Bot, MessageSquare, SearchX, UserRoundPlus, X } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { Card, KnownTalk, Project, TaskSummary } from '../../api/types';
import { useI18n } from '../../i18n';
import { groupsOf } from '../../lib/cardGroups';
import type { BoardState } from '../../logic/board';
import { canClaim, useKnownTalks } from '../../logic/cardClaims';
import { cardTitle, cardWho, groupName, sourceOf, talkName, workerName } from '../../logic/cardWords';
import { useOpenTalk } from '../../logic/talk';
import { taskCost } from '../../logic/taskList';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import { Marked } from './CardFrame';
import { SeeWork } from './SeeWork';
import './board.css';

/** In the quiet line of a card: the agent, its model and the conversation. */
export function CardWho({ card, words, tasks }: { card: Card; words: string[]; tasks: ReadonlyMap<string, TaskSummary> }) {
  const { t, money } = useI18n();
  const who = cardWho(card, t, tasks, (task) => taskCost(task, t, money));
  if (!who) return null;
  return (
    <>
      <span className="card-who">
        <Bot size={14} aria-hidden />
        <span>
          <Marked text={who} words={words} />
        </span>
      </span>{' '}
      ·{' '}
    </>
  );
}

/** Whether the window of a card says who works on it. For a conversation, it is that one. */
export const hasWorkers = (card: Card) => canClaim(card) || card.workers.some((worker) => worker.claimed);

interface CardWorkersProps {
  project: Project;
  card: Card;
  state: BoardState;
  /** Closes the window of the card, and keeps what was typed there. */
  leave: () => Promise<boolean>;
}

/** In the window of a card: whom it was given to, and giving it to somebody. */
export function CardWorkers({ project, card, state, leave }: CardWorkersProps) {
  const { t, dateTime, money } = useI18n();
  const { Button, names } = useKit();
  const talk = useOpenTalk(project);
  const { claims } = state;
  const given = card.workers.filter((worker) => worker.claimed);
  return (
    <div className="card-place">
      {given.length > 0 ? (
        <ul className="card-workers">
          {given.map((worker) => {
            const task = worker.task ? state.tasks.get(worker.task) : undefined;
            return (
              <li key={worker.talk ?? worker.task}>
                <div className="card-title">
                  <span className="card-workers__text">
                    <strong>{workerName(worker, t, task)}</strong>
                    <span className={names.muted}>
                      {t(worker.task ? 'board.who_by_task' : 'board.who_by_user')} · {dateTime(worker.at)}
                      {task?.route && ` · ${taskCost(task, t, money)}`}
                      {task?.result && ` · ${t('error.nothing_done')}`}
                    </span>
                  </span>
                  <Button icon={X} busy={state.busy === 'claim'} onClick={() => void claims.takeBack(card, worker)}>
                    {t('board.unclaim')}
                  </Button>
                </div>
                {worker.task ? (
                  <div className={names.row}>
                    <Button
                      icon={Bot}
                      onClick={() => void leave().then((isSaved) => isSaved && claims.showTask(worker.task!))}
                    >
                      {t('board.who_task')}
                    </Button>
                  </div>
                ) : (
                  worker.talk && (
                    <div className={names.row}>
                      <SeeWork state={state} agent={worker.agent} talk={worker.talk} leave={leave} />
                      <Button icon={MessageSquare} onClick={() => void talk.open(sourceOf(worker))}>
                        {t('talk.go_on')}
                      </Button>
                    </div>
                  )
                )}
              </li>
            );
          })}
        </ul>
      ) : (
        <span className={names.muted}>{t('board.who_none')}</span>
      )}
      {canClaim(card) && (
        <div className="card-place__row">
          <Button icon={UserRoundPlus} onClick={() => claims.open(card.id)}>
            {t('board.claim')}
          </Button>
        </div>
      )}
    </div>
  );
}

const keyOf = ({ agent, talk }: KnownTalk) => `${agent} ${talk}`;

/** Picks the conversation that works on a card. */
export function ClaimWindow({ project, state }: { project: Project; state: BoardState }) {
  const { card, key } = state.claims.opened ?? {};
  return card ? <PickTalk key={key} project={project} card={card} state={state} /> : null;
}

function PickTalk({ project, card, state }: { project: Project; card: Card; state: BoardState }) {
  const { t, ago } = useI18n();
  const { Button, Empty, Loading, Problem, Tag, Window, names } = useKit();
  const { claims, sources } = state;
  const { all, typed, setTyped, shown, left } = useKnownTalks(project);
  const [picked, pick] = useState<string | null>(null);
  const close = () => claims.open(null);
  const talk = all.data?.find((one) => keyOf(one) === picked);
  const has = (one: KnownTalk) => card.workers.some((worker) => worker.claimed && worker.talk === one.talk);
  return (
    <Window
      title={t('board.claim_title')}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>{t('common.cancel')}</Button>
          <Button
            kind="primary"
            busy={state.busy === 'claim'}
            disabled={!talk}
            onClick={() => void claims.give(card, talk!).then((done) => done && close())}
          >
            {t('board.claim_go')}
          </Button>
        </>
      }
    >
      <div className={names.stack}>
        <p className={names.muted}>{cardTitle(card, t)}</p>
        {all.error && <Problem error={all.error} onRetry={all.reload} />}
        {all.loading && !all.data && <Loading />}
        {all.data?.length === 0 && (
          <Empty icon={MessageSquare} title={t('board.claim_unread')}>
            {sources.found.length > 0 && !sources.read.length && (
              <Button
                onClick={() => {
                  close();
                  sources.ask();
                }}
              >
                {t('sources.choose')}
              </Button>
            )}
          </Empty>
        )}
        {all.data && all.data.length > 0 && (
          <>
            <input
              className={names.input}
              value={typed}
              aria-label={t('board.claim_find')}
              placeholder={t('board.claim_find')}
              data-focus
              onChange={(event) => setTyped(event.target.value)}
            />
            <ul className="card-picks" aria-label={t('board.kind_talk')}>
              {shown.map((one) => (
                <li key={keyOf(one)}>
                  <label className={names.check}>
                    <Tick
                      type="radio"
                      name="claim"
                      disabled={has(one)}
                      checked={picked === keyOf(one)}
                      onChange={() => pick(keyOf(one))}
                    />
                    <span className="card-picks__text">
                      <strong>{talkName(one, t)}</strong>
                      <span className={names.muted}>
                        {workerName({ ...one, title: '' }, t)} · {ago(one.at)}
                      </span>
                    </span>
                  </label>
                  {has(one) && <Tag>{t('board.claim_there')}</Tag>}
                </li>
              ))}
            </ul>
            {!shown.length && <Empty icon={SearchX} title={t('board.claim_none')} />}
            {left > 0 && <p className={names.muted}>{t('board.claim_more', { count: left })}</p>}
          </>
        )}
      </div>
    </Window>
  );
}

/** The cards of a column, or a part of it for each agent, model or conversation. */
export function CardGroups({ cards, state, children }: { cards: Card[]; state: BoardState; children: (cards: Card[]) => ReactNode }) {
  const { t } = useI18n();
  const { names } = useKit();
  const by = state.order.grouping;
  if (by === 'none') return children(cards);
  return groupsOf(cards, by).map((group) => {
    const name = groupName(group.cards[0]!, by, t);
    return (
      <section key={group.key} className="card-group" aria-label={name}>
        <h3 className={names.muted}>{name}</h3>
        {children(group.cards)}
      </section>
    );
  });
}
