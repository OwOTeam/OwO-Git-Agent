import { CircleSlash, Trash2 } from 'lucide-react';
import type { MouseEvent, ReactNode } from 'react';
import type { Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { pieces } from '../../lib/boardSearch';
import type { Beside } from '../../lib/dropPlace';
import type { BoardState } from '../../logic/board';
import { useCardMenu } from '../../logic/cardMenu';
import { useMenu } from '../../logic/menu';
import { sideOf } from '../../logic/cardDrag';
import { cardTitle, whereFound } from '../../logic/cardWords';
import { useKit } from '../../parts/kit';
import './board.css';

/** A text in which the words of the search stand out. */
export function Marked({ text, words }: { text: string; words: string[] }) {
  return pieces(text, words).map((piece, at) => (piece.hit ? <mark key={at}>{piece.text}</mark> : piece.text));
}

interface Props {
  card: Card;
  state: BoardState;
  /** The gap in this list that a held card would go into. */
  beside: Beside | null;
  className: string;
  onMenu: (event: MouseEvent, card: Card) => void;
  children: ReactNode;
}

/**
 * One card in its list, and what the mouse and the keyboard do with it. The
 * whole area opens it. Its labels lie above that, because they are buttons, too.
 */
export function CardFrame({ card, state, beside, className, onMenu, children }: Props) {
  const { t } = useI18n();
  const { names } = useKit();
  const { finder } = state;
  const found = whereFound(finder.found?.get(card.id), finder.words, t);
  return (
    <li
      data-card={card.id}
      data-key={`card ${card.id}`}
      data-drop={sideOf(card.id, beside)}
      draggable
      onDragStart={(event) => state.grab(event, card)}
      onDragEnd={state.release}
      onContextMenu={(event) => onMenu(event, card)}
      onKeyDown={(event) => {
        const by = event.altKey && ({ ArrowUp: -1, ArrowDown: 1 } as const)[event.key as 'ArrowUp'];
        if (!by) return;
        event.preventDefault();
        const { currentTarget: item } = event;
        // The browser lets go of the focus when it puts an element elsewhere.
        void state.order.step(card, by).then(() => item.contains(document.activeElement) || item.querySelector<HTMLElement>('.card-open')?.focus());
      }}
    >
      <div className={`card-frame ${className}`}>
        <button type="button" className="card-open" onClick={() => state.open(card.id)}>
          <Marked text={cardTitle(card, t)} words={finder.words} />
        </button>
        {children}
        {found && (
          <span className={`card-found ${names.muted}`}>
            <Marked text={found} words={finder.words} />
          </span>
        )}
      </div>
    </li>
  );
}

/** Why a model would do it now. Only while its order is shown. */
export function CardAdvice({ card, state }: { card: Card; state: BoardState }) {
  const { t } = useI18n();
  if (state.order.rule !== 'suggested' || !card.advice) return null;
  return <span className="card-advice">≈ {t('board.advice', { reason: card.advice })}</span>;
}

/** On a local card the trash icon means deletion, with only Undo to get it back. */
export function useBoardMenu(project: Project, state: BoardState) {
  const { t } = useI18n();
  const menu = useMenu();
  const entries = useCardMenu(project, state);
  return (event: MouseEvent, card: Card) => {
    const actions = entries(card).map((entry) => {
      if (entry?.icon === CircleSlash) return { ...entry, danger: true };
      if (entry?.icon === Trash2 && card.origin === 'manual') return { ...entry, hint: t('board.skip_trash') };
      return entry;
    });
    menu.open(event, cardTitle(card, t), actions);
  };
}
