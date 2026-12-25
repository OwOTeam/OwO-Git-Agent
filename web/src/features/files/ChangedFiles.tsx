import type { ReactNode } from 'react';
import type { FileChange } from '../../api/types';
import { useI18n } from '../../i18n';
import type { MenuEntry } from '../../lib/menu';
import { useChangedTree } from '../../logic/changedTree';
import { CardTitle } from '../../parts/CardTitle';
import { useKit } from '../../parts/kit';
import { ChangedFolders } from './ChangedFolders';
import { FilesViews } from './FilesViews';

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
export function ChangedFiles({ title, label: name, files, selected, onSelect, menu }: Props) {
  const { t } = useI18n();
  const { Files } = useKit();
  const { view, show, folders } = useChangedTree(files, selected);
  const label = name ?? t('history.files');
  const foldAll = () => folders.setAll(!folders.open);
  return (
    <>
      <CardTitle title={title} mark={<FilesViews view={view} show={show} folders={{ any: folders.inside.size > 0, open: folders.open, foldAll }} />} />
      {view === 'list' ? (
        <Files {...{ label, files, selected, onSelect, menu }} />
      ) : (
        <ChangedFolders {...{ label, files, folders, onSelect, menu }} />
      )}
    </>
  );
}
