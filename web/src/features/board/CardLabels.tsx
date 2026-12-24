import type { Card } from '../../api/types';
import { useKit } from '../../parts/kit';
import './board.css';

/** What the mark of a card says besides the state: `backend` in `[WIP-backend]`. */
export function CardLabels({ card, most = Infinity }: { card: Card; most?: number }) {
  const { Tag, names } = useKit();
  if (!card.labels.length) return null;
  const rest = card.labels.slice(most);
  return (
    <span className="card-labels">
      {card.labels.slice(0, most).map((label) => (
        <Tag key={label}>{label}</Tag>
      ))}
      {rest.length > 0 && (
        <span className={names.muted} title={rest.join('\n')}>
          +{rest.length}
        </span>
      )}
    </span>
  );
}
