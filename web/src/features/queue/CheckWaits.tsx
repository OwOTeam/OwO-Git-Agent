import { useI18n } from '../../i18n';
import { useQueueCourse, useWaitingCheck } from '../../logic/queue';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import './queue.css';

/** The check of a task has not started yet, because something else heavy runs. */
export function CheckWaits({ folder }: { folder: string }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { open } = useTools();
  const course = useQueueCourse();
  const entry = useWaitingCheck(folder);
  if (!entry) return null;
  return (
    <div className="queue__foot">
      <p>
        {t('queue.check_waits')} {course(entry)}
      </p>
      <Button kind="quiet" onClick={() => open({ kind: 'queue' })}>
        {t('queue.open')}
      </Button>
    </div>
  );
}
