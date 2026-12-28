import { Boxes, ChevronsDownUp, Eye, EyeOff } from 'lucide-react';
import { useEffect } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { rowId } from '../../lib/tree';
import { useFiles } from '../../logic/files';
import { useMenu } from '../../logic/menu';
import { useTreeMenu } from '../../logic/menus';
import { shortened, useFileModules } from '../../logic/submodules';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { LETTERS } from '../../parts/letters';
import { useFirst } from '../../parts/useFirst';
import { TreeLine, useTreeWalk } from './TreeLine';

interface Props {
  project: Project;
  opened: string | undefined;
  onOpen: (path: string) => void;
  onSelect: (id: string) => void;
}

/** The files of a project, with the marks that Git gives them. */
export function FileTree({ project, opened, onOpen, onSelect }: Props) {
  const { t } = useI18n();
  const { Button, IconButton, Loading, Problem, names } = useKit();
  const state = useFiles(project, opened);
  const menu = useMenu();
  const entries = useTreeMenu(project, onOpen);
  const { list, searching, ignored } = state;
  const parts = useFileModules(project, state, onSelect);
  const { first: rows, left, more } = useFirst(parts.rows, parts.rows.findIndex((row) => row.path === opened) + 1);
  const { box, active, setAt, go, press, onKeyDown } = useTreeWalk({
    rows,
    selected: opened,
    toggle: state.toggle,
    onOpen: (path) => parts.modules.has(path) ? parts.open(path) : onOpen(path),
  });
  useEffect(() => {
    box.current?.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' });
  }, [box, opened]);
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
      {parts.list.error && <Problem error={parts.list.error} onRetry={parts.list.reload} />}
      {(list.loading || (parts.list.loading && !rows.length)) && <Loading />}
      {list.data && !parts.list.loading && !parts.list.error && rows.length === 0 && (
        <p className={names.muted}>{t(searching ? 'tree.no_hits' : 'tree.empty')}</p>
      )}
      <Gliding as="div"
        className="files-tree__rows"
        data-quiet-bars
        role="tree"
        aria-label={t('tree.label', { project: project.name })}
        box={box}
        onKeyDown={onKeyDown}
        hidden={!rows.length}
      >
        {rows.map((row) => {
          const kind = state.marks.kinds.get(row.path);
          const part = !row.folder && parts.modules.get(row.path);
          if (part) {
            const target = part.noted ? t('submodules.noted', { commit: shortened(part.noted) }) : t('submodules.is_conflict');
            const missing = part.standing.is === 'missing' && t('submodules.is_missing');
            const unknown = part.standing.is === 'unknown' && t('switcher.unconfirmed');
            const label = [part.path, t('switcher.module', { project: project.name }), target, missing, unknown].filter(Boolean).join(' · ');
            return (
              <div
                key={part.path}
                className="tree-row"
                role="treeitem"
                aria-level={1}
                aria-selected={false}
                aria-label={label}
                title={label}
                aria-busy={parts.busy === part.path}
                tabIndex={row === active ? 0 : -1}
                data-row={part.path}
                data-path={part.path}
                data-kind-of={kind}
                onClick={() => press(row)}
              >
                <Boxes className="file-icon" size={16} aria-hidden />
                <span className="tree-row__name">{part.path}</span>
                <span className="tree-row__count">{shortened(part.noted)}</span>
                {kind && <abbr className="tree-row__mark" title={t(`change.${kind}`)}>{LETTERS[kind]}</abbr>}
              </div>
            );
          }
          return (
            <TreeLine
              key={rowId(row)}
              row={row}
              selected={row.path === opened}
              reachable={row === active}
              data-kind-of={kind}
              data-ignored={row.ignored || undefined}
              onClick={() => press(row)}
              onContextMenu={(event) => {
                setAt(row);
                menu.open(event, row.path, entries(row, kind, state.marks.fresh.has(row.path)));
              }}
            >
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
              {row.folder && state.marks.folders.has(row.path) && (
                <span className="tree-row__dot" role="img" aria-label={t('tree.changed_inside')} />
              )}
            </TreeLine>
          );
        })}
      </Gliding>
      {left > 0 && <Button kind="quiet" onClick={more}>{t('files.more', { count: left })}</Button>}
      {ignored.more && <p className={names.muted}>{t('tree.ignored_more')}</p>}
      {list.data?.truncated && <p className={names.muted}>{t('tree.truncated')}</p>}
    </div>
  );
}
