import type { ReactNode } from 'react';
import { useI18n } from '../../i18n';
import { countOf } from '../../lib/boardSearch';
import type { BoardState } from '../../logic/board';
import { useCardDrop } from '../../logic/cardDrag';
import { useKit } from '../../parts/kit';
import { DropNote } from './DropNote';
import './board.css';

/**
 * What is over and needs no place among what is done. Folded up, it still takes
 * cards. While one is dragged it comes into view, however long the columns are.
 */
export function Archive({ state, children }: { state: BoardState; children: ReactNode }) {
  const { t } = useI18n();
  const { Disclose, names } = useKit();
  const { over, refusal, area } = useCardDrop(state, 'archived');
  const { count, total, news } = state.archived;
  const name = t('board.stage_archived');
  return (
    <section
      className="archive"
      data-over={over || undefined}
      data-empty={!total || undefined}
      data-held={state.holding || undefined}
      aria-label={name}
      {...area}
    >
      {total > 0 ? (
        <Disclose
          open={state.finder.active && count > 0}
          summary={[`${name} ${countOf(state.archived)}`, news > 0 && t('board.news_count', { count: news })].filter(Boolean).join(' · ')}
        >
          {children}
        </Disclose>
      ) : (
        <p>
          <strong>{name}</strong> <span className={names.muted}>{t('board.archive_empty')}</span>
        </p>
      )}
      <DropNote refusal={refusal} />
    </section>
  );
}
