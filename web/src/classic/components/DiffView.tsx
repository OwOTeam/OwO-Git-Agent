import { FileQuestion } from 'lucide-react';
import type { DiffLine, FileDiff, Hunk } from '../../api/types';
import { useI18n } from '../../i18n';
import { Button, Empty } from './ui';

interface Props {
  diff: FileDiff;
  /** Label and action of the button on every hunk. */
  hunkAction?: { label: string; busy: string | null; run: (hunk: Hunk) => void };
}

const SIGNS: Record<DiffLine['kind'], string> = { context: ' ', added: '+', removed: '-', no_newline: ' ' };

export function DiffView({ diff, hunkAction }: Props) {
  const { t } = useI18n();
  if (!diff.hunks.length) {
    const reason = diff.binary ? 'diff.binary' : diff.truncated ? 'diff.too_large' : 'diff.empty';
    return <Empty icon={FileQuestion} title={t(reason)} />;
  }
  return (
    <div className="diff" tabIndex={0} role="region" aria-label={t('diff.label', { path: diff.path })}>
      {diff.hunks.map((hunk) => (
        <section key={hunk.fingerprint}>
          {(hunk.header || hunkAction) && (
            <header className="diff__hunk">
              <span>{hunk.header}</span>
              {hunkAction && (
                <Button busy={hunkAction.busy === hunk.fingerprint} onClick={() => hunkAction.run(hunk)}>
                  {hunkAction.label}
                </Button>
              )}
            </header>
          )}
          <table>
            <tbody>
              {hunk.lines.map((line, index) => (
                <tr key={index} className={`line line--${line.kind}`}>
                  <td className="line__no">{line.old_no}</td>
                  <td className="line__no">{line.new_no}</td>
                  <td className="line__text">
                    <span className="line__sign">{SIGNS[line.kind]}</span>
                    {line.kind === 'no_newline' ? <em>{t('diff.no_newline')}</em> : line.text}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      ))}
      {diff.truncated && <p className="hint">{t('diff.truncated')}</p>}
    </div>
  );
}
