import type { DiffLine } from '../api/types';
import { useI18n } from '../i18n';

/** The number of a line. Where remarks are possible, it is the button for one. */
export function LineNumber({ line, onRemark }: { line: DiffLine; onRemark?: (line: number) => void }) {
  const { t } = useI18n();
  const number = line.new_no;
  if (!onRemark || !number) return <>{number}</>;
  return (
    <button
      type="button"
      className="line-remark"
      title={t('task.remark_here')}
      aria-label={t('task.remark_line', { line: number })}
      onClick={() => onRemark(number)}
    >
      {number}
    </button>
  );
}
