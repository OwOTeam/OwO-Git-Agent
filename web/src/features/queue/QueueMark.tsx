import { ListOrdered } from 'lucide-react';
import { useI18n } from '../../i18n';
import { useQueueMark } from '../../logic/queue';
import { useTools } from '../../logic/tools';
import './queue.css';

/** Below the projects, as long as something heavy runs or waits. `small`: there is only room for a picture. */
export function QueueMark({ small = false }: { small?: boolean }) {
  const { t } = useI18n();
  const { open } = useTools();
  const mark = useQueueMark();
  if (!mark) return null;
  const about = `${t('queue.title')}: ${mark}`;
  return (
    <button
      type="button"
      className="queue-mark"
      data-small={small || undefined}
      title={small ? about : undefined}
      aria-label={about}
      onClick={() => open({ kind: 'queue' })}
    >
      <ListOrdered size={16} aria-hidden />
      {!small && <span>{mark}</span>}
    </button>
  );
}
