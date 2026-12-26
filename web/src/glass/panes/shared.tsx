import { FileQuestion, Pencil } from 'lucide-react';
import type { ReactNode } from 'react';
import type { ChangeKind, DiffLine, FileChange, FileDiff, Hunk, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { currentLines } from '../../lib/hunks';
import type { MenuEntry } from '../../lib/menu';
import type { Editing } from '../../logic/editing';
import { useMenu } from '../../logic/menu';
import { CodeRows, Pieces, PlainNote, useDiffColours } from '../../features/code';
import { LineEditor } from '../../features/LineEditor';
import { LineNumber } from '../../features/LineNumber';
import { FileIcon } from '../../parts/FileIcon';
import { Gliding } from '../../parts/Gliding';
import { LETTERS } from '../../parts/letters';
import { useFirst } from '../../parts/useFirst';
import { Btn, Empty } from '../kit';

export interface PaneProps {
  project: Project;
  status: Status;
  refresh: () => Promise<void>;
}

/** What happened to a file. */
export function Kind({ of }: { of: ChangeKind }) {
  const { t } = useI18n();
  return (
    <abbr className={`kind ${of}`} title={t(`change.${of}`)}>
      {LETTERS[of]}
    </abbr>
  );
}

interface FilesProps {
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
export function Files(props: FilesProps) {
  const { t } = useI18n();
  const { first, left, more } = useFirst(props.files);
  return (
    <>
      <Rows {...props} files={first} />
      {left > 0 && <Btn onClick={more}>{t('files.more', { count: left })}</Btn>}
    </>
  );
}

/** The whole row can be clicked; buttons for one file are at its end. */
function Rows({ files, selected, onSelect, actions, menu, label, flock }: FilesProps) {
  const { open } = useMenu();
  return (
    <Gliding flock={flock} className="rows" aria-label={label}>
      {files.map((file) => {
        const cut = file.path.lastIndexOf('/') + 1;
        return (
          <li key={file.path} data-key={`row ${file.path}`} onContextMenu={menu && ((event) => open(event, file.path, menu(file)))}>
            <button
              type="button"
              className="pickrow"
              aria-current={file.path === selected || undefined}
              title={file.old_path ? `${file.old_path} → ${file.path}` : file.path}
              onClick={() => onSelect(file)}
            >
              <Kind of={file.kind} />
              <FileIcon path={file.path} />
              <span className="name">{file.path.slice(cut)}</span>
              <span className="place">{file.path.slice(0, cut)}</span>
            </button>
            {actions?.(file)}
          </li>
        );
      })}
    </Gliding>
  );
}

const SIGNS: Record<DiffLine['kind'], string> = { context: ' ', added: '+', removed: '-', no_newline: ' ' };

interface DiffProps {
  diff: FileDiff;
  /** Label and action of the button on every part. */
  part?: { label: string; busy: string | null; run: (hunk: Hunk) => void };
  /** Set where the lines can be changed right here. */
  editing?: Editing;
  /** Stands for a file that is too large. */
  large?: ReactNode;
  onRemark?: (line: number) => void;
}

export function Diff({ diff, part, editing, large, onRemark }: DiffProps) {
  const { t } = useI18n();
  const { colours, plain } = useDiffColours(diff);
  if (!diff.hunks.length) {
    if (diff.truncated && large) return large;
    const reason = diff.binary ? 'diff.binary' : diff.truncated ? 'diff.too_large' : 'diff.empty';
    return <Empty icon={FileQuestion} title={t(reason)} />;
  }
  return (
    <div className="card diff" tabIndex={0} role="region" aria-label={t('diff.label', { path: diff.path })}>
      {plain && <PlainNote />}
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
            <LineEditor editing={editing} first={currentLines(hunk).first} path={diff.path} />
          ) : (
            <table>
              <CodeRows
                lines={hunk.lines}
                row={(line, index, near) => (
                  <tr
                    key={index}
                    className={line.kind}
                    onDoubleClick={editing && line.kind !== 'removed' ? () => editing.start(at, index) : undefined}
                  >
                    <td className="n">{line.old_no}</td>
                    <td className="n">
                      <LineNumber line={line} onRemark={onRemark} />
                    </td>
                    <td className="t">
                      <span className="sign">{SIGNS[line.kind]}</span>
                      {line.kind === 'no_newline' ? (
                        <em>{t('diff.no_newline')}</em>
                      ) : near && colours?.[at]?.[index] ? (
                        <Pieces pieces={colours[at][index]} />
                      ) : (
                        line.text
                      )}
                    </td>
                  </tr>
                )}
              />
            </table>
          )}
        </section>
      ))}
      {diff.truncated && <p className="hint">{t('diff.truncated')}</p>}
    </div>
  );
}
