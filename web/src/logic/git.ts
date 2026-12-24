import { api } from '../api/client';
import type { Branch, Commit, Outcome, Project, Remote } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import type { Plan } from '../api/forecast';
import { useCopy } from './copy';
import { useRehearsed } from './rehearsed';
import { useAction, useShell, type Question } from './shell';

const short = (id: string) => id.slice(0, 8);

/**
 * What can be done with commits and branches, wherever they are shown. Each
 * action asks first, says what it did, and tells the views to look again.
 */
export function useGit(project: Project) {
  const { t } = useI18n();
  const { ask, confirm, notify } = useShell();
  const rehearse = useRehearsed(project);
  const { busy, run } = useAction();
  const base = `/projects/${project.id}`;

  const say = (outcome: unknown, done: string) => {
    const stopped = (outcome as Outcome | undefined)?.result === 'conflicts';
    notify({ tone: stopped ? 'attention' : 'ok', title: stopped ? t('operation.next_conflict') : done });
  };
  const act = (name: string, action: () => Promise<unknown>, done: string) =>
    run(name, () =>
      action()
        .then((outcome) => say(outcome, done))
        .finally(() => announce(project.id)),
    );
  /** Shows first what will happen. False if it did not. `nothing` is said if there is nothing to do. */
  const carry = async (
    plan: Plan,
    question: Question,
    { path, body = plan, done, nothing }: { path: string; body?: object; done: string; nothing?: string },
  ): Promise<boolean> => {
    let worked = false;
    await run(plan.does, async () => {
      try {
        const answer = await rehearse({
          plan,
          question,
          nothing,
          act: (headers) => api.post<unknown>(`${base}/${path}`, body, headers),
        });
        if (answer) say(answer.result, done);
        worked = answer !== null;
      } finally {
        announce(project.id);
      }
    });
    return worked;
  };
  const copy = useCopy();

  const pick = (commit: Commit) =>
    carry(
      { does: 'pick', commit: commit.id },
      {
        title: t('git.pick_title'),
        lines: [t('git.pick_text')],
        items: [`${short(commit.id)} ${commit.subject}`],
        confirm: t('git.pick'),
        easy: true,
      },
      { path: 'pick', body: { commit: commit.id }, done: t('git.picked') },
    );
  const revert = (commit: Commit) =>
    carry(
      { does: 'revert', commit: commit.id },
      {
        title: t('git.revert_title'),
        lines: [t('git.revert_text')],
        items: [`${short(commit.id)} ${commit.subject}`],
        confirm: t('git.revert'),
        easy: true,
      },
      { path: 'revert', body: { commit: commit.id }, done: t('git.reverted') },
    );
  const reset = async (commit: { id: string; subject: string }) => {
    const about = { title: t('git.reset_title'), items: [`${short(commit.id)} ${commit.subject}`], danger: true };
    const answer = await ask({
      ...about,
      lines: [t('git.reset_text')],
      options: ['mixed', 'soft', 'hard'].map((id) => ({
        id,
        label: t(`git.reset_${id}`),
        hint: t(`git.reset_${id}_hint`),
      })),
      confirm: t('common.next'),
      danger: false,
    });
    if (!answer) return;
    const { option } = answer;
    const lines = [`${t(`git.reset_${option}`)}. ${t(`git.reset_${option}_hint`)}`];
    const body = { commit: commit.id, mode: option };
    await carry(
      { does: 'reset', ...body },
      { ...about, lines, confirm: t('git.reset') },
      { path: 'reset', body, done: t('git.was_reset') },
    );
  };
  /** `start` is a commit or a branch. */
  const branchFrom = async (start: string, label: string) => {
    const lines = [t('git.branch_text', { start: label })];
    const answer = await ask({
      title: t('git.branch_title'),
      lines,
      input: { label: t('git.branch_name'), value: '', placeholder: t('branch.new_placeholder') },
      confirm: t('common.next'),
      easy: true,
    });
    if (!answer) return;
    const body = { name: answer.text, start };
    await carry(
      { does: 'branch', ...body },
      { title: t('branch.create_title', { branch: answer.text }), lines, confirm: t('branch.create'), easy: true },
      { path: 'branches', body, done: t('git.branched', { branch: answer.text }) },
    );
  };
  const rename = async (branch: Branch) => {
    const answer = await ask({
      title: t('git.rename_title'),
      lines: branch.upstream ? [t('git.rename_text')] : [],
      input: { label: t('git.branch_name'), value: branch.name },
      confirm: t('git.rename'),
      easy: true,
    });
    if (!answer || answer.text === branch.name) return;
    const body = { name: branch.name, new_name: answer.text };
    await act('rename', () => api.post(`${base}/branches/rename`, body), t('git.renamed', { branch: answer.text }));
  };
  /** `remotes` are the remote branches that can be followed. */
  const follow = async (branch: Branch, remotes: Branch[]) => {
    const names = remotes.map((item) => item.name);
    // The one with the same name first: that is nearly always meant.
    const fits = (name: string) => Number(name.endsWith(`/${branch.name}`));
    names.sort((a, b) => fits(b) - fits(a) || a.localeCompare(b));
    const answer = await ask({
      title: t('git.upstream_title', { branch: branch.name }),
      lines: [t('git.upstream_text')],
      options: [
        ...names.map((id) => ({ id, label: id })),
        ...(branch.upstream ? [{ id: '', label: t('git.upstream_none') }] : []),
      ],
      confirm: t('git.upstream'),
      easy: true,
    });
    if (!answer) return;
    const body = { name: branch.name, upstream: answer.option || null };
    await act('upstream', () => api.post(`${base}/branches/upstream`, body), t('git.upstream_done'));
  };
  const removeRemoteBranch = (branch: Branch) =>
    carry(
      { does: 'delete_remote_branch', name: branch.name },
      {
        title: t('git.delete_remote_title', { branch: branch.name }),
        lines: [t('git.delete_remote_text')],
        confirm: t('git.delete_remote'),
        danger: true,
      },
      { path: 'branches/delete-remote', body: { name: branch.name }, done: t('branch.deleted', { branch: branch.name }) },
    );
  const askRemote = (title: string, remote?: Remote) =>
    ask({
      title,
      lines: remote?.hides_password ? [t('remote.password')] : [],
      input: {
        label: t('remote.url'),
        value: remote?.url ?? '',
        placeholder: 'https://github.com/name/project.git',
      },
      confirm: t(remote ? 'common.save' : 'remote.add'),
      easy: true,
    });
  const addRemote = async (existing: Remote[]) => {
    // Nearly every repository has one, and it is called this.
    const name = existing.some((remote) => remote.name === 'origin') ? '' : 'origin';
    const named = name
      ? { text: name }
      : await ask({
          title: t('remote.add'),
          lines: [t('remote.name_text')],
          input: { label: t('remote.name'), value: '', placeholder: 'upstream' },
          confirm: t('common.next'),
          easy: true,
        });
    if (!named) return;
    const answer = await askRemote(t('remote.add_title', { name: named.text }));
    if (!answer) return;
    await act('remote', () => api.post(`${base}/remotes`, { name: named.text, url: answer.text }), t('remote.added'));
  };
  const changeRemote = async (remote: Remote) => {
    const answer = await askRemote(t('remote.change_title', { name: remote.name }), remote);
    if (!answer || answer.text === remote.url) return;
    const body = { name: remote.name, new_name: remote.name, url: answer.text };
    await act('remote', () => api.post(`${base}/remotes/change`, body), t('remote.changed'));
  };
  const renameRemote = async (remote: Remote) => {
    const answer = await ask({
      title: t('remote.rename_title', { name: remote.name }),
      lines: [],
      input: { label: t('remote.name'), value: remote.name },
      confirm: t('git.rename'),
      easy: true,
    });
    if (!answer || answer.text === remote.name) return;
    const body = { name: remote.name, new_name: answer.text, url: null };
    await act('remote', () => api.post(`${base}/remotes/change`, body), t('remote.changed'));
  };
  const removeRemote = async (remote: Remote) => {
    const agreed = await confirm({
      title: t('remote.remove_title', { name: remote.name }),
      lines: [t('remote.remove_text')],
      items: [remote.url],
      confirm: t('remote.remove'),
      danger: true,
    });
    if (agreed)
      await act('remote', () => api.post(`${base}/remotes/remove`, { name: remote.name }), t('remote.removed'));
  };
  const prune = (remote: Remote) =>
    carry(
      { does: 'prune', name: remote.name },
      {
        title: t('remote.prune_title', { name: remote.name }),
        lines: [t('remote.prune_text')],
        confirm: t('remote.prune'),
        easy: true,
      },
      {
        path: 'remotes/prune',
        body: { name: remote.name },
        done: t('remote.pruned'),
        nothing: t('remote.prune_nothing'),
      },
    );

  return {
    busy,
    carry,
    copy,
    pick,
    revert,
    reset,
    branchFrom,
    rename,
    follow,
    removeRemoteBranch,
    addRemote,
    changeRemote,
    renameRemote,
    removeRemote,
    prune,
  };
}

export type GitActions = ReturnType<typeof useGit>;
