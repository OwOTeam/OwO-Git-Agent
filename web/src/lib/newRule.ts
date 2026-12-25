import type { NewRule } from '../api/ignore';

export interface Ways {
  /** One for each way to ignore something. */
  ways: NewRule[];
  /** The folders to choose from, from the outside in. */
  folders: NewRule[];
}

/**
 * What can be chosen when something new is ignored. There is a rule for every
 * folder around it, and `folder` says which one is meant: the innermost until
 * somebody chooses. A file with rules cannot name the folder it is in, so then
 * it is the outermost one that it can name.
 */
export function waysToIgnore(rules: NewRule[], folder: string | null): Ways {
  const folders = rules.filter((one) => one.scope === 'folder');
  const meant = folder === null ? folders.at(-1) : (folders.find((one) => one.folder === folder) ?? folders[0]);
  return { ways: [...rules.filter((one) => one.scope !== 'folder'), ...(meant ? [meant] : [])], folders };
}
