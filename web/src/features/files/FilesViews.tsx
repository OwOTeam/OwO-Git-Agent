import { ChevronsDownUp, ChevronsUpDown } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { FilesView } from '../../logic/changedTree';
import { useKit } from '../../parts/kit';

interface Props {
  view: FilesView;
  show: (view: FilesView) => void;
  /** Whether there are folders, whether one of them is open, and what folds or unfolds all. */
  folders: { any: boolean; open: boolean; foldAll: () => void };
}

/** Changed files as a list or in their folders. */
export function FilesViews({ view, show, folders: { any, open, foldAll } }: Props) {
  const { t } = useI18n();
  const { IconButton, Views } = useKit();
  return (
    <span className="files-view">
      {view === 'folders' && any && (
        <IconButton icon={open ? ChevronsDownUp : ChevronsUpDown} label={t(open ? 'tree.fold_all' : 'tree.unfold_all')} onClick={foldAll} />
      )}
      <Views
        label={t('files.view')}
        value={view}
        options={[
          { id: 'list', label: t('files.view_list') },
          { id: 'folders', label: t('files.view_folders') },
        ]}
        onChange={(id) => show(id as FilesView)}
      />
    </span>
  );
}
