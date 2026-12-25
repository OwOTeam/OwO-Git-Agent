import { CircleSlash } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { Refusal } from '../../lib/places';
import './board.css';

/** Over a part of the board, while a card is held above it that cannot go there. */
export function DropNote({ refusal }: { refusal: Refusal | null }) {
  const { t } = useI18n();
  return (
    <div className="drop-note" role="status">
      {refusal && (
        <span>
          <CircleSlash size={18} aria-hidden />
          {t(`board.refuse_${refusal}`)}
        </span>
      )}
    </div>
  );
}
