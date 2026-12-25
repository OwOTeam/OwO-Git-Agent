import type { Loss, Submodule } from '../api/submodules';
import type { FileChange } from '../api/types';
import type { Translate } from '../i18n';

/** What keeps a submodule from going to the noted commit. */
export type Hurdle = 'conflict' | 'problem' | 'operation' | 'changes';

export function hurdleOf({ standing, problem, operation, changed }: Submodule): Hurdle | null {
  if (standing.is === 'conflict') return 'conflict';
  if (problem) return 'problem';
  if (operation) return 'operation';
  return changed ? 'changes' : null;
}

/**
 * Whether it should follow the project. One that is newer and on a branch does
 * not: somebody works there and will commit it.
 */
export function isBehind({ standing, branch }: Submodule) {
  if (standing.is === 'newer') return branch === null;
  return standing.is !== 'same' && standing.is !== 'conflict';
}

/** Something would be different afterwards. */
export const hasWork = ({ standing, offered }: Submodule) => standing.is !== 'same' || offered !== null;

/** What the service compares with what is there when it starts. */
export const asSeen = ({ path, noted, contact, address, offered }: Submodule) => ({
  path,
  commit: noted,
  url: offered?.url ?? (contact ? address?.url : undefined) ?? null,
});

/** The project can only note another commit. What is changed inside is committed there. */
export const canStage = ({ submodule }: FileChange) => !submodule || submodule.commit;

/** The folder that Git would take for an address: its last part. */
export function folderFrom(url: string): string {
  const last = url.trim().replace(/[/\\]+$/, '').split(/[/\\:]/).pop() ?? '';
  const name = last.replace(/\.git$/i, '');
  return /^\.*$/.test(name) ? '' : name;
}

/** Its own files and history are on this computer. */
export const canOpen = ({ open }: Submodule) => open !== null;

/** Whether its server can be asked for something newer, and the user can go there. */
export const canAdvance = (one: Submodule) => one.open !== null && one.address !== null && !one.offered && !hurdleOf(one);

/** Without an entry of its own in the project, there is nothing to change. */
export const canRedirect = ({ declared, standing }: Submodule) => declared !== null && standing.is !== 'conflict';

/** One in a conflict or in the middle of something can still be needed. */
export const canRemove = ({ standing, operation, problem }: Submodule) =>
  standing.is !== 'conflict' && !operation && problem !== 'taken' && problem !== 'odd';

/** More of them would hide the rest of the line. */
const MOST_IGNORED = 5;

/** What would be lost with a submodule, in one line. */
export function describeLoss(t: Translate, { path, commits, files, backups, ignored, more_ignored }: Loss): string {
  const more = more_ignored || ignored.length > MOST_IGNORED;
  const names = [...ignored.slice(0, MOST_IGNORED), ...(more ? ['…'] : [])];
  const what = [
    commits > 0 && t('submodules.loss_commits', { count: commits }),
    files > 0 && t('submodules.loss_files', { count: files }),
    backups > 0 && t('submodules.loss_backups', { count: backups }),
    names.length > 0 && t('submodules.loss_ignored', { names: names.join(', ') }),
  ];
  return t('submodules.loss', { path, what: what.filter(Boolean).join(' · ') });
}
