import { BellDot, Info, NotebookPen, NotebookText, Plus, RefreshCw, Square, TriangleAlert } from 'lucide-react';
import type { DragEvent, MouseEvent } from 'react';
import type { Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { cardMark, cardTitle, describeCard, useBoard, type BoardState } from '../../logic/board';
import { useCardDrop } from '../../logic/cardDrag';
import { useCardMenu } from '../../logic/cardMenu';
import { useMenu } from '../../logic/menu';
import { useKit } from '../../parts/kit';
import { Packed } from '../../parts/Packed';
import { Archive } from '../../features/board/Archive';
import { BoardHelp } from '../../features/board/BoardHelp';
import { CardLabels } from '../../features/board/CardLabels';
import { DropNote } from '../../features/board/DropNote';
import { CardProgress, PaperChoice } from '../../features/board/Papers';
import { StagePick } from '../../features/board/StagePick';
import { ReadFrom, TalkGate } from '../../features/board/TalkSources';
import { Badge, Button, Claim, Empty, IconButton, Loading, Problem } from '../components/ui';
import { CardDialog } from './CardDialog';

/** What was started, what is left and what was only mentioned. */
export function BoardView({ project }: { project: Project }) {
  const { t, ago } = useI18n();
  const { Disclose } = useKit();
  const state = useBoard(project);
  const menu = useMenu();
  const entries = useCardMenu(project, state);
  const onMenu = (event: MouseEvent, card: Card) => menu.open(event, cardTitle(card, t), entries(card));
  const { saved, board, columns, archived, dropped, busy } = state;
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
      <div>
        <div data-tour="board-lanes">
          <Packed className="board__columns">
            {columns.map((column) => (
              <Column key={column.stage} column={column} state={state} onMenu={onMenu} />
            ))}
          </Packed>
        </div>
        {board.cards.length > 0 && (
          <Archive state={state}>
            <Cards column={archived} state={state} onMenu={onMenu} />
          </Archive>
        )}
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
  const { over, refusal, area } = useCardDrop(state, 'unsorted');
  const { count } = column;
  return (
    <section
      className={`board__column board__waiting drop-target ${over ? 'board__column--over' : ''}`}
      data-empty={!count || undefined}
      aria-label={t('board.unsorted')}
      {...area}
    >
      <h2>
        {t('board.unsorted')} <span className="muted">{count}</span>
      </h2>
      <p className="muted board__empty">{t(count ? 'board.unsorted_text' : 'board.unsorted_empty')}</p>
      {count > 0 && <Cards column={column} state={state} onMenu={onMenu} />}
      <DropNote refusal={refusal} />
    </section>
  );
}

function Column({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  const { over, refusal, area } = useCardDrop(state, column.stage);
  return (
    <section
      className={`board__column drop-target ${over ? 'board__column--over' : ''}`}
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
      <DropNote refusal={refusal} />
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
            onRelease={state.release}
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
  onRelease: () => void;
  onMenu: (event: MouseEvent) => void;
}

function CardItem({ card, onOpen, onGrab, onRelease, onMenu }: CardProps) {
  const { t, ago, dateTime } = useI18n();
  const { Tag } = useKit();
  const mark = cardMark(card);
  return (
    <li draggable onDragStart={onGrab} onDragEnd={onRelease} onContextMenu={onMenu}>
      <button type="button" className="board__card" onClick={onOpen}>
        <span className="board__title">{cardTitle(card, t)}</span>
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
        {card.news && (
          <Tag tone="active" icon={BellDot}>
            {t('board.news')}
          </Tag>
        )}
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
