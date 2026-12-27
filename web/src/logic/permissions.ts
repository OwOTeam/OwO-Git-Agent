import { useState } from 'react';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { useAction, useShell } from './shell';

type Choice = Pick<Project, 'ai_policy'> | Pick<Project, 'agent_policy'>;

/** Show the choice straight away. Keep only the changed field, and only until the list is fresh. */
export function usePermissions(project: Project) {
  const { t } = useI18n();
  const { changeProject, notify } = useShell();
  const { busy, run } = useAction();
  const [pending, setPending] = useState<Choice | null>(null);
  const save = (choice: Choice) =>
    run('permission', async () => {
      setPending(choice);
      try {
        await changeProject(project, choice);
        notify({ tone: 'ok', title: t('file.saved'), note: project.name });
      } finally {
        setPending(null);
      }
    });
  return { draft: { ...project, ...pending }, busy: busy !== null, save };
}
