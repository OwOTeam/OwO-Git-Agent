import { FileQuestion, Pencil } from 'lucide-react';
import type { ReactNode } from 'react';
import type { ChangeKind, DiffLine, FileChange, FileDiff, Hunk, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { currentLines } from '../../lib/hunks';
import type { Editing } from '../../logic/editing';
import { LineEditor } from '../../features/LineEditor';
import { FileIcon } from '../../parts/FileIcon';
import { Btn, Empty } from '../kit';

export interface PaneProps {
  project: Project;
  status: Status;
  refresh: () => Promise<void>;
}

const LETTERS: Record<ChangeKind, string> = {
  added: 'A',
  modified: 'M',
  deleted: 'D',
  renamed: 'R',
  copied: 'C',
  type_changed: 'T',
  untracked: 'U',
};

interface FilesProps {
  files: FileChange[];
  selected: string | null;
  onSelect: (file: FileChange) => void;
  actions?: (file: FileChange) => ReactNode;
  label: string;
}

/** The whole row can be clicked; buttons for one file are at its end. */
export function Files({ files, selected, onSelect, actions, label }: FilesProps) {
  const { t } = useI18n();
  return (
    <ul className="rows" aria-label={label}>
      {files.map((file) => {
        const cut = file.path.lastIndexOf('/') + 1;
        return (
          <li key={file.path}>
            <button
              type="button"
              className="pickrow"
              aria-current={file.path === selected || undefined}
              title={file.old_path ? `${file.old_path} → ${file.path}` : file.path}
              onClick={() => onSelect(file)}
            >
              <abbr className={`kind ${file.kind}`} title={t(`change.${file.kind}`)}>
                {LETTERS[file.kind]}
              </abbr>
              <FileIcon path={file.path} />
              <span className="name">{file.path.slice(cut)}</span>
              <span className="place">{file.path.slice(0, cut)}</span>
            </button>
            {actions?.(file)}
          </li>
        );
      })}
    </ul>
  );
}

const SIGNS: Record<DiffLine['kind'], string> = { context: ' ', added: '+', removed: '-', no_newline: ' ' };

interface DiffProps {
  diff: FileDiff;
  /** Label and action of the button on every part. */
  part?: { label: string; busy: string | null; run: (hunk: Hunk) => void };
  /** Set where the lines can be changed right here. */
  editing?: Editing;
}

export function Diff({ diff, part, editing }: DiffProps) {
  const { t } = useI18n();
  if (!diff.hunks.length) {
    const reason = diff.binary ? 'diff.binary' : diff.truncated ? 'diff.too_large' : 'diff.empty';
    return <Empty icon={FileQuestion} title={t(reason)} />;
  }
  return (
    <div className="card diff" tabIndex={0} role="region" aria-label={t('diff.label', { path: diff.path })}>
      {diff.hunks.map((hunk, at) => (
        <section key={hunk.fingerprint} className="part">
          {(hunk.header || part || editing) && (
            <div className="part-h">
              <span>{hunk.header}</span>
              {/* One thing at a time: while editing, nothing else is offered. */}
              {editing?.part == null && (
                <div className="part-do">
                  {editing && (
                    <Btn small kind="quiet" icon={Pencil} title={t('edit.hint')} onClick={() => editing.start(at)}>
                      {t('edit.start')}
                    </Btn>
                  )}
                  {part && (
                    <Btn small busy={part.busy === hunk.fingerprint} onClick={() => part.run(hunk)}>
                      {part.label}
                    </Btn>
                  )}
                </div>
              )}
            </div>
          )}
          {editing?.part === at ? (
            <LineEditor editing={editing} first={currentLines(hunk).first} />
          ) : (
            <table>
              <tbody>
                {hunk.lines.map((line, index) => (
                  <tr
                    key={index}
                    className={line.kind}
                    onDoubleClick={editing && line.kind !== 'removed' ? () => editing.start(at, index) : undefined}
                  >
                    <td className="n">{line.old_no}</td>
                    <td className="n">{line.new_no}</td>
                    <td className="t">
                      <span className="sign">{SIGNS[line.kind]}</span>
                      {line.kind === 'no_newline' ? <em>{t('diff.no_newline')}</em> : line.text}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>
      ))}
      {diff.truncated && <p className="hint">{t('diff.truncated')}</p>}
    </div>
  );
}
