import { useState } from 'react';
import { api } from '../api/client';
import type { Backup, Branch, Project, Stash, Status } from '../api/types';
import { useI18n } from '../i18n';
import { useChanged } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/** A branch on the same commit has nothing to bring in. */
export const canIntegrate = (branch: Branch, status: Status) =>
  !status.operation && status.head !== null && !branch.current && branch.head !== status.head;

export function useBranches(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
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
      await Promise.all([refresh(), branches.reload()]);
    });
  const create = () =>
    act('create', async () => {
      await api.post(base, { name: name.trim(), start: null });
      setName('');
    });
  const switchTo = (branch: Branch) =>
    act(branch.name, () => api.post(`${base}/switch`, { name: branch.name, remote: branch.remote }));
  const remove = async (branch: Branch) => {
    const agreed = await confirm({
      title: t('branch.delete_title', { branch: branch.name }),
      lines: [t('branch.delete_text')],
      confirm: t('branch.delete'),
      danger: true,
    });
    if (!agreed) return;
    await act('delete', async () => {
      await api.post(`${base}/delete`, { name: branch.name, force: true });
      notify({ tone: 'ok', title: t('branch.deleted', { branch: branch.name }) });
    });
  };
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
  const { busy, run } = useAction();
  const [message, setMessage] = useState('');
  const base = `/projects/${project.id}/stashes`;
  const stashes = useResource(`${project.id}:${status.stashes}:${status.head}`, () => api.get<Stash[]>(base));
  const act = (id: string, action: () => Promise<unknown>) =>
    run(id, async () => {
      try {
        await action();
      } finally {
        await Promise.all([refresh(), stashes.reload()]);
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
        await api.post(base, { message });
        setMessage('');
      }),
    pop: (stash: Stash) => act('pop', () => api.post(`${base}/${stash.index}/apply`)),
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
  const describe = (backup: Backup) => {
    const changes = backup.action === 'discard' || backup.action === 'stash';
    return t(changes ? 'backup.restore_changes' : 'backup.restore_text', {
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
      await Promise.all([refresh(), backups.reload()]);
      notify({ tone: 'ok', title: t('backup.restored') });
    });
  };
  return { backups, shown: (backups.data ?? []).slice(0, SHOWN_BACKUPS), describe, restore, busy };
}
