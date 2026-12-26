import { Split } from 'lucide-react';
import type { Card } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { talkName } from '../../logic/cardWords';
import './board.css';

/** Another conversation began with a copy of this one. Leads to where it went its own way. */
export function Fork({ card, state }: { card: Card; state: BoardState }) {
  const { t } = useI18n();
  const { fork } = card;
  if (!fork) return null;
  return (
    <span className="card-fork">
      <Split size={14} aria-hidden />
      <button type="button" className="card-source" onClick={() => state.readWords(fork)}>
        {t('board.fork', { title: talkName(fork, t) })}
      </button>
    </span>
  );
}
