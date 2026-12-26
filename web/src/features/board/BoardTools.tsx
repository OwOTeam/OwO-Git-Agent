import { NotebookText, RefreshCw, Square } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { useKit } from '../../parts/kit';
import { BoardHelp } from './BoardHelp';
import { PartSwitch } from './Conversations';
import { NamingButton } from './Naming';
import { PaperChoice } from './Papers';
import { ReadFrom } from './TalkSources';
import { TrashButton } from './Trash';
import './board.css';

/** The first line: the parts of the board, and at its end, in the same place for all of them, what they were read from. */
export function BoardLine({ state }: { state: BoardState }) {
  const { t, ago } = useI18n();
  const { names } = useKit();
  const board = state.board!;
  return (
    <div className="board-line">
      <PartSwitch state={state} />
      <div className="board-line__read">
        {state.parts.part === 'cards' && (
          <span className={names.muted} role="status">
            {state.busy === 'scan'
              ? t('board.scanning')
              : board.scanned_at && state.sources.read.length > 0 && t('board.scanned', { count: board.talks, ago: ago(board.scanned_at) })}
          </span>
        )}
        <ReadFrom state={state.sources} />
      </div>
    </div>
  );
}

/** What helps with the cards stands at the start of the line, what fills the board at its end. */
export function BoardTools({ project, state }: { project: Project; state: BoardState }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const reading = state.busy === 'scan';
  return (
    <div className="board-tools">
      <div className="board-tools__line">
        <div className="board-tools__help">
          <PaperChoice state={state} />
          <NamingButton project={project} state={state} />
          <TrashButton state={state} />
          <BoardHelp />
        </div>
        <div className="board-tools__fill">
          <Button icon={RefreshCw} busy={reading} disabled={!state.canRead} onClick={state.read}>
            {t('board.scan')}
          </Button>
          {state.summarizing ? (
            <Button icon={Square} onClick={state.stop}>
              {t('assistant.stop')}
            </Button>
          ) : (
            <Button icon={NotebookText} disabled={reading || state.board!.talks === 0} onClick={state.summarize}>
              {t('board.summarize')}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
