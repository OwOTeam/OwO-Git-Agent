import type { Forecast } from '../api/forecast';
import type { Backup, FileChange, Status, TouchedFile } from '../api/types';
import type { Translate } from '../i18n';
import type { Question } from './shell';

/** A backup for a deleted (or previously unnamed) branch only creates a branch. */
export function movesBranch(backup: Backup, status: Pick<Status, 'branch' | 'head'>) {
  const stays = ['switch', 'push', 'delete', 'discard', 'stash'].includes(backup.action);
  return !stays && (status.branch ?? '') === backup.branch ? status.head : null;
}

function restoredGroups(t: Translate, files: TouchedFile[] | FileChange[]) {
  const groups = [
    { title: t('backup.added'), items: [] as string[] },
    { title: t('backup.modified'), items: [] as string[] },
    { title: t('branch.leave_folder'), items: [] as string[] },
  ];
  for (const file of files) {
    const { kind, path } = file;
    if (kind === 'deleted' || kind === 'D') groups[2]!.items.push(path);
    else if (['added', 'untracked', 'A', 'U'].includes(kind)) groups[0]!.items.push(path);
    else groups[1]!.items.push('old_path' in file && file.old_path ? `${file.old_path} → ${path}` : path);
  }
  return groups.filter(({ items }) => items.length);
}

type Changed = Pick<Status, 'unstaged' | 'staged' | 'conflicts'>;

export function changedPaths({ unstaged, staged, conflicts }: Changed) {
  return [...new Set([...unstaged, ...staged, ...conflicts].map(({ path }) => path))];
}

/** Whether aborting can discard work already resolved in this run. */
export const mayDropResolved = ({ operation, staged, unstaged }: Pick<Status, 'operation' | 'staged' | 'unstaged'>) =>
  (operation?.step ?? 0) > 1 || staged.length > 0 || unstaged.length > 0;

/** Git abort can leave manual edits in the working tree after unstaging. */
export function afterAbort(t: Translate, { rehearsal }: Forecast, status: Changed): Question['groups'] {
  const after = rehearsal && !rehearsal.unknown ? rehearsal.after : undefined;
  const paths = after ? [...after.unstaged, ...after.staged] : [...status.unstaged, ...status.staged];
  const items = [...new Set(paths.map(({ path }) => path))];
  if (!items.length) return undefined;
  return [{ title: t(after ? 'operation.abort_kept' : 'operation.abort_may_keep'), items }];
}

export function restoreQuestion(
  t: Translate,
  { rehearsal }: Forecast,
  backup: Backup,
  descriptions: string[],
  fallback: string | FileChange[],
): Question {
  const lines = [...descriptions];
  const known = rehearsal && !rehearsal.unknown;
  const files = known ? rehearsal.files : fallback;
  if (typeof files === 'string') lines.push(files);
  else if (known && rehearsal.files_total > rehearsal.files.length) lines.push(t('ignore.kept_limit'));
  return {
    title: t('backup.restore_title'),
    lines,
    groups: typeof files === 'string' ? undefined : restoredGroups(t, files),
    items: [backup.commit.slice(0, 8)],
    confirm: t('backup.restore'),
  };
}

/** A failing stash apply can already have put some files back. */
export function partialRestore(t: Translate, previous: Changed, now: Changed): string {
  const before = new Set(changedPaths(previous));
  const conflicts = new Set(now.conflicts.map(({ path }) => path));
  return [
    ...changedPaths(now)
      .filter((path) => !before.has(path) && !conflicts.has(path))
      .map((path) => `${t('backup.written')} · ${path}`),
    ...[...conflicts].map((path) => `${t('tab.conflicts')} · ${path}`),
  ].join('\n');
}
