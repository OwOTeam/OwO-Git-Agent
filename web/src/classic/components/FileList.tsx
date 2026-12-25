import type { ReactNode } from 'react';
import type { ChangeKind, FileChange } from '../../api/types';
import { useI18n } from '../../i18n';
import type { MenuEntry } from '../../lib/menu';
import { useMenu } from '../../logic/menu';
import { FileIcon } from '../../parts/FileIcon';
import { useFirst } from '../../parts/useFirst';
import { Button } from './ui';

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
  files: FileChange[];
  selected: string | null;
  onSelect: (file: FileChange) => void;
  actions?: (file: FileChange) => ReactNode;
  menu?: (file: FileChange) => MenuEntry[];
  label: string;
}

/** A long list is drawn in parts. */
export function FileList(props: Props) {
  const { t } = useI18n();
  const { first, left, more } = useFirst(props.files);
  return (
    <>
      <Rows {...props} files={first} />
      {left > 0 && <Button onClick={more}>{t('files.more', { count: left })}</Button>}
    </>
  );
}

function Rows({ files, selected, onSelect, actions, menu, label }: Props) {
  const { t } = useI18n();
  const { open } = useMenu();
  return (
    <ul className="files" aria-label={label}>
      {files.map((file) => {
        const cut = file.path.lastIndexOf('/') + 1;
        return (
          <li
            key={file.path}
            className={file.path === selected ? 'files__current' : ''}
            onContextMenu={menu && ((event) => open(event, file.path, menu(file)))}
          >
            <button
              type="button"
              aria-current={file.path === selected || undefined}
              title={file.old_path ? `${file.old_path} → ${file.path}` : file.path}
              onClick={() => onSelect(file)}
            >
              <abbr className={`kind kind--${file.kind}`} title={t(`change.${file.kind}`)}>
                {LETTERS[file.kind]}
              </abbr>
              <FileIcon path={file.path} />
              <span className="files__name">{file.path.slice(cut)}</span>
              <span className="files__folder">{file.path.slice(0, cut)}</span>
            </button>
            {actions?.(file)}
          </li>
        );
      })}
    </ul>
  );
}
