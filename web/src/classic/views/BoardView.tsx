import { BellDot, Info, NotebookPen, NotebookText, Plus, RefreshCw, Square, TriangleAlert } from 'lucide-react';
import type { MouseEvent } from 'react';
import type { Board, Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { countOf } from '../../lib/boardSearch';
import type { Beside } from '../../lib/dropPlace';
import { useBoard, type BoardState } from '../../logic/board';
import { useCardDrop } from '../../logic/cardDrag';
import { useCardMenu } from '../../logic/cardMenu';
import { cardMark, cardTitle } from '../../logic/cardWords';
import { useMenu } from '../../logic/menu';
import { useKit } from '../../parts/kit';
import { part } from '../../parts/part';
import { Packed } from '../../parts/Packed';
import { Archive } from '../../features/board/Archive';
import { BoardHelp } from '../../features/board/BoardHelp';
import { CardAdvice, CardFrame, Marked } from '../../features/board/CardFrame';
import { CardLine } from '../../features/board/CardLine';
import { CardLabels } from '../../features/board/CardLabels';
import { MarkWindow } from '../../features/board/CardMarks';
import { CardGroups, ClaimWindow } from '../../features/board/CardWorkers';
import { Conversations, PartSwitch } from '../../features/board/Conversations';
import { DropNote } from '../../features/board/DropNote';
import { FindCards } from '../../features/board/FindCards';
import { CardProgress, PaperChoice } from '../../features/board/Papers';
import { StagePick } from '../../features/board/StagePick';
import { AwayNote, MoveWindow, StorePanel, StorePick } from '../../features/board/Storing';
import { ReadFrom, TalkGate } from '../../features/board/TalkSources';
import { NamingButton } from '../../features/board/Naming';
import { TrashButton } from '../../features/board/Trash';
import { Badge, Button, Claim, Empty, IconButton, Loading, Problem } from '../components/ui';
import { CardDialog } from './CardDialog';

const Desks = part(() => import('../../features/desks/Desks'));

/** What was started, what is left and what was only mentioned. */
export function BoardView({ project }: { project: Project }) {
  const { t } = useI18n();
  const state = useBoard(project);
  const menu = useMenu();
  const entries = useCardMenu(project, state);
  const onMenu = (event: MouseEvent, card: Card) => menu.open(event, cardTitle(card, t), entries(card));
  const { saved, board } = state;
  if (saved.error && !board) return <Problem error={saved.error} onRetry={saved.reload} />;
  if (!board) return <Loading />;
  if (state.gate) return <TalkGate state={state} />;
  return (
    <div className="board">
      <PartSwitch state={state} />
      {state.parts.part === 'cards' && <Stages project={project} board={board} state={state} onMenu={onMenu} />}
      {state.parts.part === 'talks' && <Conversations project={project} state={state} />}
      {state.parts.part === 'desks' && <Desks project={project} state={state} />}
      {state.card && <CardDialog key={state.cardKey} project={project} card={state.card} state={state} />}
      {state.marking && <MarkWindow key={state.markingKey} card={state.marking} state={state} />}
      <ClaimWindow project={project} state={state} />
      <MoveWindow project={project} state={state} />
    </div>
  );
}

interface StagesProps {
  project: Project;
  board: Board;
  state: BoardState;
  onMenu: ColumnProps['onMenu'];
}

function Stages({ project, board, state, onMenu }: StagesProps) {
  const { t, ago } = useI18n();
  const { Disclose } = useKit();
  const { columns, archived, dropped, busy } = state;
  const reading = busy === 'scan';
  const { active, found } = state.finder;
  return (
    <>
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
          <NamingButton project={project} state={state} />
          <TrashButton state={state} />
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
        <AwayNote state={state} />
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
      {board.cards.length > 0 && <FindCards state={state} />}
      {(active ? state.unsorted.count > 0 : state.sortable) && <Waiting column={state.unsorted} state={state} onMenu={onMenu} />}
      <div hidden={found?.size === 0}>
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
          <Disclose open={active} summary={`${t('board.stage_dropped')} ${dropped.count}`}>
            <Cards column={dropped} state={state} onMenu={onMenu} />
          </Disclose>
        </div>
      )}
    </>
  );
}

function Capture({ state }: { state: BoardState }) {
  const { t, ago } = useI18n();
  return (
    <form
      className="board__capture capture"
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
        <StorePick className="input" state={state} />
        <Button type="submit" tone="primary" icon={Plus} busy={state.busy === 'add' || state.busy === 'store'} disabled={!state.typed.trim() || !state.storing.ready}>
          {t('board.add')}
        </Button>
      </div>
      <StorePanel state={state} />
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
  /** The gap that a held card would go into. */
  beside?: Beside | null;
  onMenu: (event: MouseEvent, card: Card) => void;
}

/** Above the columns. Empty, it is only a narrow place to put something back. */
function Waiting({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  const { over, refusal, beside, area } = useCardDrop(state, 'unsorted');
  const { count } = column;
  return (
    <section
      className={`board__column board__waiting drop-target ${over ? 'board__column--over' : ''}`}
      data-empty={!count || undefined}
      aria-label={t('board.unsorted')}
      {...area}
    >
      <h2>
        {t('board.unsorted')} <span className="muted">{countOf(column)}</span>
      </h2>
      <p className="muted board__empty">{t(count ? 'board.unsorted_text' : 'board.unsorted_empty')}</p>
      {count > 0 && <Cards column={column} state={state} beside={beside} onMenu={onMenu} />}
      <DropNote refusal={refusal} />
    </section>
  );
}

function Column({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  const { over, refusal, beside, area } = useCardDrop(state, column.stage);
  return (
    <section
      className={`board__column drop-target ${over ? 'board__column--over' : ''}`}
      aria-label={t(`board.stage_${column.stage}`)}
      {...area}
    >
      <div className="lane-title">
        <h2>
          {t(`board.stage_${column.stage}`)} <span className="muted">{countOf(column)}</span>
        </h2>
        <IconButton
          icon={Plus}
          label={t('board.add_to', { stage: t(`board.stage_${column.stage}`) })}
          onClick={() => state.addTo(column.stage)}
        />
      </div>
      <Cards column={column} state={state} beside={beside} onMenu={onMenu} />
      <DropNote refusal={refusal} />
    </section>
  );
}

function Cards({ column, state, beside = null, onMenu }: ColumnProps) {
  const { t } = useI18n();
  if (!column.count) return <p className="muted board__empty">{t('board.empty_stage')}</p>;
  return (
    <>
      <CardGroups cards={column.cards} state={state}>
        {(cards) => (
          <Packed as="ul" className="board__cards">
            {cards.map((card) => (
              <CardFrame key={card.id} className="board__card" card={card} state={state} beside={beside} onMenu={onMenu}>
                <CardItem card={card} state={state} />
              </CardFrame>
            ))}
          </Packed>
        )}
      </CardGroups>
      {column.cards.length < column.count && (
        <Button tone="quiet" onClick={column.showAll}>
          {t('board.show_all', { count: column.count })}
        </Button>
      )}
    </>
  );
}

function CardItem({ card, state }: { card: Card; state: BoardState }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  const mark = cardMark(card);
  const { words } = state.finder;
  return (
    <>
      <CardLabels card={card} most={2} finder={state.finder} />
      <CardProgress card={card} />
      {card.note && (
        <span className="board__note">
          <Marked text={card.note} words={words} />
        </span>
      )}
      <CardAdvice card={card} state={state} />
      <CardLine card={card} state={state} />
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
    </>
  );
}
