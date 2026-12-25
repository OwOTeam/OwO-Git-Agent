import { BellDot, NotebookPen, Plus, RefreshCw, TriangleAlert } from 'lucide-react';
import type { DragEvent, MouseEvent } from 'react';
import type { Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { cardMark, cardTitle, describeCard, useBoard, type BoardState } from '../../logic/board';
import { useCardDrop } from '../../logic/cardDrag';
import { useCardMenu } from '../../logic/cardMenu';
import { useMenu } from '../../logic/menu';
import { Packed } from '../../parts/Packed';
import { useKit } from '../../parts/kit';
import { Archive } from '../../features/board/Archive';
import { BoardHelp } from '../../features/board/BoardHelp';
import { CardLabels } from '../../features/board/CardLabels';
import { DropNote } from '../../features/board/DropNote';
import { CardProgress, PaperChoice } from '../../features/board/Papers';
import { StagePick } from '../../features/board/StagePick';
import { ReadFrom, TalkGate } from '../../features/board/TalkSources';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { CardPanel } from './CardPanel';
import { Btn, Disclose, Empty, Icon, IconBtn, Loading, Problem, Statement } from '../kit';

/** What was started, what is left and what was only mentioned. */
export function BoardPane({ project }: { project: Project }) {
  const { t } = useI18n();
  const { asking } = useFrame();
  const state = useBoard(project);
  const menu = useMenu();
  const entries = useCardMenu(project, state);
  const onMenu = (event: MouseEvent, card: Card) => menu.open(event, cardTitle(card, t), entries(card));
  const { saved, board, archived, dropped } = state;
  const stages = board && !state.gate && (
    <div className="board">
      {state.sortable && <Waiting column={state.unsorted} state={state} onMenu={onMenu} />}
      <div>
        <div data-tour="board-lanes">
          <Packed className="lanes">
            {state.columns.map((column) => (
              <Lane key={column.stage} column={column} state={state} onMenu={onMenu} />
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
            {board && (state.gate ? <TalkGate state={state} /> : <Head state={state} />)}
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
      <div className="row">
        <Btn icon={RefreshCw} busy={reading} disabled={!state.canRead} onClick={state.read}>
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
            : board.scanned_at && state.sources.read.length > 0 && t('board.scanned', { count: board.talks, ago: ago(board.scanned_at) })}
        </span>
        <ReadFrom state={state.sources} />
        <PaperChoice state={state} />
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
      {board.cards.length === 0 && !reading && (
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

/** Above the columns. Empty, it is only a narrow place to put something back. */
function Waiting({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  const { over, refusal, area } = useCardDrop(state, 'unsorted');
  const { count } = column;
  return (
    <section
      className="lane-box waiting drop-target"
      data-over={over || undefined}
      data-empty={!count || undefined}
      aria-label={t('board.unsorted')}
      {...area}
    >
      <h2>
        {t('board.unsorted')} <span className="muted">{count}</span>
      </h2>
      <p className="small muted">{t(count ? 'board.unsorted_text' : 'board.unsorted_empty')}</p>
      {count > 0 && <Cards column={column} state={state} onMenu={onMenu} />}
      <DropNote refusal={refusal} />
    </section>
  );
}

function Lane({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  const { over, refusal, area } = useCardDrop(state, column.stage);
  return (
    <section
      className="lane-box drop-target"
      data-over={over || undefined}
      aria-label={t(`board.stage_${column.stage}`)}
      {...area}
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
      <DropNote refusal={refusal} />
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
            onGrab={(event) => state.grab(event, card)}
            onRelease={state.release}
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
  onGrab: (event: DragEvent) => void;
  onRelease: () => void;
  onMenu: (event: MouseEvent) => void;
}

function Ticket({ card, onOpen, onGrab, onRelease, onMenu }: CardProps) {
  const { t, ago, dateTime } = useI18n();
  const { Tag } = useKit();
  const mark = cardMark(card);
  return (
    <li draggable onDragStart={onGrab} onDragEnd={onRelease} onContextMenu={onMenu}>
      <button type="button" className="ticket" onClick={onOpen}>
        <strong>{cardTitle(card, t)}</strong>
        <CardLabels card={card} most={2} />
        <CardProgress card={card} />
        {card.note && <span className="ticket-note">{card.note}</span>}
        <span className="small muted">
          {describeCard(card, t)} ·{' '}
          <time dateTime={card.updated_at} title={dateTime(card.updated_at)}>
            {ago(card.updated_at)}
          </time>
        </span>
        {card.origin === 'model' && <span className="tag inf">≈ {t('board.by_model')}</span>}
        {mark && <span className="tag open">{t(`board.${mark}`)}</span>}
        {card.news && <Tag tone="active" icon={BellDot}>{t('board.news')}</Tag>}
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
