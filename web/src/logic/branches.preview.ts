import { api } from '../api/client';
import type { Forecast } from '../api/forecast';
import type { Branch, Commit, Outcome, Project, Status } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { announce } from '../lib/changed';
import { useRehearsed } from './rehearsed';
import { useAction, useShell, type Question } from './shell';

export function branchQuestion(t: Translate, name: string, lines: string[], create: boolean) {
  return ({ rehearsal }: Forecast): Question => {
    const paths = rehearsal?.files.filter((file) => file.kind === 'D').map((file) => file.path) ?? [];
    const count = rehearsal?.deleted_total || paths.length;
    return {
      title: t(create ? 'branch.create_title' : 'branch.switch_title', { branch: name }),
      lines: count > paths.length ? [...lines, t('branch.shown', { shown: paths.length, count })] : lines,
      groups: count ? [{ title: t('branch.leave_folder'), items: paths }] : undefined,
      confirm: t(create ? 'branch.create_switch' : 'branch.switch_to', { branch: name }),
      easy: true,
    };
  };
}

export function useSwitchBranch(project: Project, status: Status) {
  const { t } = useI18n();
  const rehearse = useRehearsed(project);
  return ({ name, remote }: Pick<Branch, 'name' | 'remote'>) => {
    const open = status.staged.length + status.unstaged.length > 0;
    return rehearse({
      plan: { does: 'switch', name, remote },
      question: branchQuestion(t, name, open ? [t('branch.switch_text')] : [], false),
      act: (headers) => api.post(`/projects/${project.id}/branches/switch`, { name, remote }, headers),
    });
  };
}

type Apply = 'pick' | 'revert';

export function commitQuestion(t: Translate, does: Apply, commit: Commit) {
  return ({ rehearsal }: Forecast): Question => {
    const count = rehearsal?.conflicts.length ?? 0;
    return {
      title: t(`git.${does}_title`),
      lines: [count ? t('git.resolve_first', { count }) : t(`git.${does}_text`)],
      items: [`${commit.id.slice(0, 8)} ${commit.subject}`],
      confirm: t(count ? `git.${does}_conflicts` : `git.${does}`),
      easy: true,
    };
  };
}

/** A known conflict changes both the question and its default button. */
export function useApplyCommit(project: Project) {
  const { t } = useI18n();
  const rehearse = useRehearsed(project);
  const { notify } = useShell();
  const { run } = useAction();
  return (does: Apply, commit: Commit) => run({ name: does, project, operation: t(`git.${does}`) }, async () => {
    const body = { commit: commit.id };
    try {
      const answer = await rehearse({
        plan: { does, ...body },
        question: commitQuestion(t, does, commit),
        act: (headers) => api.post<Outcome>(`/projects/${project.id}/${does}`, body, headers),
      });
      if (!answer) return;
      const stopped = answer.result.result === 'conflicts';
      const done = does === 'pick' ? 'git.picked' : 'git.reverted';
      notify({ tone: stopped ? 'attention' : 'ok', title: t(stopped ? 'integrate.stopped' : done) });
    } finally {
      announce(project.id);
    }
  });
}
