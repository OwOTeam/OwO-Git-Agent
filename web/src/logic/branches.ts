import { useState } from 'react';
import { api } from '../api/client';
import type { Backup, Branch, Project, Stash, Status } from '../api/types';
import { useI18n } from '../i18n';
import { useChanged } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { useRehearsed } from './rehearsed';
import { useAction, useShell } from './shell';

/** A branch on the same commit has nothing to bring in. */
export const canIntegrate = (branch: Branch, status: Status) =>
  !status.operation && status.head !== null && !branch.current && branch.head !== status.head;

export function useBranches(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { notify } = useShell();
  const rehearse = useRehearsed(project);
  const { busy, run } = useAction();
  const [filter, setFilter] = useState('');
  const [name, setName] = useState('');
  const base = `/projects/${project.id}/branches`;
  const branches = useResource(
    `${project.id}:${status.head}:${status.branch}`,
    () => api.get<Branch[]>(base),
    15_000,
  );
  useChanged(project.id, branches.reload);
  const act = (id: string, action: () => Promise<unknown>) =>
    run(id, async () => {
      await action();
      await refresh();
    });
  const create = () =>
    act('create', async () => {
      const wanted = name.trim();
      const start = status.branch ?? status.head?.slice(0, 8) ?? '';
      const done = await rehearse({
        plan: { does: 'branch', name: wanted, start: null },
        question: {
          title: t('branch.create_title', { branch: wanted }),
          lines: [t('git.branch_text', { start })],
          confirm: t('branch.create'),
          easy: true,
        },
        act: (headers) => api.post(base, { name: wanted, start: null }, headers),
      });
      if (done) setName('');
    });
  const switchTo = (branch: Branch) =>
    act(branch.name, () => {
      const { name, remote } = branch;
      const open = status.staged.length + status.unstaged.length > 0;
      return rehearse({
        plan: { does: 'switch', name, remote },
        question: {
          title: t('branch.switch_title', { branch: name }),
          lines: open ? [t('branch.switch_text')] : [],
          confirm: t('branch.switch'),
          easy: true,
        },
        act: (headers) => api.post(`${base}/switch`, { name, remote }, headers),
      });
    });
  const remove = (branch: Branch) =>
    act('delete', async () => {
      const done = await rehearse({
        plan: { does: 'delete_branch', name: branch.name },
        question: {
          title: t('branch.delete_title', { branch: branch.name }),
          lines: [t('branch.delete_text')],
          confirm: t('branch.delete'),
          danger: true,
        },
        act: (headers) => api.post(`${base}/delete`, { name: branch.name, force: true }, headers),
      });
      if (done) notify({ tone: 'ok', title: t('branch.deleted', { branch: branch.name }) });
    });
  const wanted = filter.toLowerCase();
  const visible = (branches.data ?? []).filter((branch) => branch.name.toLowerCase().includes(wanted));
  return {
    branches,
    local: visible.filter((branch) => !branch.remote),
    remote: visible.filter((branch) => branch.remote),
    filter,
    setFilter,
    name,
    setName,
    create,
    switchTo,
    remove,
    busy,
    canIntegrate: (branch: Branch) => canIntegrate(branch, status),
    /** Nothing to merge in either direction, and worth saying so. */
    isSame: (branch: Branch) => !branch.current && branch.head === status.head,
  };
}

export function useStashes(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm } = useShell();
  const rehearse = useRehearsed(project);
  const { busy, run } = useAction();
  const [message, setMessage] = useState('');
  const base = `/projects/${project.id}/stashes`;
  const stashes = useResource(`${project.id}:${status.stashes}:${status.head}`, () => api.get<Stash[]>(base));
  useChanged(project.id, stashes.reload);
  const act = (id: string, action: () => Promise<unknown>) =>
    run(id, async () => {
      try {
        await action();
      } finally {
        await refresh();
      }
    });
  const drop = async (stash: Stash) => {
    const agreed = await confirm({
      title: t('stash.drop_title'),
      lines: [t('stash.drop_text', { message: stash.message })],
      confirm: t('stash.drop'),
      danger: true,
    });
    if (agreed) await act('drop', () => api.remove(`${base}/${stash.index}`));
  };
  return {
    stashes,
    message,
    setMessage,
    push: () =>
      act('push', async () => {
        const done = await rehearse({
          plan: { does: 'stash', message },
          question: {
            title: t('stash.push_title'),
            lines: [t('stash.push_text')],
            confirm: t('stash.push'),
            easy: true,
          },
          act: (headers) => api.post(base, { message }, headers),
        });
        if (done) setMessage('');
      }),
    pop: (stash: Stash) =>
      act('pop', () =>
        rehearse({
          plan: { does: 'unstash', index: stash.index },
          question: {
            title: t('stash.pop_title'),
            lines: [t('stash.pop_text')],
            items: [stash.message],
            confirm: t('stash.pop'),
            easy: true,
          },
          act: (headers) => api.post(`${base}/${stash.index}/apply`, {}, headers),
        }),
      ),
    drop,
    busy,
    canPush: status.staged.length + status.unstaged.length > 0,
  };
}

const SHOWN_BACKUPS = 20;

export function useBackups(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/backups`;
  const backups = useResource(`${project.id}:${status.head}`, () => api.get<Backup[]>(base), 15_000);
  useChanged(project.id, backups.reload);
  const describe = (backup: Backup) => {
    const changes = backup.action === 'discard' || backup.action === 'stash';
    // Like the engine: without a branch of its own it gets a new one, unless there is none now either.
    const loose = backup.action === 'switch' || (!backup.branch && status.branch);
    const own = backup.action === 'push' || backup.action === 'delete';
    const how = changes ? 'changes' : loose ? 'switch' : own ? backup.action : 'text';
    return t(`backup.restore_${how}`, {
      subject: backup.subject,
      branch: backup.branch || 'HEAD',
    });
  };
  const restore = async (backup: Backup) => {
    const agreed = await confirm({
      title: t('backup.restore_title'),
      lines: [describe(backup)],
      confirm: t('backup.restore'),
    });
    if (!agreed) return;
    await run('restore', async () => {
      await api.post(`${base}/${backup.id}/restore`);
      await refresh();
      notify({ tone: 'ok', title: t('backup.restored') });
    });
  };
  return { backups, shown: (backups.data ?? []).slice(0, SHOWN_BACKUPS), describe, restore, busy };
}
