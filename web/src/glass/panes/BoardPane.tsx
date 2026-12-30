import { BellDot, NotebookPen, Plus, TriangleAlert } from 'lucide-react';
import type { MouseEvent } from 'react';
import { CodeText } from '../../features/code';
import type { Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { countOf } from '../../lib/boardSearch';
import type { Beside } from '../../lib/dropPlace';
import { useBoard, type BoardState } from '../../logic/board';
import { useCardDrop } from '../../logic/cardDrag';
import { cardMark } from '../../logic/cardWords';
import { Packed } from '../../parts/Packed';
import { useKit } from '../../parts/kit';
import { part } from '../../parts/part';
import { Tick } from '../../parts/Tick';
import { Archive } from '../../features/board/Archive';
import { BoardLine, BoardTools } from '../../features/board/BoardTools';
import { CardAdvice, CardFrame, Marked, useBoardMenu } from '../../features/board/CardFrame';
import { CardLine } from '../../features/board/CardLine';
import { CardLabels } from '../../features/board/CardLabels';
import { MarkWindow } from '../../features/board/CardMarks';
import { CardGroups, ClaimWindow } from '../../features/board/CardWorkers';
import { Conversations } from '../../features/board/Conversations';
import { DropNote } from '../../features/board/DropNote';
import { FindCards } from '../../features/board/FindCards';
import { Fork } from '../../features/board/Fork';
import { LanePreview, useLanes } from '../../features/board/Lanes';
import { CardProgress } from '../../features/board/Papers';
import { StagePick } from '../../features/board/StagePick';
import { AwayNote, MoveWindow, StorePanel, StorePick } from '../../features/board/Storing';
import { TalkGate } from '../../features/board/TalkSources';
import { TrashNews } from '../../features/board/TrashNews';
import type { BoardParts } from '../../logic/boardParts';
import { tasksWaiting, type TaskList } from '../../logic/taskList';
import { useTaskPanes } from '../../features/tasks/TasksView';
import { CardPanel } from './CardPanel';
import { Btn, Disclose, Empty, Icon, IconBtn, Loading, Problem, Statement } from '../kit';

const Desks = part(() => import('../../features/desks/Desks'));

/** What was started, what is left and what was only mentioned. */
export function BoardPane({ project, parts, taskList, onChanged }: {
  project: Project; parts: BoardParts; taskList: TaskList; onChanged: () => Promise<void>;
}) {
  const { t } = useI18n();
  const state = useBoard(project, parts, taskList);
  const { Panes } = useKit();
  const onTasks = parts.part === 'tasks';
  const taskPanes = useTaskPanes(project, taskList, onTasks, onChanged);
  const lanes = useLanes(state.holding);
  const onMenu = useBoardMenu(project, state);
  const { saved, board, archived, dropped } = state;
  const { active, found } = state.finder;
  const stages = board && !state.gate && (
    <div className="board">
      {board.cards.length > 0 && <FindCards state={state} />}
      {(active ? state.unsorted.count > 0 : state.sortable) && <Waiting column={state.unsorted} state={state} onMenu={onMenu} />}
      {board.cards.length > 0 && (
        <div hidden={found?.size === 0}>
          <div ref={lanes} data-tour="board-lanes">
            <Packed className="lanes">
              {state.columns.map((column) => (
                <Lane key={column.stage} column={column} state={state} onMenu={onMenu} />
              ))}
            </Packed>
          </div>
          <Archive state={state}>
            <Cards column={archived} state={state} onMenu={onMenu} />
          </Archive>
        </div>
      )}
      {dropped.count > 0 && (
        <Disclose open={active} summary={`${t('board.stage_dropped')} ${dropped.count}`}>
          <Cards column={dropped} state={state} onMenu={onMenu} />
        </Disclose>
      )}
    </div>
  );
  const ready = board && !state.gate;
  const left = (
    <>
      {saved.error && !board && <Problem error={saved.error} onRetry={saved.reload} />}
      {saved.loading && !board && <Loading />}
      {board && state.gate && <TalkGate state={state} />}
      {ready && parts.part === 'cards' && <><Head project={project} state={state} />{stages}</>}
      {ready && parts.part === 'talks' && <Conversations project={project} state={state} />}
      {ready && parts.part === 'desks' && <Desks project={project} state={state} />}
    </>
  );
  return (
    <>
      <Panes head={<BoardLine state={state} waiting={tasksWaiting(taskList.data)} />} {...(onTasks ? taskPanes : { left })} />
      {ready && (
        <>
          {state.card && <CardPanel key={state.cardKey} project={project} card={state.card} state={state} />}
          {state.marking && <MarkWindow key={state.markingKey} card={state.marking} state={state} />}
          <ClaimWindow project={project} state={state} />
          <MoveWindow project={project} state={state} />
        </>
      )}
    </>
  );
}

function Head({ project, state }: { project: Project; state: BoardState }) {
  const { t } = useI18n();
  const { busy } = state;
  const board = state.board!;
  const reading = busy === 'scan';
  const empty = board.cards.length === 0;
  return (
    <div className="board-head">
      {empty && !reading && (
        <Empty icon={NotebookPen} title={t('board.none')}>
          <p className="muted">{t('board.empty_sources')}</p>
        </Empty>
      )}
      <Capture state={state} />
      {empty && <LanePreview />}
      <BoardTools project={project} state={state} />
      {board.above && (
        <label className="pick">
          <Tick
            type="checkbox"
            checked={board.above.used}
            busy={reading}
            onChange={(event) => state.scan(event.target.checked)}
          />
          {t('board.above', { folder: board.above.folder, count: board.above.talks })}
        </label>
      )}
      {board.talks > 0 && !board.overview && !state.summarizing && (
        <p className="small muted">{t('board.summarize_hint')}</p>
      )}
      <TrashNews state={state} />
      <AwayNote state={state} />
      {state.summarizing && <Loading label={t('board.summarizing')} />}
      {board.overview && (
        <Statement from="inf">
          <p className="prose">{board.overview.text}</p>
          {board.overview.left_out > 0 && (
            <p className="small muted">{t('board.left_out', { count: board.overview.left_out })}</p>
          )}
          <Btn small kind="remove" busy={busy === 'forget'} onClick={state.forget}>
            {t('board.forget')}
          </Btn>
        </Statement>
      )}
    </div>
  );
}

function Capture({ state }: { state: BoardState }) {
  const { t, ago } = useI18n();
  return (
    <form
      className="stack capture"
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
        <StorePick className="inp" state={state} />
        <Btn type="submit" icon={Plus} busy={state.busy === 'add' || state.busy === 'store'} disabled={!state.typed.trim() || !state.storing.ready}>
          {t('board.add')}
        </Btn>
      </div>
      <StorePanel state={state} />
      <div role="status">
        {state.hits.length > 0 && (
          <div className="hits">
            <strong className="small">{t('board.hits')}</strong>
            <ul>
              {state.hits.map((hit) => (
                <li key={`${hit.card}${hit.at}`}>
                  <span><CodeText text={hit.card ? hit.title : hit.quote} inline /></span>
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
      className="lane-box waiting drop-target"
      data-over={over || undefined}
      data-empty={!count || undefined}
      aria-label={t('board.unsorted')}
      {...area}
    >
      <h2>
        {t('board.unsorted')} <span className="muted">{countOf(column)}</span>
      </h2>
      <p className="small muted">{t(count ? 'board.unsorted_text' : 'board.unsorted_empty')}</p>
      {count > 0 && <Cards column={column} state={state} beside={beside} onMenu={onMenu} />}
      <DropNote refusal={refusal} />
    </section>
  );
}

function Lane({ column, state, onMenu }: ColumnProps) {
  const { t } = useI18n();
  const { over, refusal, beside, area } = useCardDrop(state, column.stage);
  return (
    <section
      className="lane-box drop-target"
      data-over={over || undefined}
      aria-label={t(`board.stage_${column.stage}`)}
      {...area}
    >
      <div className="lane-title">
        <h2>
          {t(`board.stage_${column.stage}`)} <span className="muted">{countOf(column)}</span>
        </h2>
        <IconBtn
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
  if (!column.count) return <p className="small muted">{t('board.empty_stage')}</p>;
  return (
    <>
      <CardGroups cards={column.cards} state={state}>
        {(cards) => (
          <Packed as="ul" flock="board" className="tickets">
            {cards.map((card) => (
              <CardFrame key={card.id} className="ticket" card={card} state={state} beside={beside} onMenu={onMenu}>
                <Ticket card={card} state={state} />
              </CardFrame>
            ))}
          </Packed>
        )}
      </CardGroups>
      {column.cards.length < column.count && (
        <Btn small kind="quiet" onClick={column.showAll}>
          {t('board.show_all', { count: column.count })}
        </Btn>
      )}
    </>
  );
}

function Ticket({ card, state }: { card: Card; state: BoardState }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  const mark = cardMark(card);
  const { words } = state.finder;
  return (
    <>
      <CardLabels card={card} most={2} finder={state.finder} />
      <CardProgress card={card} />
      {card.note && (
        <span className="ticket-note">
          <Marked text={card.note} words={words} />
        </span>
      )}
      <CardAdvice card={card} state={state} />
      <CardLine card={card} state={state} />
      <Fork card={card} state={state} />
      {card.origin === 'model' && <span className="tag inf">≈ {t('board.by_model')}</span>}
      {mark && <span className="tag open">{t(`board.${mark}`)}</span>}
      {card.news && <Tag tone="active" icon={BellDot}>{t('board.news')}</Tag>}
      {card.alike && (
        <span className="alike small">
          <Icon of={TriangleAlert} />
          <span>{t('board.alike', { title: card.alike.title, stage: t(`board.stage_${card.alike.stage}`) })}</span>
        </span>
      )}
    </>
  );
}
