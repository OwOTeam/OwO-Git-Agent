import { Bot } from 'lucide-react';
import { useI18n } from '../../i18n';
import { useTools } from '../../logic/tools';
import { useVisitNotice, useVisitWords } from '../../logic/visits';
import './visits.css';

/**
 * At the foot of the project list: which agent uses this program right now. It
 * only informs, so it is not read aloud by itself.
 */
export function VisitNotice({ small }: { small?: boolean }) {
  const { t } = useI18n();
  const { open } = useTools();
  const { name, did } = useVisitWords();
  const notice = useVisitNotice();
  if (!notice) return null;
  const { first, others, words } = notice;
  return (
    <button
      type="button"
      className="visit-notice"
      data-small={small || undefined}
      title={words}
      aria-label={words}
      onClick={() => open({ kind: 'visits' })}
    >
      <Bot size={18} aria-hidden />
      {!small && (
        <span className="visit-notice__text">
          <strong>{others ? t('visits.and_others', { name: name(first), count: others }) : name(first)}</strong>
          <small>{first.refused ? `${t('visits.refused')} · ${did(first)}` : did(first)}</small>
        </span>
      )}
    </button>
  );
}
