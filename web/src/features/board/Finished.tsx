import { SquareCheck } from 'lucide-react';
import type { Card } from '../../api/types';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';
import './board.css';

/** Everything that a card for old ticks stands for. */
export function Finished({ card }: { card: Card }) {
  const { t } = useI18n();
  const { names } = useKit();
  if (!card.finished.length) return null;
  return (
    <>
      <p className={names.muted}>{t('board.finished_text')}</p>
      <ul className="card-finished">
        {card.finished.map((entry, index) => (
          <li key={index}>
            <SquareCheck size={16} aria-hidden />
            <span data-copyable>
              {entry.title}
              {entry.note && <span className={names.muted}>{entry.note}</span>}
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}
