import { useState } from 'react';
import { api } from '../api/client';
import type { Sharing, SharingChange } from '../api/requests';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { sameContent, useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

type Choice = Pick<Project, 'ai_policy'> | Pick<Project, 'agent_policy'>;

/** Show the choice straight away. Keep only the changed field, and only until the list is fresh. */
export function usePermissions(project: Project) {
  const { t } = useI18n();
  const { changeProject, notify } = useShell();
  const { busy, run } = useAction();
  const [pending, setPending] = useState<Choice | null>(null);
  const save = (choice: Choice) =>
    run({ name: 'permission', project, operation: t('permissions.open') }, async () => {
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

const SHARING = '/agents/sharing';

/** A new request may be waiting while Settings is open. Never send back another project's choice. */
export function useSharing() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const view = useResource(SHARING, () => api.get<Sharing>(SHARING), 3_000, sameContent);
  const save = (change: SharingChange) =>
    run('sharing', async () => {
      await api.post<Sharing>(SHARING, change);
      await view.reload();
      notify({ tone: 'ok', title: t('file.saved'), note: t('sharing.label') });
    });
  return { ...view, busy: busy !== null, save };
}
