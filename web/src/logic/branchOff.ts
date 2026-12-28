import { api } from '../api/client';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { branchQuestion } from './branches.preview';
import { useRehearse } from './rehearsed';
import { useAction, useShell } from './shell';

/** Asks for a name and begins a branch, wherever that is offered. Without `start`, at the current commit. */
export function useBranchOff() {
  const { t } = useI18n();
  const { ask, notify } = useShell();
  const rehearse = useRehearse();
  const { run } = useAction();
  return async (project: Project, start: string | null, label: string) => {
    const lines = [t('git.branch_text', { start: label })];
    const answer = await ask({
      title: t('git.branch_title'),
      lines,
      input: { label: t('git.branch_name'), value: '', placeholder: t('branch.new_placeholder') },
      confirm: t('common.next'),
      easy: true,
    });
    if (!answer) return;
    const name = answer.text;
    const body = { name, start };
    await run({ name: 'branch', project, operation: t('git.branch_title') }, async () => {
      try {
        const done = await rehearse(project, {
          plan: { does: 'branch', ...body },
          question: branchQuestion(t, name, lines, true),
          act: (headers) => api.post(`/projects/${project.id}/branches`, body, headers),
        });
        if (done) notify({ tone: 'ok', title: t('git.branched', { branch: name }) });
      } finally {
        announce(project.id);
      }
    });
  };
}
