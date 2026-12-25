import type { Stage } from '../../api/types';
import { useI18n } from '../../i18n';
import { STAGES } from '../../lib/places';
import type { BoardState } from '../../logic/board';

/** The column for the card that is being written down. */
export function StagePick({ state, className }: { state: BoardState; className: string }) {
  const { t } = useI18n();
  return (
    <select
      className={className}
      value={state.target}
      aria-label={t('board.target')}
      onChange={(event) => state.setTarget(event.target.value as Stage)}
    >
      {STAGES.map((stage) => (
        <option key={stage} value={stage}>
          {t(`board.stage_${stage}`)}
        </option>
      ))}
    </select>
  );
}
