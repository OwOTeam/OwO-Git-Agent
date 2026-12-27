import { FileQuestion, Pencil } from 'lucide-react';
import type { ReactNode } from 'react';
import type { ChangeKind, DiffLine, FileDiff, Hunk, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { currentLines } from '../../lib/hunks';
import type { Editing } from '../../logic/editing';
import { CodeRows, Pieces, PlainNote, useDiffColours } from '../../features/code';
import { LineEditor } from '../../features/LineEditor';
import { FlatPaths } from '../../features/files/FlatPaths';
import { LineNumber } from '../../features/LineNumber';
import type { FlatFilesProps, PathFile } from '../../parts/kit';
import { LETTERS } from '../../parts/letters';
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

const look = { list: 'rows', row: 'pickrow', name: 'name', folder: 'place', Kind, Button: Btn };

export function Files<File extends PathFile>(props: FlatFilesProps<File>) {
  return <FlatPaths {...props} look={look} />;
}

const SIGNS: Record<DiffLine['kind'], string> = { context: ' ', added: '+', removed: '-', no_newline: ' ' };

interface DiffProps {
  diff: FileDiff;
  /** Label and action of the button on every part. `fixed` says why it cannot be pressed now. */
  part?: { label: string; busy: string | null; fixed?: string; run: (hunk: Hunk) => void };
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
                    <Btn small busy={part.busy === hunk.fingerprint} title={part.fixed} disabled={Boolean(part.fixed)} onClick={() => part.run(hunk)}>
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
