import { api } from '../api/client';
import type { TalkAsks } from '../api/talkAsks';
import type { Project } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { sameContent, useResource } from '../lib/useResource';
import { useAction, useShell, type Question } from './shell';

const ASKS = '/agents/asks';
type Scope = Pick<Project, 'id' | 'name'>;

function clearQuestion(project: string, t: Translate): Question {
  return {
    title: t('talk_asks.clear_title', { project }),
    lines: [t('talk_asks.clear_loss'), t('talk_asks.clear_keeps')],
    confirm: t('talk_asks.clear'),
    danger: true,
  };
}

/** The confirmation and deletion always refer to the same project. */
export async function clearFinishedAsks(project: Scope, confirm: (question: Question) => Promise<boolean>, t: Translate) {
  if (!(await confirm(clearQuestion(project.name, t)))) return false;
  await api.remove(`${ASKS}?${new URLSearchParams({ project: project.id })}`);
  return true;
}

/** Only reads the selected project's history, while its view is open. */
export function useTalkAsks(project: Scope | undefined) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const list = useResource(project?.id ?? null, () => api.get<TalkAsks>(ASKS, { project: project?.id }), 3_000, sameContent);
  return {
    ...list,
    busy,
    stop: (id: string) => run(`stop:${id}`, async () => {
      await api.post(`${ASKS}/${encodeURIComponent(id)}/stop`);
      await list.reload();
    }),
    clear: () => project && run('clear', async () => {
      if (!(await clearFinishedAsks(project, confirm, t))) return;
      await list.reload();
      notify({ tone: 'ok', title: t('talk_asks.cleared'), note: project.name });
    }),
  };
}
