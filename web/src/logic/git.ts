import { api } from '../api/client';
import type { Branch, Commit, Outcome, Project, Remote } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { useAction, useShell } from './shell';

const short = (id: string) => id.slice(0, 8);

/**
 * What can be done with commits and branches, wherever they are shown. Each
 * action asks first, says what it did, and tells the views to look again.
 */
export function useGit(project: Project) {
  const { t } = useI18n();
  const { ask, confirm, notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}`;

  const act = (name: string, action: () => Promise<unknown>, done: string) =>
    run(name, async () => {
      try {
        const outcome = (await action()) as Outcome | undefined;
        const stopped = outcome?.result === 'conflicts';
        notify({ tone: stopped ? 'attention' : 'ok', title: stopped ? t('operation.next_conflict') : done });
      } finally {
        announce(project.id);
      }
    });
  const copy = async (text: string, title = t('menu.copied')) => {
    await navigator.clipboard.writeText(text);
    notify({ tone: 'ok', title });
  };

  const pick = async (commit: Commit) => {
    const agreed = await confirm({
      title: t('git.pick_title'),
      lines: [t('git.pick_text')],
      items: [`${short(commit.id)} ${commit.subject}`],
      confirm: t('git.pick'),
      easy: true,
    });
    if (agreed) await act('pick', () => api.post(`${base}/pick`, { commit: commit.id }), t('git.picked'));
  };
  const revert = async (commit: Commit) => {
    const agreed = await confirm({
      title: t('git.revert_title'),
      lines: [t('git.revert_text')],
      items: [`${short(commit.id)} ${commit.subject}`],
      confirm: t('git.revert'),
      easy: true,
    });
    if (agreed) await act('revert', () => api.post(`${base}/revert`, { commit: commit.id }), t('git.reverted'));
  };
  const reset = async (commit: { id: string; subject: string }) => {
    const answer = await ask({
      title: t('git.reset_title'),
      lines: [t('git.reset_text')],
      items: [`${short(commit.id)} ${commit.subject}`],
      options: ['mixed', 'soft', 'hard'].map((id) => ({
        id,
        label: t(`git.reset_${id}`),
        hint: t(`git.reset_${id}_hint`),
      })),
      confirm: t('git.reset'),
      danger: true,
    });
    if (!answer) return;
    await act('reset', () => api.post(`${base}/reset`, { commit: commit.id, mode: answer.option }), t('git.was_reset'));
  };
  /** `start` is a commit or a branch. */
  const branchFrom = async (start: string, label: string) => {
    const answer = await ask({
      title: t('git.branch_title'),
      lines: [t('git.branch_text', { start: label })],
      input: { label: t('git.branch_name'), value: '', placeholder: t('branch.new_placeholder') },
      confirm: t('branch.create'),
      easy: true,
    });
    if (!answer) return;
    const body = { name: answer.text, start };
    await act('branch', () => api.post(`${base}/branches`, body), t('git.branched', { branch: answer.text }));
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
  const removeRemoteBranch = async (branch: Branch) => {
    const agreed = await confirm({
      title: t('git.delete_remote_title', { branch: branch.name }),
      lines: [t('git.delete_remote_text')],
      confirm: t('git.delete_remote'),
      danger: true,
    });
    if (!agreed) return;
    const body = { name: branch.name };
    await act(
      'delete',
      () => api.post(`${base}/branches/delete-remote`, body),
      t('branch.deleted', { branch: branch.name }),
    );
  };
  const ignore = async (path: string) => {
    const agreed = await confirm({
      title: t('git.ignore_title'),
      lines: [t('git.ignore_text')],
      items: [path],
      confirm: t('git.ignore'),
      easy: true,
    });
    if (agreed) await act('ignore', () => api.post(`${base}/ignore`, { path }), t('git.ignored'));
  };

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
    act('prune', () => api.post(`${base}/remotes/prune`, { name: remote.name }), t('remote.pruned'));

  return {
    busy,
    act,
    copy,
    pick,
    revert,
    reset,
    branchFrom,
    rename,
    follow,
    removeRemoteBranch,
    ignore,
    addRemote,
    changeRemote,
    renameRemote,
    removeRemote,
    prune,
  };
}

export type GitActions = ReturnType<typeof useGit>;
