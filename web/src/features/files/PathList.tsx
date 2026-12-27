import { useEffect, useRef, useState, type ReactNode } from 'react';
import { useChangedTree, usePathMatches, type FilesView, type FoldersState } from '../../logic/changedTree';
import { CardTitle } from '../../parts/CardTitle';
import { useKit, type FlatFilesProps, type PathFile } from '../../parts/kit';
import { ChangedFolders, type FolderOptions } from './ChangedFolders';
import { FilesViews } from './FilesViews';
import { NoPathMatches, PathSearch } from './PathSearch';

type RowsProps<File extends PathFile> = FlatFilesProps<File> & FolderOptions & { view: FilesView; folders: FoldersState };

/** The same bounded scroll area and row controls in a stand-alone list or a group. */
export function PathRows<File extends PathFile>({ view, folders, folderActions, folderMenu, folderMark, countLabel, ...props }: RowsProps<File>) {
  const { Files } = useKit();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const list = box.current?.firstElementChild;
    const selected = list?.querySelector('[aria-selected=true], [aria-current=true]');
    if (!list || !selected) return;
    const below = selected.getBoundingClientRect().bottom - list.getBoundingClientRect().bottom;
    if (below > 0) list.scrollTop += below;
  }, [view]);
  return (
    <div className="path-rows" ref={box}>
      {view === 'list' ? (
        <Files {...props} />
      ) : (
        <ChangedFolders {...props} {...{ folders, folderActions, folderMenu, folderMark, countLabel }} />
      )}
    </div>
  );
}

interface Props<File extends PathFile> extends FlatFilesProps<File>, Omit<FolderOptions, 'folderActions'> {
  title: ReactNode;
  folderActions?: (folder: { path: string; tabIndex: number; count: number; files: File[]; searching: boolean }) => ReactNode;
  after?: (matches: File[], searching: boolean) => ReactNode;
  card?: boolean;
  /** For an optional card, which should stay up while its search is in use. */
  hideEmpty?: boolean;
}

export function PathList<File extends PathFile>({ title, files, folderActions, after, card, hideEmpty, ...props }: Props<File>) {
  const { Card } = useKit();
  const [query, setQuery] = useState('');
  const words = query.trim();
  const matches = usePathMatches(files, words);
  const { view, show, folders } = useChangedTree(matches, props.selected, words);
  if (hideEmpty && !files.length && !query) return null;
  const switchFolders = { any: folders.inside.size > 0, open: folders.open, foldAll: () => folders.setAll(!folders.open) };
  const list = (
    <section className="path-list" data-path-search-scope>
      <CardTitle title={title} mark={<FilesViews {...{ view, show }} folders={switchFolders} />} />
      <PathSearch count={files.length} {...{ query, setQuery }} />
      {words && matches.length === 0 ? <NoPathMatches /> : (
        <PathRows
          {...props}
          files={matches}
          {...{ view, folders }}
          folderActions={folderActions && ((path, tabIndex) => folderActions({
            path, tabIndex, count: folders.inside.get(path) ?? 0, files: matches, searching: !!words,
          }))}
        />
      )}
      {after?.(matches, !!words)}
    </section>
  );
  return card ? <Card>{list}</Card> : list;
}
