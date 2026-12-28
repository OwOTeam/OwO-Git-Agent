import { useMemo, type ComponentType } from 'react';
import type { ChangeKind } from '../../api/types';
import { useI18n } from '../../i18n';
import type { TreeRow } from '../../lib/tree';
import { useMenu } from '../../logic/menu';
import { FileIcon } from '../../parts/FileIcon';
import { Gliding } from '../../parts/Gliding';
import type { ButtonProps, FlatFilesProps, PathFile } from '../../parts/kit';
import { useFirst } from '../../parts/useFirst';
import { useTreeWalk } from './TreeLine';

interface Look {
  list: string;
  current?: string;
  row?: string;
  name: string;
  folder: string;
  Kind: ComponentType<{ of: ChangeKind }>;
  Button: ComponentType<ButtonProps>;
}

const noFolders = () => {};

/** The flat view uses the same keys as the folder view, with a button for each selectable file. */
export function FlatPaths<File extends PathFile>({ files, selected, onSelect, note, actions, menu, label, flock, look }: FlatFilesProps<File> & { look: Look }) {
  const { t } = useI18n();
  const { open } = useMenu();
  const { first, left, more } = useFirst(files);
  const rows = useMemo<TreeRow[]>(() => first.map(({ path }) => ({
    path, name: path.slice(path.lastIndexOf('/') + 1), depth: 0, folder: false, open: false, ignored: false,
  })), [first]);
  const { box, active, onKeyDown, following } = useTreeWalk<HTMLUListElement>({
    rows,
    selected: selected ?? undefined,
    toggle: noFolders,
    onOpen: noFolders, // Enter on a file button is handled by the browser.
  });
  const { Kind, Button } = look;
  const Main = onSelect ? 'button' : 'div';
  return (
    <>
      <Gliding box={box} flock={flock} className={look.list} aria-label={label} data-quiet-bars onKeyDown={onKeyDown} {...following}>
        {rows.map((row, index) => {
          const file = first[index]!;
          const current = file.path === selected;
          const tabIndex = row === active ? 0 : -1;
          return (
            <li
              key={file.path}
              data-key={`row ${file.path}`}
              data-row-owner={file.path}
              className={current ? look.current : undefined}
              onContextMenu={menu && ((event) => open(event, file.path, menu(file)))}
            >
              <Main
                type={onSelect ? 'button' : undefined}
                className={`flat-path__main ${look.row ?? ''}`}
                aria-current={current || undefined}
                title={file.old_path ? `${file.old_path} → ${file.path}` : file.path}
                onClick={onSelect && (() => onSelect(file))}
                tabIndex={tabIndex}
                data-row={file.path}
                data-path-file={onSelect ? 'open' : ''}
              >
                {file.kind && <Kind of={file.kind} />}
                <FileIcon path={file.path} />
                <span className="flat-path__text">
                  <span className={look.name} data-copyable={!onSelect || undefined}>{row.name}</span>
                  <span className={look.folder} data-copyable={!onSelect || undefined}>{file.path.slice(0, -row.name.length)}</span>
                </span>
                {note?.(file)}
              </Main>
              {actions?.(file, tabIndex)}
            </li>
          );
        })}
      </Gliding>
      {left > 0 && <Button kind="quiet" onClick={more}>{t('files.more', { count: left })}</Button>}
    </>
  );
}
