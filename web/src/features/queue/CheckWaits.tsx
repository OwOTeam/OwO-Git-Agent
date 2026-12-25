import type { ReactNode } from 'react';
import { useI18n } from '../../i18n';
import { useQueueCourse, useWaitingCheck } from '../../logic/queue';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import { RESULTS } from '../../parts/results';
import './queue.css';

/** The check of a task that has not ended. It may not even have started, because something else heavy runs. */
export function CheckWaits({ folder, children }: { folder: string; children: ReactNode }) {
  const { t } = useI18n();
  const { Button, Tag } = useKit();
  const { open } = useTools();
  const course = useQueueCourse();
  const entry = useWaitingCheck(folder);
  return (
    <>
      <p className="task__tool">
        <span>{children}</span>
        <Tag {...(entry ? RESULTS.waiting : RESULTS.running)}>{t(entry ? 'queue.waiting' : 'check.running')}</Tag>
      </p>
      {entry && (
        <div className="queue__foot">
          <p>
            {t('queue.check_waits')} {course(entry)}
          </p>
          <Button kind="quiet" onClick={() => open({ kind: 'queue' })}>
            {t('queue.open')}
          </Button>
        </div>
      )}
    </>
  );
}
