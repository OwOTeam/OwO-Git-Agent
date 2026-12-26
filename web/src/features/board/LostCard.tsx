import { useI18n } from '../../i18n';
import type { Lost } from '../../logic/cardRequests';
import { useKit } from '../../parts/kit';

/** In a window whose card nobody can find any more. What was typed there stays. */
export function LostCard({ why }: { why: Lost | null }) {
  const { t } = useI18n();
  const { Note } = useKit();
  return <div role="status">{why && <Note>{t(`board.lost_${why}`)}</Note>}</div>;
}
