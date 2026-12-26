import { useI18n } from '../../i18n';
import type { DeskView } from '../../lib/solid';
import type { DeskViewState } from '../../logic/deskView';
import { useKit } from '../../parts/kit';

/** Solid or flat, and one sentence if the flat view is there although nobody chose it. */
export function DeskViews({ state: { view, why, canChoose, choose } }: { state: DeskViewState }) {
  const { t } = useI18n();
  const { Views, names } = useKit();
  return (
    <div className="desks__view">
      {why && (
        <span className={names.muted} role="status">
          {t(`desks.flat_${why}`)}
        </span>
      )}
      {canChoose && (
        <Views
          label={t('desks.view')}
          value={view}
          options={[
            { id: 'solid', label: t('desks.view_solid') },
            { id: 'flat', label: t('desks.view_flat') },
          ]}
          onChange={(id) => choose(id as DeskView)}
        />
      )}
    </div>
  );
}
