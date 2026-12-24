import { MessageSquare, NotebookPen, Plus, RefreshCw, TriangleAlert } from 'lucide-react';
import { useEffect, useId, useRef, useState, type MouseEvent } from 'react';
import type { Card, Project, Stage } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENTS, STAGES, cardMark, describeCard, useBoard, useCard, type BoardState } from '../../logic/board';
import { useCardMenu } from '../../logic/cardMenu';
import { useMenu } from '../../logic/menu';
import { useOpenTalk } from '../../logic/talk';
import { Packed } from '../../parts/Packed';
import { BoardHelp } from '../../features/board/BoardHelp';
import { StagePick } from '../../features/board/StagePick';
import { ReadFrom, TalkQuestion } from '../../features/board/TalkSources';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Btn, Disclose, Empty, Field, Icon, IconBtn, Loading, Problem, Statement } from '../kit';

/** What was started, what is left and what was only mentioned. */
export function BoardPane({ project }: { project: Project }) {
  const { t } = useI18n();
  const { asking } = useFrame();
  const state = useBoard(project);
  const menu = useMenu();
  const entries = useCardMenu(project, state);
  const onMenu = (event: MouseEvent, card: Card) => menu.open(event, card.title, entries(card));
  const { saved, board, dropped } = state;
  const stages = board && (
    <div className="board">
      <Packed className="lanes">
        {state.columns.map((column) => (
          <Lane key={column.stage} column={column} state={state} onMenu={onMenu} />
        ))}
      </Packed>
      {dropped.count > 0 && (
        <Disclose summary={`${t('board.stage_dropped')} ${dropped.count}`}>
          <Cards column={dropped} state={state} onMenu={onMenu} />
        </Disclose>
      )}
    </div>
  );
  return (
    <>
      <Columns
        left={
          <>
            {saved.error && !board && <Problem error={saved.error} onRetry={saved.reload} />}
            {saved.loading && !board && <Loading />}
            {board && <Head state={state} />}
            {stages}
          </>
        }
        // While a conversation takes the left side, the board stays in view.
        right={asking ? stages : undefined}
      />
      {state.card && <CardPanel key={state.card.id} project={project} card={state.card} state={state} />}
    </>
  );
}

function Head({ state }: { state: BoardState }) {
  const { t, ago } = useI18n();
  const { busy } = state;
  const board = state.board!;
  const reading = busy === 'scan';
  return (
    <div className="board-head">
      <Capture state={state} />
      {state.sources.undecided && <TalkQuestion state={state.sources} />}
      <div className="row">
        <Btn icon={RefreshCw} busy={reading} disabled={!state.sources.read.length} onClick={() => state.scan()}>
          {t('board.scan')}
        </Btn>
        {state.summarizing ? (
          <Btn onClick={state.stop}>{t('assistant.stop')}</Btn>
        ) : (
          <Btn disabled={reading || board.talks === 0} onClick={state.summarize}>
            {t('board.summarize')}
          </Btn>
        )}
        <span className="small muted" role="status">
          {reading
            ? t('board.scanning')
            : board.scanned_at && t('board.scanned', { count: board.talks, ago: ago(board.scanned_at) })}
        </span>
        {!state.sources.undecided && <ReadFrom state={state.sources} />}
        <BoardHelp />
      </div>
      {board.above && (
        <label className="pick">
          <input
            type="checkbox"
            checked={board.above.used}
            disabled={reading}
            onChange={(event) => state.scan(event.target.checked)}
          />
          {t('board.above', { folder: board.above.folder, count: board.above.talks })}
        </label>
      )}
      {board.talks > 0 && !board.overview && !state.summarizing && (
        <p className="small muted">{t('board.summarize_hint')}</p>
      )}
      {state.summarizing && <Loading label={t('board.summarizing')} />}
      {board.overview && (
        <Statement from="inf">
          <p className="prose">{board.overview.text}</p>
          {board.overview.left_out > 0 && (
            <p className="small muted">{t('board.left_out', { count: board.overview.left_out })}</p>
          )}
          <Btn small busy={busy === 'forget'} onClick={state.forget}>
            {t('board.forget')}
          </Btn>
        </Statement>
      )}
      {board.cards.length === 0 && !reading && !state.sources.undecided && (
        <Empty icon={NotebookPen} title={t('board.none')}>
          <p className="muted">{t('board.none_text')}</p>
        </Empty>
      )}
    </div>
  );
}

function Capture({ state }: { state: BoardState }) {
  const { t, ago } = useI18n();
  return (
    <form
      className="stack"
      onSubmit={(event) => {
        event.preventDefault();
        void state.add();
      }}
    >
      <div className="capture-line">
        <input
          ref={state.capture}
          className="inp"
          value={state.typed}
          placeholder={t('board.capture')}
          aria-label={t('board.capture')}
          onChange={(event) => state.setTyped(event.target.value)}
        />
        <StagePick className="inp" state={state} />
        <Btn type="submit" kind="primary" busy={state.busy === 'add'} disabled={!state.typed.trim()}>
          {t('board.add')}
        </Btn>
      </div>
      <div role="status">
        {state.hits.length > 0 && (
          <div className="hits">
            <strong className="small">{t('board.hits')}</strong>
            <ul>
              {state.hits.map((hit) => (
                <li key={`${hit.card}${hit.at}`}>
                  <span>{hit.card ? hit.title : hit.quote}</span>
                  <span className="small muted">
                    {hit.stage
                      ? t('board.hit_card', { stage: t(`board.stage_${hit.stage}`), ago: ago(hit.at) })
                      : t('board.hit_talk', { title: hit.title || t('board.untitled'), ago: ago(hit.at) })}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </form>
  );
}

type ColumnState = BoardState['dropped'];

interface ColumnProps {
  column: ColumnState;
  state: BoardState;
  onMenu: (event: MouseEvent, card: Card) => void;
}

function Lane({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  const [over, setOver] = useState(false);
  return (
    <section
      className="lane-box"
      data-over={over || undefined}
      aria-label={t(`board.stage_${column.stage}`)}
      onDragOver={(event) => {
        event.preventDefault();
        setOver(true);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(false);
      }}
      onDrop={(event) => {
        event.preventDefault();
        setOver(false);
        state.move(event.dataTransfer.getData('text/plain'), column.stage);
      }}
    >
      <div className="lane-title">
        <h2>
          {t(`board.stage_${column.stage}`)} <span className="muted">{column.count}</span>
        </h2>
        <IconBtn
          icon={Plus}
          label={t('board.add_to', { stage: t(`board.stage_${column.stage}`) })}
          onClick={() => state.addTo(column.stage)}
        />
      </div>
      <Cards column={column} state={state} onMenu={onMenu} />
    </section>
  );
}

function Cards({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  if (!column.count) return <p className="small muted">{t('board.empty_stage')}</p>;
  return (
    <>
      <Packed as="ul" className="tickets">
        {column.cards.map((card) => (
          <Ticket
            key={card.id}
            card={card}
            onOpen={() => state.open(card.id)}
            onMenu={(event) => onMenu(event, card)}
          />
        ))}
      </Packed>
      {column.cards.length < column.count && (
        <Btn small kind="quiet" onClick={column.showAll}>
          {t('board.show_all', { count: column.count })}
        </Btn>
      )}
    </>
  );
}

interface CardProps {
  card: Card;
  onOpen: () => void;
  onMenu: (event: MouseEvent) => void;
}

function Ticket({ card, onOpen, onMenu }: CardProps) {
  const { t, ago, dateTime } = useI18n();
  const mark = cardMark(card);
  return (
    <li draggable onDragStart={(event) => event.dataTransfer.setData('text/plain', card.id)} onContextMenu={onMenu}>
      <button type="button" className="ticket" onClick={onOpen}>
        <strong>{card.title}</strong>
        {card.note && <span className="ticket-note">{card.note}</span>}
        <span className="small muted">
          {describeCard(card, t)} ·{' '}
          <time dateTime={card.updated_at} title={dateTime(card.updated_at)}>
            {ago(card.updated_at)}
          </time>
        </span>
        {card.origin === 'model' && <span className="tag inf">≈ {t('board.by_model')}</span>}
        {mark && <span className="tag open">{t(`board.${mark}`)}</span>}
        {card.alike && (
          <span className="alike small">
            <Icon of={TriangleAlert} />
            <span>{t('board.alike', { title: card.alike.title, stage: t(`board.stage_${card.alike.stage}`) })}</span>
          </span>
        )}
      </button>
    </li>
  );
}

function CardPanel({ project, card, state }: { project: Project; card: Card; state: BoardState }) {
  const talk = useOpenTalk(project);
  const { t, dateTime } = useI18n();
  const { draft, change, valid, save, drop, remove, close } = useCard(card, state);
  const element = useRef<HTMLDialogElement>(null);
  const heading = useId();
  useEffect(() => {
    const dialog = element.current!;
    const before = document.activeElement;
    if (!dialog.open) dialog.showModal();
    dialog.querySelector<HTMLElement>('h2')?.focus();
    return () => {
      dialog.close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  return (
    <dialog
      ref={element}
      className="alert card-panel glass thick raised"
      aria-labelledby={heading}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <h2 id={heading} tabIndex={-1}>
          {t('board.card')}
        </h2>
        <div className="card stack">
          <Field label={t('board.card_title')}>
            <input value={draft.title} maxLength={200} onChange={(event) => change({ title: event.target.value })} />
          </Field>
          <Field label={t('board.card_note')}>
            <textarea
              rows={3}
              value={draft.note}
              maxLength={4000}
              onChange={(event) => change({ note: event.target.value })}
            />
          </Field>
          <Field label={t('board.card_stage')} hint={card.reason && t(`board.reason_${card.reason}`)}>
            <select value={draft.stage} onChange={(event) => change({ stage: event.target.value as Stage })}>
              {[...STAGES, 'dropped' as const].map((stage) => (
                <option key={stage} value={stage}>
                  {t(`board.stage_${stage}`)}
                </option>
              ))}
            </select>
          </Field>
        </div>
        {card.open_steps.length > 0 && (
          <section className="card">
            <h3>{t('board.open_steps')}</h3>
            <ul className="bullets">
              {card.open_steps.map((step) => (
                <li key={step}>{step}</li>
              ))}
            </ul>
          </section>
        )}
        {card.sources.length > 0 && (
          <section className="card">
            <h3>{t('board.sources')}</h3>
            <ul className="list origins">
              {card.sources.map((source) => (
                <li key={source.talk + source.quote}>
                  <div>
                    <strong>{source.title || t('board.untitled')}</strong>
                    <span className="small muted">
                      {AGENTS[source.agent]} · {dateTime(source.at)}
                    </span>
                    <p className="prose">{source.quote}</p>
                  </div>
                  <Btn small icon={MessageSquare} onClick={() => void talk.open(source)}>
                    {t('talk.go_on')}
                  </Btn>
                </li>
              ))}
            </ul>
          </section>
        )}
        <div className="line">
          {card.origin === 'manual' ? (
            <Btn kind="quiet" className="alarm-ink" busy={state.busy === 'remove'} onClick={remove}>
              {t('board.remove')}
            </Btn>
          ) : card.stage === 'dropped' ? (
            <span />
          ) : (
            <Btn kind="quiet" onClick={drop}>
              {t('board.drop')}
            </Btn>
          )}
          <span className="row">
            <Btn onClick={close}>{t('common.cancel')}</Btn>
            <Btn type="submit" kind="primary" busy={state.busy === 'save'} disabled={!valid}>
              {t('common.save')}
            </Btn>
          </span>
        </div>
      </form>
    </dialog>
  );
}
