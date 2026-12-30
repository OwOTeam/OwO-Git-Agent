import { Copy, MessageSquare } from 'lucide-react';
import { useOpenTalk } from '../../logic/talk';
import { questionOf } from './questions';
import { CodeText } from '../code';
import type { Desk } from '../../api/desks';
import { useI18n } from '../../i18n';
import { isGoingOn, stateSince } from '../../lib/desks';
import { useDeskPage, type DesksState } from '../../logic/desks';
import type { DeskWords } from '../../logic/deskWords';
import { handOver } from '../../logic/handover';
import { useKit } from '../../parts/kit';
import { Address } from '../Address';
import { AnsweredButton } from './Answered';
import { Exchange } from './Exchange';
import { ItemMark, StateTag, Steps } from './Marks';
import { Said } from './Said';

interface Props {
  desk: Desk;
  state: DesksState;
  words: DeskWords;
}

/** Everything about one desk at the moment that is shown. */
export function CardBody({ desk, state, words }: Props) {
  const { t } = useI18n();
  const { Button, Loading, Problem, Tag, names } = useKit();
  const { at, project } = state;
  const { data: page, error, reload } = useDeskPage(project, desk, state.since);
  const { state: now, spell, items } = state.look(desk);
  const talk = useOpenTalk(project);
  const task = words.task(desk);
  const question = questionOf(desk, spell, state.needs);
  const since = stateSince(desk.spells, at);
  const last = page?.said.findLast((quote) => Date.parse(quote.at) / 1000 <= at);
  const source = { agent: desk.agent, talk: desk.id, title: desk.title, at: last?.at ?? '', quote: '' };
  const doing = words.now(spell, at);
  const act = spell ? words.doing(spell.doing, at, spell.state) : doing;
  return (
    <div className="desk-card__body">
      <p className="desk-card__line">
        <StateTag state={now} question={question} />
        {since !== null && <span className={names.muted}>{t('desks.since', { time: words.time(since), span: words.minutes(at - since) })}</span>}
        {state.replay.at === null && isGoingOn(now) && <span className={names.muted}>{t(desk.live ? 'desks.live' : 'desks.late')}</span>}
      </p>
      <div className="desk-card__doing">
        <p data-copyable><CodeText text={doing} /></p>
        {act !== doing && <p className={names.muted}><CodeText text={act} /></p>}
        {question && question !== 'confirmed' && <p className={names.muted}>{t('desks.maybe_question_hint')}</p>}
        {task && <Button icon={MessageSquare} onClick={() => handOver(project, { task: task.id })}>{t('board.who_task')}</Button>}
        {!task && question && state.replay.at === null && (
          <div className={names.row}>
            <Button icon={MessageSquare} busy={talk.busy} onClick={() => void talk.open(source)}>{t('talk.go_on')}</Button>
            {desk.agent !== 'claude' && (
              <Button icon={Copy} onClick={() => void talk.copy(source)}>{t('desks.copy_resume')}</Button>
            )}
          </div>
        )}
        <Steps steps={spell?.steps ?? null} />
        {spell?.doing.kind === 'asked_you' && state.replay.at === null && (
          <>
            <p className={names.muted}>{t('desks.answered_hint')}</p>
            <div className={names.row}>
              <AnsweredButton state={state} who={desk.id} since={spell.from} />
            </div>
          </>
        )}
      </div>
      {page?.task && (
        <section>
          <h3>{t('desks.task')}</h3>
          <Said text={page.task} />
        </section>
      )}
      {items.length > 0 && (
        <section>
          <h3>{t('desks.items', { count: items.length })}</h3>
          <ul className="desk-items">
            {items.toReversed().map((one) => (
              <li key={one.item.id}>
                <ItemMark state={one.state} />
                <span data-copyable><CodeText text={words.item(one)} /></span>
                <small>
                  <span className="visually-hidden sr">{t(`desks.item_state_${one.state}`)} </span>
                  <span className="no-break">{words.itemTime(one)}</span>
                </small>
              </li>
            ))}
          </ul>
        </section>
      )}
      {page?.jobs_unsaid && <p className={names.muted}>{t('talks.jobs_codex')}</p>}
      {last && (
        <section>
          <h3>{t('desks.last_words')}</h3>
          <blockquote>
            <Said text={last.text} />
          </blockquote>
        </section>
      )}
      {!page && !error && <Loading />}
      {error && !page && <Problem error={error} onRetry={reload} />}
      <Exchange desk={desk} page={page} state={state} words={words} />
      <section>
        <h3>{t('desks.place')}</h3>
        {desk.branch && (
          <p>
            <Tag>{desk.branch}</Tag>
          </p>
        )}
        <Address text={desk.folder} label={t('desks.copy_folder')} />
      </section>
    </div>
  );
}
