import { useMemo, type ReactNode } from 'react';
import { useI18n } from '../../i18n';
import type { MenuEntry } from '../../lib/menu';
import { rowId } from '../../lib/tree';
import type { FoldersState } from '../../logic/changedTree';
import { useMenu } from '../../logic/menu';
import { Gliding } from '../../parts/Gliding';
import { useKit, type FlatFilesProps, type PathFile } from '../../parts/kit';
import { useFirst } from '../../parts/useFirst';
import { TreeLine, useTreeWalk } from './TreeLine';

interface Props<File extends PathFile> extends Omit<FlatFilesProps<File>, 'selected' | 'flock'> {
  folders: FoldersState;
  folderMenu?: (path: string) => MenuEntry[];
  folderActions?: (path: string, tabIndex: number) => ReactNode;
  /** Something about a folder that has to be seen, in front of its number. */
  folderMark?: (path: string) => ReactNode;
  countLabel?: string;
}

export type FolderOptions = Pick<Props<PathFile>, 'folderMenu' | 'folderActions' | 'folderMark' | 'countLabel'>;

/** Changed files in their folders, with the keys that every tree has. */
export function ChangedFolders<File extends PathFile>({
  label, files, folders, onSelect, note, menu, folderMenu, actions, folderActions, folderMark, countLabel = 'files.inside',
}: Props<File>) {
  const { t, number } = useI18n();
  const { Button, Kind } = useKit();
  const { open } = useMenu();
  const { inside, toggle, chosen } = folders;
  const { first: rows, left, more } = useFirst(folders.rows);
  const byPath = useMemo(() => new Map(files.map((file) => [file.path, file])), [files]);
  const { box, active, setAt, press, onKeyDown, following } = useTreeWalk({
    rows,
    selected: chosen,
    toggle,
    onOpen: (path) => onSelect?.(byPath.get(path)!),
  });
  return (
    <>
      <Gliding as="div" className="changed-tree" role="tree" aria-label={label} box={box} data-quiet-bars onKeyDown={onKeyDown} {...following}>
        {rows.map((row) => {
          const { path, folder } = row;
          const file = folder ? undefined : byPath.get(path);
          const count = inside.get(path);
          const canOpenMenu = folder ? folderMenu : menu;
          const tabIndex = row === active ? 0 : -1;
          const buttons = folder ? folderActions?.(path, tabIndex) : file && actions?.(file, tabIndex);
          return (
            <TreeLine
              key={rowId(row)}
              row={row}
              selected={rowId(row) === chosen}
              reachable={row === active}
              mark={file?.kind && <Kind of={file.kind} />}
              title={file?.old_path ? `${file.old_path} → ${file.path}` : path}
              pathFile={file ? (onSelect ? 'open' : '') : undefined}
              onClick={() => press(row)}
              onContextMenu={canOpenMenu && ((event) => {
                const entries = folder ? folderMenu?.(path) : file && menu?.(file);
                if (!entries) return;
                setAt(row);
                open(event, path, entries);
              })}
            >
              {file && note?.(file)}
              {folder && folderMark?.(path)}
              {folder && (
                <span className="tree-row__count" role="img" aria-label={t(countLabel, { count: count! })}>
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
      {left > 0 && <Button kind="quiet" onClick={more}>{t('files.more', { count: left })}</Button>}
    </>
  );
}
