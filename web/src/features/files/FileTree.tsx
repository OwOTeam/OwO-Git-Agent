import { ChevronRight, ChevronsDownUp, Eye, EyeOff } from 'lucide-react';
import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type MouseEvent } from 'react';
import type { ChangeKind, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { TreeRow } from '../../lib/tree';
import { treeKey } from '../../lib/treeKeys';
import { useFiles } from '../../logic/files';
import { useMenu } from '../../logic/menu';
import { useTreeMenu } from '../../logic/menus';
import { FileIcon, FolderIcon } from '../../parts/FileIcon';
import { useKit } from '../../parts/kit';
import { useFirst } from '../../parts/useFirst';

const LETTERS: Record<ChangeKind, string> = {
  added: 'A',
  modified: 'M',
  deleted: 'D',
  renamed: 'R',
  copied: 'C',
  type_changed: 'T',
  untracked: 'U',
};

interface Props {
  project: Project;
  opened: string | undefined;
  onOpen: (path: string) => void;
}

/** The files of a project, with the marks that Git gives them. */
export function FileTree({ project, opened, onOpen }: Props) {
  const { t } = useI18n();
  const { Button, IconButton, Loading, Problem, names } = useKit();
  const state = useFiles(project, opened);
  const menu = useMenu();
  const entries = useTreeMenu(project, onOpen);
  const { list, searching, ignored } = state;
  const { first: rows, left, more } = useFirst(state.rows, state.rows.findIndex((row) => row.path === opened) + 1);
  const box = useRef<HTMLDivElement>(null);
  /** The row the keyboard is at. Only this one can be reached with Tab. */
  const [at, setAt] = useState<string | null>(null);
  const active = rows.find((row) => row.path === at) ?? rows.find((row) => row.path === opened) ?? rows[0];
  useEffect(() => {
    box.current?.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' });
  }, [opened]);

  const go = (row: TreeRow | undefined) => {
    if (!row) return;
    setAt(row.path);
    box.current?.querySelector<HTMLElement>(`[data-path="${CSS.escape(row.path)}"]`)?.focus();
  };
  const press = (row: TreeRow) => {
    setAt(row.path);
    if (row.folder) state.toggle(row.path);
    else onOpen(row.path);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (active && treeKey(event.key, rows, active, { go, toggle: (row) => state.toggle(row.path), press })) event.preventDefault();
  };
  return (
    <div className="files-tree">
      <div className="files-tree__find">
        <input
          type="search"
          className={names.input}
          value={state.query}
          placeholder={t('tree.search')}
          aria-label={t('tree.search')}
          onChange={(event) => state.setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'ArrowDown') {
              event.preventDefault();
              go(rows[0]);
            }
            if (event.key === 'Enter' && searching && rows[0]) press(rows[0]);
            // First the search, then the list on a narrow screen.
            if (event.key === 'Escape' && state.query) {
              event.stopPropagation();
              state.setQuery('');
            }
          }}
        />
        <IconButton
          icon={ignored.shown ? Eye : EyeOff}
          label={t(ignored.shown ? 'tree.hide_ignored' : 'tree.show_ignored')}
          onClick={ignored.toggle}
        />
        <IconButton icon={ChevronsDownUp} label={t('tree.fold_all')} onClick={state.foldAll} />
      </div>
      {list.error && !list.data && <Problem error={list.error} onRetry={list.reload} />}
      {ignored.error && <Problem error={ignored.error} onRetry={ignored.reload} />}
      {list.loading && <Loading />}
      {list.data && rows.length === 0 && (
        <p className={names.muted}>{t(searching ? 'tree.no_hits' : 'tree.empty')}</p>
      )}
      <div
        className="files-tree__rows"
        data-quiet-bars
        role="tree"
        aria-label={t('tree.label', { project: project.name })}
        ref={box}
        onKeyDown={onKeyDown}
        hidden={!rows.length}
      >
        {rows.map((row) => (
          <Row
            key={row.path}
            row={row}
            kind={state.marks.kinds.get(row.path)}
            inside={row.folder && state.marks.folders.has(row.path)}
            opened={row.path === opened}
            reachable={row === active}
            onPress={() => press(row)}
            onMenu={(event) => {
              setAt(row.path);
              menu.open(event, row.path, entries(row, state.marks.kinds.get(row.path), state.marks.fresh.has(row.path)));
            }}
          />
        ))}
      </div>
      {left > 0 && <Button onClick={more}>{t('files.more', { count: left })}</Button>}
      {ignored.more && <p className={names.muted}>{t('tree.ignored_more')}</p>}
      {list.data?.truncated && <p className={names.muted}>{t('tree.truncated')}</p>}
    </div>
  );
}

interface RowProps {
  row: TreeRow;
  kind: ChangeKind | undefined;
  /** Something in the folder changed. */
  inside: boolean;
  opened: boolean;
  reachable: boolean;
  onPress: () => void;
  onMenu: (event: MouseEvent) => void;
}

function Row({ row, kind, inside, opened, reachable, onPress, onMenu }: RowProps) {
  const { t } = useI18n();
  return (
    <div
      className="tree-row"
      role="treeitem"
      aria-level={row.depth + 1}
      aria-expanded={row.folder ? row.open : undefined}
      aria-selected={opened}
      tabIndex={reachable ? 0 : -1}
      data-path={row.path}
      data-kind-of={kind}
      data-ignored={row.ignored || undefined}
      title={row.path}
      style={{ '--depth': row.depth } as CSSProperties}
      onClick={onPress}
      onContextMenu={onMenu}
    >
      <span className="tree-row__fold">{row.folder && <ChevronRight size={14} aria-hidden data-open={row.open || undefined} />}</span>
      {row.folder ? <FolderIcon name={row.name} open={row.open} /> : <FileIcon path={row.path} />}
      <span className="tree-row__name">{row.name}</span>
      {kind && (
        <abbr className="tree-row__mark" title={t(`change.${kind}`)}>
          {LETTERS[kind]}
        </abbr>
      )}
      {row.ignored && (
        <abbr className="tree-row__mark" title={t('tree.ignored')}>
          I
        </abbr>
      )}
      {inside && <span className="tree-row__dot" role="img" aria-label={t('tree.changed_inside')} />}
    </div>
  );
}
