import { Info, MessageSquare, NotebookPen, NotebookText, Plus, RefreshCw, Square, Trash2, TriangleAlert } from 'lucide-react';
import type { DragEvent, MouseEvent } from 'react';
import type { Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENTS } from '../../logic/agents';
import { cardMark, describeCard, placeName, placesFor, useBoard, useCard, type BoardState, type Place } from '../../logic/board';
import { useCardDrop } from '../../logic/cardDrag';
import { useCardMenu } from '../../logic/cardMenu';
import { useMenu } from '../../logic/menu';
import { useOpenTalk } from '../../logic/talk';
import { useKit } from '../../parts/kit';
import { Packed } from '../../parts/Packed';
import { BoardHelp } from '../../features/board/BoardHelp';
import { CardLabels } from '../../features/board/CardLabels';
import { CardFile, CardProgress, PaperChoice } from '../../features/board/Papers';
import { StagePick } from '../../features/board/StagePick';
import { ReadFrom, TalkGate } from '../../features/board/TalkSources';
import { Badge, Button, Claim, Dialog, Empty, Field, IconButton, Loading, Problem } from '../components/ui';

/** What was started, what is left and what was only mentioned. */
export function BoardView({ project }: { project: Project }) {
  const { t, ago } = useI18n();
  const { Disclose } = useKit();
  const state = useBoard(project);
  const menu = useMenu();
  const entries = useCardMenu(project, state);
  const onMenu = (event: MouseEvent, card: Card) => menu.open(event, card.title, entries(card));
  const { saved, board, columns, dropped, busy } = state;
  if (saved.error && !board) return <Problem error={saved.error} onRetry={saved.reload} />;
  if (!board) return <Loading />;
  const reading = busy === 'scan';
  if (state.gate) return <TalkGate state={state} />;
  return (
    <div className="board">
      <div className="board__top">
        <Capture state={state} />
        <div className="inline">
          <p className="muted" role="status">
            {reading
              ? t('board.scanning')
              : board.scanned_at && state.sources.read.length > 0 && t('board.scanned', { count: board.talks, ago: ago(board.scanned_at) })}
          </p>
          <ReadFrom state={state.sources} />
          <PaperChoice state={state} />
          <BoardHelp />
          <Button icon={RefreshCw} busy={reading} disabled={!state.canRead} onClick={state.read}>
            {t('board.scan')}
          </Button>
          {state.summarizing ? (
            <Button icon={Square} onClick={state.stop}>
              {t('assistant.stop')}
            </Button>
          ) : (
            <Button icon={NotebookText} disabled={reading || board.talks === 0} onClick={state.summarize}>
              {t('board.summarize')}
            </Button>
          )}
        </div>
      </div>
      <div className="board__notes">
        {board.above && (
          <label className="check">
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
          <p className="muted board__hint">{t('board.summarize_hint')}</p>
        )}
        {state.summarizing && <Loading label={t('board.summarizing')} />}
        {board.overview && (
          <Claim label={t('board.by_model')}>
            <p className="prose">{board.overview.text}</p>
            {board.overview.left_out > 0 && (
              <p className="muted">{t('board.left_out', { count: board.overview.left_out })}</p>
            )}
            <Button busy={busy === 'forget'} onClick={state.forget}>
              {t('board.forget')}
            </Button>
          </Claim>
        )}
        {board.cards.length === 0 && !reading && (
          <Empty icon={NotebookPen} title={t('board.none')}>
            <p>{t('board.none_text')}</p>
          </Empty>
        )}
      </div>
      {state.sortable && <Waiting column={state.unsorted} state={state} onMenu={onMenu} />}
      <div data-tour="board-lanes">
        <Packed className="board__columns">
          {columns.map((column) => (
            <Column key={column.stage} column={column} state={state} onMenu={onMenu} />
          ))}
        </Packed>
      </div>
      {dropped.count > 0 && (
        <div className="board__dropped">
          <Disclose summary={`${t('board.stage_dropped')} ${dropped.count}`}>
            <Cards column={dropped} state={state} onMenu={onMenu} />
          </Disclose>
        </div>
      )}
      {state.card && <CardDialog key={state.card.id} project={project} card={state.card} state={state} />}
    </div>
  );
}

function Capture({ state }: { state: BoardState }) {
  const { t, ago } = useI18n();
  return (
    <form
      className="board__capture"
      onSubmit={(event) => {
        event.preventDefault();
        void state.add();
      }}
    >
      <div className="capture-line">
        <input
          ref={state.capture}
          className="input"
          value={state.typed}
          placeholder={t('board.capture')}
          aria-label={t('board.capture')}
          onChange={(event) => state.setTyped(event.target.value)}
        />
        <StagePick className="input" state={state} />
        <Button type="submit" tone="primary" icon={Plus} busy={state.busy === 'add'} disabled={!state.typed.trim()}>
          {t('board.add')}
        </Button>
      </div>
      <div role="status">
        {state.hits.length > 0 && (
          <div className="callout board__hits">
            <strong>
              <Info size={16} aria-hidden /> {t('board.hits')}
            </strong>
            <ul>
              {state.hits.map((hit) => (
                <li key={`${hit.card}${hit.at}`}>
                  <span>{hit.card ? hit.title : hit.quote}</span>
                  <span className="muted">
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

/** Above the columns. Empty, it is only a narrow place to put something back. */
function Waiting({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  const { over, area } = useCardDrop(state, 'unsorted');
  const { count } = column;
  return (
    <section
      className={`board__column board__waiting ${over ? 'board__column--over' : ''}`}
      data-empty={!count || undefined}
      aria-label={t('board.unsorted')}
      {...area}
    >
      <h2>
        {t('board.unsorted')} <span className="muted">{count}</span>
      </h2>
      <p className="muted board__empty">{t(count ? 'board.unsorted_text' : 'board.unsorted_empty')}</p>
      {count > 0 && <Cards column={column} state={state} onMenu={onMenu} />}
    </section>
  );
}

function Column({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  const { over, area } = useCardDrop(state, column.stage);
  return (
    <section
      className={`board__column ${over ? 'board__column--over' : ''}`}
      aria-label={t(`board.stage_${column.stage}`)}
      {...area}
    >
      <div className="lane-title">
        <h2>
          {t(`board.stage_${column.stage}`)} <span className="muted">{column.count}</span>
        </h2>
        <IconButton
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
  if (!column.count) return <p className="muted board__empty">{t('board.empty_stage')}</p>;
  return (
    <>
      <Packed as="ul" className="board__cards">
        {column.cards.map((card) => (
          <CardItem
            key={card.id}
            card={card}
            onOpen={() => state.open(card.id)}
            onGrab={(event) => state.grab(event, card)}
            onMenu={(event) => onMenu(event, card)}
          />
        ))}
      </Packed>
      {column.cards.length < column.count && (
        <Button tone="quiet" onClick={column.showAll}>
          {t('board.show_all', { count: column.count })}
        </Button>
      )}
    </>
  );
}

interface CardProps {
  card: Card;
  onOpen: () => void;
  onGrab: (event: DragEvent) => void;
  onMenu: (event: MouseEvent) => void;
}

function CardItem({ card, onOpen, onGrab, onMenu }: CardProps) {
  const { t, ago, dateTime } = useI18n();
  const mark = cardMark(card);
  return (
    <li draggable onDragStart={onGrab} onContextMenu={onMenu}>
      <button type="button" className="board__card" onClick={onOpen}>
        <span className="board__title">{card.title}</span>
        <CardLabels card={card} most={2} />
        <CardProgress card={card} />
        {card.note && <span className="board__note">{card.note}</span>}
        <span className="muted">
          {describeCard(card, t)} ·{' '}
          <time dateTime={card.updated_at} title={dateTime(card.updated_at)}>
            {ago(card.updated_at)}
          </time>
        </span>
        {card.origin === 'model' && <Badge tone="ai">{t('board.by_model')}</Badge>}
        {mark && <Badge>{t(`board.${mark}`)}</Badge>}
        {card.alike && (
          <span className="board__alike">
            <TriangleAlert size={14} aria-hidden />
            {t('board.alike', { title: card.alike.title, stage: t(`board.stage_${card.alike.stage}`) })}
          </span>
        )}
      </button>
    </li>
  );
}

function CardDialog({ project, card, state }: { project: Project; card: Card; state: BoardState }) {
  const talk = useOpenTalk(project);
  const { t, dateTime } = useI18n();
  const { draft, change, valid, save, drop, remove, close } = useCard(card, state);
  return (
    <Dialog
      title={t('board.card')}
      onClose={close}
      footer={
        <>
          {card.origin === 'manual' ? (
            <Button
              tone="remove"
              icon={Trash2}
              className="push-left"
              busy={state.busy === 'remove'}
              onClick={remove}
            >
              {t('board.remove')}
            </Button>
          ) : (
            card.stage !== 'dropped' && (
              <Button tone="quiet" className="push-left" onClick={drop}>
                {t('board.drop')}
              </Button>
            )
          )}
          <Button onClick={close}>{t('common.cancel')}</Button>
          <Button tone="primary" busy={state.busy === 'save'} disabled={!valid} onClick={save}>
            {t('common.save')}
          </Button>
        </>
      }
    >
      <Field label={t('board.card_title')}>
        <input className="input" value={draft.title} maxLength={200} onChange={(event) => change({ title: event.target.value })} />
      </Field>
      <Field label={t('board.card_note')}>
        <textarea
          className="input"
          rows={3}
          value={draft.note}
          maxLength={4000}
          onChange={(event) => change({ note: event.target.value })}
        />
      </Field>
      <Field label={t('board.card_stage')} hint={card.reason && t(`board.reason_${card.reason}`)}>
        <select className="input" value={draft.stage} onChange={(event) => change({ stage: event.target.value as Place })}>
          {[...placesFor(card), 'dropped' as const].map((place) => (
            <option key={place} value={place}>
              {placeName(place, t)}
            </option>
          ))}
        </select>
      </Field>
      {card.file && (
        <section className="stack board__part">
          <h3>{t('board.from_file')}</h3>
          <CardFile card={card} onLeave={close} />
        </section>
      )}
      {card.open_steps.length > 0 && (
        <section className="stack board__part">
          <h3>{t('board.open_steps')}</h3>
          <ul className="board__steps">
            {card.open_steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ul>
        </section>
      )}
      {card.sources.length > 0 && (
        <section className="stack board__part">
          <h3>{t('board.sources')}</h3>
          <ul className="board__sources">
            {card.sources.map((source) => (
              <li key={source.talk + source.quote}>
                <div>
                  <strong>{source.title || t('board.untitled')}</strong>
                  <span className="muted">
                    {AGENTS[source.agent]} · {dateTime(source.at)}
                  </span>
                  <p className="prose">{source.quote}</p>
                </div>
                <Button icon={MessageSquare} onClick={() => void talk.open(source)}>
                  {t('talk.go_on')}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </Dialog>
  );
}
