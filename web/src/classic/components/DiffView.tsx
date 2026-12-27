import { FileQuestion, Pencil } from 'lucide-react';
import type { ReactNode } from 'react';
import type { DiffLine, FileDiff, Hunk } from '../../api/types';
import { useI18n } from '../../i18n';
import { currentLines } from '../../lib/hunks';
import type { Editing } from '../../logic/editing';
import { CodeRows, Pieces, PlainNote, useDiffColours } from '../../features/code';
import { LineEditor } from '../../features/LineEditor';
import { LineNumber } from '../../features/LineNumber';
import { Button, Empty } from './ui';

interface Props {
  diff: FileDiff;
  /** Label and action of the button on every hunk. `fixed` says why it cannot be pressed now. */
  hunkAction?: { label: string; busy: string | null; fixed?: string; run: (hunk: Hunk) => void };
  /** Set where the lines can be changed right here. */
  editing?: Editing;
  /** Stands for a file that is too large. */
  large?: ReactNode;
  onRemark?: (line: number) => void;
}

const SIGNS: Record<DiffLine['kind'], string> = { context: ' ', added: '+', removed: '-', no_newline: ' ' };

export function DiffView({ diff, hunkAction, editing, large, onRemark }: Props) {
  const { t } = useI18n();
  const { colours, plain } = useDiffColours(diff);
  if (!diff.hunks.length) {
    if (diff.truncated && large) return large;
    const reason = diff.binary ? 'diff.binary' : diff.truncated ? 'diff.too_large' : 'diff.empty';
    return <Empty icon={FileQuestion} title={t(reason)} />;
  }
  return (
    <div className="diff" tabIndex={0} role="region" aria-label={t('diff.label', { path: diff.path })}>
      {plain && <PlainNote />}
      {diff.hunks.map((hunk, at) => (
        <section key={hunk.fingerprint}>
          {(hunk.header || hunkAction || editing) && (
            <header className="diff__hunk">
              <span>{hunk.header}</span>
              {/* One thing at a time: while editing, nothing else is offered. */}
              {editing?.part == null && (
                <div className="diff__actions">
                  {editing && (
                    <Button tone="quiet" icon={Pencil} title={t('edit.hint')} onClick={() => editing.start(at)}>
                      {t('edit.start')}
                    </Button>
                  )}
                  {hunkAction && (
                    <Button busy={hunkAction.busy === hunk.fingerprint} title={hunkAction.fixed} disabled={Boolean(hunkAction.fixed)} onClick={() => hunkAction.run(hunk)}>
                      {hunkAction.label}
                    </Button>
                  )}
                </div>
              )}
            </header>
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
                    className={`line line--${line.kind}`}
                    onDoubleClick={editing && line.kind !== 'removed' ? () => editing.start(at, index) : undefined}
                  >
                    <td className="line__no">{line.old_no}</td>
                    <td className="line__no">
                      <LineNumber line={line} onRemark={onRemark} />
                    </td>
                    <td className="line__text">
                      <span className="line__sign">{SIGNS[line.kind]}</span>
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
