import { Copy, FileText, FolderInput, FolderOpen, HardDrive, MessageSquare } from 'lucide-react';
import { api } from '../../api/client';
import type { Card } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENTS } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { keptIn, talkName, type Kept } from '../../logic/cardWords';
import { useCopy } from '../../logic/copy';
import { useAction } from '../../logic/shell';
import { canMove } from '../../logic/storing';
import { useKit } from '../../parts/kit';
import { CardFile } from './Papers';
import './board.css';

const ICONS: Record<Kept, typeof FileText> = { file: FileText, program: HardDrive, talk: MessageSquare };

/** In the quiet line of a card: a file of the project, this program, or only a conversation. */
export function KeptMark({ card }: { card: Card }) {
  const { t } = useI18n();
  const kept = keptIn(card);
  const Icon = ICONS[kept];
  return (
    <span className="card-kept">
      <Icon size={14} aria-hidden />
      {t(`board.kept_${kept}`)}
    </span>
  );
}

/** In the window of a card: the exact place, and the way there. */
export function CardPlace({ card, state, onLeave }: { card: Card; state: BoardState; onLeave: () => void }) {
  const { t } = useI18n();
  const { names } = useKit();
  const kept = keptIn(card);
  if (kept === 'file') return <CardFile card={card} onLeave={onLeave} />;
  if (kept === 'program') return <InProgram card={card} state={state} onLeave={onLeave} />;
  const talks = [...new Map(card.sources.map((source) => [source.talk, source])).values()];
  return (
    <div className="card-place">
      {talks.slice(0, 3).map((source) => (
        <strong key={source.talk} className="break-anywhere">
          {t('board.kept_talk_of', { agent: AGENTS[source.agent], title: talkName(source, t) })}
        </strong>
      ))}
      <span className={names.muted}>{t('board.kept_talk_text')}</span>
    </div>
  );
}

function InProgram({ card, state, onLeave }: { card: Card; state: BoardState; onLeave: () => void }) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { busy, run } = useAction();
  const copy = useCopy();
  const path = state.board?.kept_in ?? '';
  return (
    <div className="card-place">
      <span className={names.muted}>{t('board.kept_program_text')}</span>
      <span className={`break-anywhere ${names.mono}`} data-copyable>
        {path}
      </span>
      <div className="card-place__row">
        <Button icon={Copy} onClick={() => void copy(path)}>
          {t('board.kept_copy')}
        </Button>
        <Button icon={FolderOpen} busy={busy === 'folder'} onClick={() => void run('folder', () => api.post('/folders/boards/open'))}>
          {t('settings.folder_button')}
        </Button>
        {canMove(card) && (
          <Button
            icon={FolderInput}
            onClick={() => {
              onLeave();
              state.storing.move([card.id]);
            }}
          >
            {t('storing.move')}
          </Button>
        )}
      </div>
    </div>
  );
}
