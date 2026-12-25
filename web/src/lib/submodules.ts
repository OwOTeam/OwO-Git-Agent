import type { Loss } from '../api/submodules';
import type { Translate } from '../i18n';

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
