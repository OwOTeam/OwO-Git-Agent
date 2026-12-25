import { ChevronsDownUp, ChevronsUpDown } from 'lucide-react';
import { useEffect, useMemo, type ReactNode } from 'react';
import type { FileChange } from '../../api/types';
import { useI18n } from '../../i18n';
import type { MenuEntry } from '../../lib/menu';
import { rowId } from '../../lib/tree';
import { useChangedTree, type FilesView } from '../../logic/changedTree';
import { useMenu } from '../../logic/menu';
import { CardTitle } from '../../parts/CardTitle';
import { useKit } from '../../parts/kit';
import { useFirst } from '../../parts/useFirst';
import { TreeLine, useTreeWalk } from './TreeLine';

interface Props {
  title: ReactNode;
  files: FileChange[];
  selected: string | null;
  onSelect: (file: FileChange) => void;
  /** For a right click on a file. */
  menu?: (file: FileChange) => MenuEntry[];
}

/**
 * What a commit or a comparison changed: a list, or the folders it is in.
 * Needs a `key` of its own for every commit, so that all folders start open.
 */
export function ChangedFiles({ title, files, selected, onSelect, menu }: Props) {
  const { t } = useI18n();
  const { Files, IconButton, Views } = useKit();
  const state = useChangedTree(files, selected);
  const { view, inside, open } = state;
  const label = t('history.files');
  return (
    <>
      <CardTitle
        title={title}
        mark={
          <span className="files-view">
            {view === 'folders' && inside.size > 0 && (
              <IconButton
                icon={open ? ChevronsDownUp : ChevronsUpDown}
                label={t(open ? 'tree.fold_all' : 'tree.unfold_all')}
                onClick={state.foldAll}
              />
            )}
            <Views
              label={t('files.view')}
              value={view}
              options={[
                { id: 'list', label: t('files.view_list') },
                { id: 'folders', label: t('files.view_folders') },
              ]}
              onChange={(id) => state.show(id as FilesView)}
            />
          </span>
        }
      />
      {view === 'list' ? (
        <Files {...{ label, files, selected, onSelect, menu }} />
      ) : (
        <Folders {...{ label, files, selected, onSelect, menu, state }} />
      )}
    </>
  );
}

interface FoldersProps extends Omit<Props, 'title'> {
  label: string;
  state: ReturnType<typeof useChangedTree>;
}

function Folders({ label, files, selected, onSelect, menu, state }: FoldersProps) {
  const { t, number } = useI18n();
  const { Button, Kind } = useKit();
  const { open } = useMenu();
  const { inside, toggle } = state;
  const at = state.rows.findIndex((row) => !row.folder && row.path === selected);
  const { first: rows, left, more } = useFirst(state.rows, at + 1);
  const byPath = useMemo(() => new Map(files.map((file) => [file.path, file])), [files]);
  const { box, active, setAt, press, onKeyDown } = useTreeWalk({
    rows,
    selected: selected ?? undefined,
    toggle,
    onOpen: (path) => onSelect(byPath.get(path)!),
  });
  // Only this area scrolls, and never the page around it.
  useEffect(() => {
    const area = box.current;
    const row = area?.querySelector('[aria-selected=true]');
    if (!area || !row) return;
    const below = row.getBoundingClientRect().bottom - area.getBoundingClientRect().bottom;
    if (below > 0) area.scrollTop += below;
  }, [box]);
  return (
    <>
      <div className="changed-tree" role="tree" aria-label={label} ref={box} onKeyDown={onKeyDown}>
        {rows.map((row) => {
          const file = byPath.get(row.path);
          const count = inside.get(row.path);
          return (
            <TreeLine
              key={rowId(row)}
              row={row}
              selected={!row.folder && row.path === selected}
              reachable={row === active}
              mark={!row.folder && file && <Kind of={file.kind} />}
              title={file?.old_path ? `${file.old_path} → ${file.path}` : row.path}
              onClick={() => press(row)}
              onContextMenu={(event) => {
                if (row.folder || !file || !menu) return;
                setAt(row);
                open(event, row.path, menu(file));
              }}
            >
              {row.folder && (
                <span className="tree-row__count" role="img" aria-label={t('files.inside', { count: count! })}>
                  {number(count!)}
                </span>
              )}
            </TreeLine>
          );
        })}
      </div>
      {left > 0 && <Button onClick={more}>{t('files.more', { count: left })}</Button>}
    </>
  );
}
