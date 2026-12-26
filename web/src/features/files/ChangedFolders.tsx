import { useEffect, useMemo, type ReactNode } from 'react';
import type { FileChange } from '../../api/types';
import { useI18n } from '../../i18n';
import type { MenuEntry } from '../../lib/menu';
import { rowId } from '../../lib/tree';
import type { FoldersState } from '../../logic/changedTree';
import { useMenu } from '../../logic/menu';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { useFirst } from '../../parts/useFirst';
import { TreeLine, useTreeWalk } from './TreeLine';

interface Props {
  label: string;
  files: FileChange[];
  folders: FoldersState;
  onSelect: (file: FileChange) => void;
  /** For a right click on a file, and on a folder. */
  menu?: (file: FileChange) => MenuEntry[];
  folderMenu?: (path: string) => MenuEntry[];
  /** Buttons at the end of a row. Tab only reaches those of the row that the keyboard is at. */
  actions?: (file: FileChange, tabIndex: number) => ReactNode;
  folderActions?: (path: string, tabIndex: number) => ReactNode;
  /** Something about a folder that has to be seen, in front of its number. */
  folderMark?: (path: string) => ReactNode;
}

/** Changed files in their folders, with the keys that every tree has. */
export function ChangedFolders({ label, files, folders, onSelect, menu, folderMenu, actions, folderActions, folderMark }: Props) {
  const { t, number } = useI18n();
  const { Button, Kind } = useKit();
  const { open } = useMenu();
  const { inside, toggle, chosen } = folders;
  const at = folders.rows.findIndex((row) => rowId(row) === chosen);
  const { first: rows, left, more } = useFirst(folders.rows, at + 1);
  const byPath = useMemo(() => new Map(files.map((file) => [file.path, file])), [files]);
  const { box, active, setAt, press, onKeyDown, following } = useTreeWalk({
    rows,
    selected: chosen,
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
      <Gliding as="div" className="changed-tree" role="tree" aria-label={label} box={box} onKeyDown={onKeyDown} {...following}>
        {rows.map((row) => {
          const { path, folder } = row;
          const file = folder ? undefined : byPath.get(path);
          const count = inside.get(path);
          const entries = folder ? folderMenu?.(path) : file && menu?.(file);
          const tabIndex = row === active ? 0 : -1;
          const buttons = folder ? folderActions?.(path, tabIndex) : file && actions?.(file, tabIndex);
          return (
            <TreeLine
              key={rowId(row)}
              row={row}
              selected={rowId(row) === chosen}
              reachable={row === active}
              mark={file && <Kind of={file.kind} />}
              title={file?.old_path ? `${file.old_path} → ${file.path}` : path}
              onClick={() => press(row)}
              onContextMenu={(event) => {
                if (!entries) return;
                setAt(row);
                open(event, path, entries);
              }}
            >
              {folder && folderMark?.(path)}
              {folder && (
                <span className="tree-row__count" role="img" aria-label={t('files.inside', { count: count! })}>
                  {number(count!)}
                </span>
              )}
              {buttons && (
                <span className="tree-row__actions" onClick={(event) => event.stopPropagation()}>
                  {buttons}
                </span>
              )}
            </TreeLine>
          );
        })}
      </Gliding>
      {left > 0 && <Button onClick={more}>{t('files.more', { count: left })}</Button>}
    </>
  );
}
