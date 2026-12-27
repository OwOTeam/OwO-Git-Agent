import type { ReactNode } from 'react';
import type { FileChange } from '../../api/types';
import { useI18n } from '../../i18n';
import type { MenuEntry } from '../../lib/menu';
import { PathList } from './PathList';

interface Props {
  title: ReactNode;
  /** What the list is called, if it is not the files of a commit. */
  label?: string;
  files: FileChange[];
  selected: string | null;
  onSelect: (file: FileChange) => void;
  /** For a right click on a file. */
  menu?: (file: FileChange) => MenuEntry[];
}

/**
 * What a commit, a comparison or a task changed: a list, or the folders it is in.
 * Needs a `key` of its own for every commit, so that all folders start open.
 */
export function ChangedFiles({ label, ...props }: Props) {
  const { t } = useI18n();
  return <PathList {...props} label={label ?? t('history.files')} />;
}
