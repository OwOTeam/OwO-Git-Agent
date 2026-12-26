import type { ReactNode } from 'react';
import type { ChangeKind, FileChange } from '../../api/types';
import { useI18n } from '../../i18n';
import type { MenuEntry } from '../../lib/menu';
import { useMenu } from '../../logic/menu';
import { FileIcon } from '../../parts/FileIcon';
import { Gliding } from '../../parts/Gliding';
import { LETTERS } from '../../parts/letters';
import { useFirst } from '../../parts/useFirst';
import { Button } from './ui';

/** What happened to a file. */
export function Kind({ of }: { of: ChangeKind }) {
  const { t } = useI18n();
  return (
    <abbr className={`kind kind--${of}`} title={t(`change.${of}`)}>
      {LETTERS[of]}
    </abbr>
  );
}

interface Props {
  files: FileChange[];
  selected: string | null;
  onSelect: (file: FileChange) => void;
  actions?: (file: FileChange) => ReactNode;
  menu?: (file: FileChange) => MenuEntry[];
  label: string;
  /** Files can go from one list to another of the same name. */
  flock?: string;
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

function Rows({ files, selected, onSelect, actions, menu, label, flock }: Props) {
  const { open } = useMenu();
  return (
    <Gliding flock={flock} className="files" aria-label={label}>
      {files.map((file) => {
        const cut = file.path.lastIndexOf('/') + 1;
        return (
          <li
            key={file.path}
            data-key={`row ${file.path}`}
            className={file.path === selected ? 'files__current' : ''}
            onContextMenu={menu && ((event) => open(event, file.path, menu(file)))}
          >
            <button
              type="button"
              aria-current={file.path === selected || undefined}
              title={file.old_path ? `${file.old_path} → ${file.path}` : file.path}
              onClick={() => onSelect(file)}
            >
              <Kind of={file.kind} />
              <FileIcon path={file.path} />
              <span className="files__name">{file.path.slice(cut)}</span>
              <span className="files__folder">{file.path.slice(0, cut)}</span>
            </button>
            {actions?.(file)}
          </li>
        );
      })}
    </Gliding>
  );
}
