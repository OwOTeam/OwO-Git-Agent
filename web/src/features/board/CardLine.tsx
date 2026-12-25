import type { Card } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { cardLine, cardReason, talkName } from '../../logic/cardWords';
import { useKit } from '../../parts/kit';
import { RunningMark } from './Background';
import { Marked } from './CardFrame';
import { KeptMark } from './CardPlace';
import { CardWho } from './CardWorkers';
import './board.css';

/**
 * The quiet line of a card: where it is kept, what is left, who works on it, and
 * when something happened last. What a conversation left open names it, and leads to the very words.
 */
export function CardLine({ card, state }: { card: Card; state: BoardState }) {
  const { t, ago, dateTime } = useI18n();
  const { names } = useKit();
  const { words } = state.finder;
  const source = card.origin === 'leftover' ? card.sources[0] : undefined;
  const line = cardLine(card, t);
  return (
    <span className={`card-line ${names.muted}`}>
      <KeptMark card={card} /> ·{' '}
      {source ? (
        <>
          <button type="button" className="card-source" title={cardReason(card, t)} onClick={() => state.readWords(source)}>
            <Marked text={t('board.from_talk', { title: talkName(source, t) })} words={words} />
          </button>{' '}
          ·{' '}
        </>
      ) : (
        line && (
          <>
            <Marked text={line} words={words} /> ·{' '}
          </>
        )
      )}
      <CardWho card={card} words={words} />
      <RunningMark count={state.runningBehind(card)} />
      <time dateTime={card.updated_at} title={dateTime(card.updated_at)}>
        {ago(card.updated_at)}
      </time>
    </span>
  );
}
