import { Bot, Hand } from 'lucide-react';
import { useTools } from '../../logic/tools';
import { useVisitNotice } from '../../logic/visits';
import './visits.css';

/**
 * At the foot of the project list: which agent uses this program right now, or
 * waits for an answer. It only informs, so it is not read aloud by itself.
 */
export function VisitNotice({ small }: { small?: boolean }) {
  const { open } = useTools();
  const notice = useVisitNotice();
  if (!notice) return null;
  const { title, detail, words, tool, asks } = notice;
  const Icon = asks ? Hand : Bot;
  return (
    <button
      type="button"
      className="visit-notice"
      data-small={small || undefined}
      data-asks={asks || undefined}
      title={words}
      aria-label={words}
      onClick={() => open(tool)}
    >
      <Icon size={18} aria-hidden />
      {!small && (
        <span className="visit-notice__text">
          <strong>{title}</strong>
          <small>{detail}</small>
        </span>
      )}
    </button>
  );
}
