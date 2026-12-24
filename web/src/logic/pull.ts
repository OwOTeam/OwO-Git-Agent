import { api } from '../api/client';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { useRehearse } from './rehearsed';
import type { Question } from './shell';

/** Moves the branch in use forward. False if the user stopped it, or if nothing is new. */
export function usePullOf() {
  const { t } = useI18n();
  const rehearse = useRehearse();
  return async (project: Project, branch: string, upstream: string, about?: Partial<Question>): Promise<boolean> => {
    const done = await rehearse(project, {
      plan: { does: 'pull' },
      question: {
        title: t('sync.pull_title', { branch }),
        lines: [t('sync.pull_text', { source: upstream })],
        confirm: t('sync.pull'),
        easy: true,
        ...about,
      },
      nothing: t('sync.pulled'),
      act: (headers) => api.post(`/projects/${project.id}/pull`, {}, headers),
    });
    return done !== null;
  };
}
