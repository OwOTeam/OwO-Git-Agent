import type { Card } from '../../api/types';
import { useI18n } from '../../i18n';
import { labelsOf, sameLabel } from '../../lib/cardLabels';
import type { Finder } from '../../logic/boardFinder';
import { useKit } from '../../parts/kit';
import './board.css';

interface Props {
  card: Card;
  most?: number;
  /** With it, a click on a label shows only the cards that have it. */
  finder?: Finder;
}

/**
 * Labels, and how important the card is. The exclamation marks stay beside the
 * colour: not everybody sees it.
 */
export function CardLabels({ card, most = Infinity, finder }: Props) {
  const { t } = useI18n();
  const { names } = useKit();
  const { labels, own } = labelsOf(card);
  if (!labels.length && !own) return null;
  const rest = labels.slice(most);
  return (
    <span className="card-labels">
      {own > 0 && (
        <span className="card-label" data-weight={own} role="img" aria-label={t(`board.weight_${own}`)} title={t(`board.weight_${own}`)}>
          <b>{'!'.repeat(own)}</b>
        </span>
      )}
      {labels.slice(0, most).map(({ name, weight }) => {
        const inside = (
          <>
            {weight > 0 && <b title={t(`board.weight_${weight}`)}>{'!'.repeat(weight)}</b>}
            <span>{name}</span>
          </>
        );
        if (!finder) {
          return (
            <span key={name} className="card-label" data-weight={weight}>
              {inside}
            </span>
          );
        }
        const on = finder.conditions.some((one) => one.kind === 'label' && sameLabel(one.value, name));
        return (
          <button
            key={name}
            type="button"
            className="card-label"
            data-weight={weight}
            aria-pressed={on}
            title={t(on ? 'board.label_off' : 'board.label_on', { label: name })}
            onClick={() => finder.toggle({ kind: 'label', value: name })}
          >
            {inside}
          </button>
        );
      })}
      {rest.length > 0 && (
        <span className={names.muted} title={rest.map(({ name }) => name).join('\n')}>
          +{rest.length}
        </span>
      )}
    </span>
  );
}
