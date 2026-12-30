import { Rewind } from 'lucide-react';
import { api } from '../../api/client';
import type { Project, ReflogStep } from '../../api/types';
import { useI18n } from '../../i18n';
import { useChanged } from '../../lib/changed';
import { useResource } from '../../lib/useResource';
import { useGit } from '../../logic/git';
import { useKit } from '../../parts/kit';

/** What was done here, newest first, with a way back to each moment. */
export function Steps({ project }: { project: Project }) {
  const { t, ago, dateTime } = useI18n();
  const { Button, Empty, Loading, Problem, names } = useKit();
  const git = useGit(project);
  const steps = useResource(project.id, () => api.get<ReflogStep[]>(`/projects/${project.id}/reflog`));
  useChanged(project.id, steps.reload);
  if (steps.error) return <Problem error={steps.error} onRetry={steps.reload} />;
  if (!steps.data) return <Loading />;
  if (!steps.data.length) return <Empty icon={Rewind} title={t('steps.none')} />;
  const known = ['commit', 'checkout', 'merge', 'rebase', 'reset', 'pull', 'cherry-pick', 'revert', 'clone'];
  return (
    <>
      <p className={names.muted}>{t('steps.text')}</p>
      <ul className="plain-list">
        {steps.data.map((step, at) => (
          <li key={at} className="plain-list__row">
            <span className="plain-list__main">
              <span className="plain-list__text">
                <strong>{known.includes(step.action) ? t(`steps.${step.action}`) : step.action}</strong> {step.subject}
              </span>
              <span className={names.muted}>
                <time title={dateTime(step.date)}>{ago(step.date)}</time> ·{' '}
                <span className={`${names.mono} no-break`}>{step.commit.slice(0, 8)}</span>
              </span>
            </span>
            {at > 0 && (
              <Button kind="quiet" onClick={() => void git.reset({ id: step.commit, subject: step.subject })}>
                {t('steps.back')}
              </Button>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}
