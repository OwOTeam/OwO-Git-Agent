import { NotebookText, RefreshCw, Square } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { PARTS, type BoardPart } from '../../logic/boardParts';
import { Tick } from '../../parts/Tick';
import { useKit } from '../../parts/kit';
import { useTabRow } from '../../parts/useTabRow';
import { WaitingTasks } from '../tasks/WaitingTasks';
import { BoardHelp } from './BoardHelp';
import { NamingButton } from './Naming';
import { PaperChoice } from './Papers';
import { ReadFrom } from './TalkSources';
import { TrashButton } from './Trash';
import './board.css';

/** The first line: the parts of the board, and at its end, in the same place for all of them, what they were read from. */
export function BoardLine({ state, waiting }: { state: BoardState; waiting: number }) {
  const { t, ago } = useI18n();
  const { names } = useKit();
  const { board, parts } = state;
  const readFrom = board && !state.gate && (
    <div className="board-line__read">
      {parts.part === 'cards' && (
        <span className={names.muted} role="status">
          {state.busy === 'scan'
            ? t('board.scanning')
            : board.scanned_at && state.sources.read.length > 0 && t('board.scanned', { count: board.talks, ago: ago(board.scanned_at) })}
        </span>
      )}
      <ReadFrom state={state.sources} />
    </div>
  );
  return <PartSwitch value={parts.part} onChange={parts.show} waiting={waiting} readFrom={readFrom} />;
}

export function PartSwitch({ value, onChange, waiting = 0, readFrom }: {
  value: BoardPart; onChange: (part: BoardPart) => void; waiting?: number; readFrom?: ReactNode;
}) {
  const { t } = useI18n();
  const { Views } = useKit();
  const row = useTabRow(value);
  return (
    <div className="board-line">
      <div ref={row} className="board-parts" data-tour="board-parts">
        <Views label={t('talks.parts')} value={value}
          options={PARTS.map((part) => ({
            id: part,
            tour: `board-part-${part}`,
            label: part === 'tasks' ? <>{t('tab.tasks')}<WaitingTasks count={waiting} /></> : t(`talks.part_${part}`),
            description: part === 'tasks' && waiting ? t('task.waiting_count', { count: waiting }) : undefined,
          }))}
          onChange={(part) => onChange(part as BoardPart)} />
      </div>
      {readFrom}
    </div>
  );
}

/** What helps with the cards stands at the start of the line, what fills the board at its end. */
export function BoardTools({ project, state }: { project: Project; state: BoardState }) {
  const { t } = useI18n();
  const { Button, IconButton } = useKit();
  const reading = state.busy === 'scan';
  return (
    <div className="board-tools__line">
      <div className="board-tools__help quiet-buttons">
        <PaperChoice state={state} />
        <NamingButton project={project} state={state} />
        <TrashButton state={state} />
        <BoardHelp />
      </div>
      <div className="board-tools__fill">
        <IconButton icon={RefreshCw} label={t('board.scan')} busy={reading} disabled={!state.canRead} onClick={state.read} />
        {state.completion && <Complete {...state.completion} />}
        {state.summarizing ? (
          <Button kind="caution" icon={Square} onClick={state.stop}>
            {t('assistant.stop')}
          </Button>
        ) : (
          <Button icon={NotebookText} disabled={reading || state.board!.talks === 0} onClick={state.summarize}>
            {t('board.summarize')}
          </Button>
        )}
      </div>
    </div>
  );
}

/** One decision for dragging, the menu and the card window. */
function Complete({ file, line, choose }: NonNullable<BoardState['completion']>) {
  const { t } = useI18n();
  const { Button, Window, names } = useKit();
  const [action, select] = useState<'tick' | 'move'>('tick');
  const cancel = () => choose(null);
  const name = file.slice(file.lastIndexOf('/') + 1);
  return (
    <Window
      title={t('board.tick_title')}
      stays
      onClose={cancel}
      footer={
        <>
          <Button first onClick={cancel}>{t('common.cancel')}</Button>
          <Button kind="primary" onClick={() => choose(action)}>
            {action === 'tick' ? t('board.tick_and_move', { file: name }) : t('board.tick_move')}
          </Button>
        </>
      }
    >
      <p className="break-anywhere">{t('board.tick_at', { file, line })}</p>
      {(['tick', 'move'] as const).map((id) => (
        <label className={names.check} key={id}>
          <Tick type="radio" name="completion" checked={action === id} onChange={() => select(id)} />
          {t(`board.tick_${id}`)}
        </label>
      ))}
    </Window>
  );
}
