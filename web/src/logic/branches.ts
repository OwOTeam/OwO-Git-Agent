import { useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Backup, Branch, Comparison, Project, Stash, Status } from '../api/types';
import { useI18n } from '../i18n';
import { useChanged } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { branchQuestion, useSwitchBranch } from './branches.preview';
import { movesBranch, partialRestore, restoreQuestion } from './restore';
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
  const act = (id: string, operation: string, action: () => Promise<unknown>) =>
    run({ name: id, project, operation }, async () => {
      await action();
      await refresh();
    });
  const create = () =>
    act('create', t('git.branch_title'), async () => {
      const wanted = name.trim();
      const start = status.branch ?? status.head?.slice(0, 8) ?? '';
      const done = await rehearse({
        plan: { does: 'branch', name: wanted, start: null },
        question: branchQuestion(t, wanted, [t('git.branch_text', { start })], true),
        act: (headers) => api.post(base, { name: wanted, start: null }, headers),
      });
      if (done) setName('');
    });
  const change = useSwitchBranch(project, status);
  const switchTo = (branch: Branch) => act(branch.name, t('branch.switch_to', { branch: branch.name }), () => change(branch));
  const remove = (branch: Branch) =>
    act('delete', t('branch.delete_label', { branch: branch.name }), async () => {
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
  const act = (id: 'drop' | 'push' | 'pop', action: () => Promise<unknown>) =>
    run({ name: id, project, operation: t(`stash.action_${id}`) }, async () => {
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

export interface SavedFile {
  path: string;
  commit: string;
  added: number | null;
  removed: number | null;
}

export interface BackupView extends Backup {
  branch_exists: boolean;
  files: SavedFile[] | null;
}

export function backupBranch(backup: Backup) {
  // Older discard snapshots and Git stashes only say it in the subject.
  if (backup.branch) return backup.branch;
  if (!['discard', 'stash'].includes(backup.action)) return '';
  const match = /^(?:On|WIP on) ([^:]+):/.exec(backup.subject);
  return match?.[1] === '(no branch)' ? '' : match?.[1] ?? '';
}

/** Only moving an existing local branch requires switching to it first. */
export function switchFirst(backup: BackupView, current: string | null) {
  return backup.branch_exists && !!backup.branch && current !== backup.branch &&
    !['switch', 'push', 'delete', 'discard', 'stash'].includes(backup.action);
}

export function useBackups(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t, dateTime } = useI18n();
  const { notify } = useShell();
  const rehearse = useRehearsed(project);
  const { busy, run } = useAction();
  const change = useSwitchBranch(project, status);
  const base = `/projects/${project.id}/backups`;
  const backups = useResource(project.id, () => api.get<BackupView[]>(base), 15_000);
  useChanged(project.id, backups.reload);
  const [selected, select] = useState<string | null>(null);
  const shown = (backups.data ?? []).slice(0, SHOWN_BACKUPS);
  const chosen = shown.find((one) => one.id === selected) ?? shown[0];
  const title = (one: BackupView) => {
    const branch = backupBranch(one) || (['discard', 'stash'].includes(one.action) ? t('switcher.unconfirmed') : '');
    return [t(`backup.before_${one.action}`), branch].filter(Boolean).join(' ');
  };
  const compareFrom = (backup: BackupView) => movesBranch(backup, status);
  const brief = ({ files, action }: BackupView) => {
    if (!files) return t('backup.unknown');
    if (!files.length) return t('history.no_files');
    const names = files.slice(0, 2).map((file) => file.path).join(', ');
    const list = files.length > 2 ? `${names} … · ${t('archive.files', { count: files.length })}` : names;
    return ['discard', 'stash'].includes(action) ? list : `${t('backup.saved_commit')} · ${list}`;
  };
  const describe = (backup: BackupView) => {
    const { branch, action, subject } = backup;
    if (action === 'discard' || action === 'stash') return t('backup.apply', { branch: status.branch ?? 'HEAD' });
    if (action === 'switch' || (!branch && status.branch)) return t('backup.restore_switch');
    if (action === 'push') return t('backup.restore_push', { branch });
    if (action === 'delete' || (branch && !backup.branch_exists)) return t('backup.restore_delete', { branch });
    return t('backup.move', { branch: branch || 'HEAD', subject });
  };
  const needsSwitch = (backup: BackupView) => switchFirst(backup, status.branch);
  const label = (one: BackupView) => needsSwitch(one) ? t('backup.switch_first', { branch: one.branch }) : t('backup.restore');
  const restore = async (backup: BackupView) => {
    select(backup.id);
    if (needsSwitch(backup)) {
      await run({ name: backup.id, project, operation: t('operation_kind.switch') }, async () => {
        if (await change({ name: backup.branch, remote: false })) await refresh();
      });
      return;
    }
    await run({ name: backup.id, project, operation: t('backup.action_restore') }, async () => {
      let writing = false;
      try {
        const done = await rehearse({
          plan: { does: 'restore', backup: backup.id },
          question: async (forecast) => {
            const { rehearsal } = forecast;
            const compare = compareFrom(backup) && (!rehearsal || rehearsal.unknown);
            const fallback = compare
              ? (await api.get<Comparison>(`/projects/${project.id}/compare`, { from: 'HEAD', to: backup.commit, direct: true })).files
              : brief(backup);
            const lines = [title(backup), dateTime(backup.time), describe(backup)];
            return restoreQuestion(t, forecast, backup, lines, fallback);
          },
          act: (headers) => {
            writing = true;
            return api.post(`${base}/${backup.id}/restore`, {}, headers);
          },
        });
        if (done) notify({ tone: 'ok', title: t('backup.restored') });
      } catch (reason) {
        const error = toApiError(reason);
        if (writing && error.code !== 'git_state_changed') {
          const now = await api.get<Status>(`/projects/${project.id}/status`).catch(() => null);
          if (now && (now.conflicts.length || error.code !== 'git_would_overwrite')) {
            const detail = partialRestore(t, status, now);
            if (detail) {
              notify({ tone: 'problem', title: t('backup.partial'), detail, open: true });
              return;
            }
          }
        }
        if (error.code !== 'git_would_overwrite') throw reason;
        notify({
          tone: 'attention', title: t('changes.undo_blocked'), text: t('backup.conflict_help'),
          detail: error.detail, open: true, stays: true,
          action: { label: t('common.try_again'), retry: true, run: () => void restore(backup) },
        });
      } finally {
        if (writing) await refresh();
      }
    });
  };
  return { backups, compareFrom, shown, chosen, selected, select, title, brief, describe, label, needsSwitch, restore, busy };
}
