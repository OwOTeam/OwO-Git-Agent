import { MessageSquare, Trash2 } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { talkName } from '../../logic/cardWords';
import { useKit } from '../../parts/kit';
import './board.css';

/**
 * One line above the board, once for all that the program sorted out by itself,
 * and one for what came back because somebody went on with it.
 */
export function TrashNews({ state }: { state: BoardState }) {
  const { t, size } = useI18n();
  const { Button } = useKit();
  const { news, look, leave, returned, seen } = state.trash;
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
      {returned.length > 0 && (
        <p className="trash-news">
          <MessageSquare size={16} aria-hidden />
          <span>
            {returned.length === 1
              ? t('board.returned_talk', { title: talkName(returned[0]!, t) })
              : t('board.returned', { count: returned.length })}
          </span>
          <Button kind="quiet" onClick={seen}>
            {t('board.returned_seen')}
          </Button>
        </p>
      )}
    </div>
  );
}
