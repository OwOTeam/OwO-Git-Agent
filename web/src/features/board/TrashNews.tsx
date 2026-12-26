import { Trash2 } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { useKit } from '../../parts/kit';
import './board.css';

/** One line above the board, once for all that the program sorted out by itself. */
export function TrashNews({ state }: { state: BoardState }) {
  const { t, size } = useI18n();
  const { Button } = useKit();
  const { news, look, leave } = state.trash;
  return (
    <div role="status">
      {news.talks.length > 0 && (
        <p className="trash-news">
          <Trash2 size={16} aria-hidden />
          <span>{t('board.trash_news', { count: news.talks.length, size: size(news.bytes) })}</span>
          <Button kind="quiet" onClick={look}>
            {t('board.trash_look')}
          </Button>
          <Button kind="quiet" onClick={leave}>
            {t('board.trash_leave')}
          </Button>
        </p>
      )}
    </div>
  );
}
