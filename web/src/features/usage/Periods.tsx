import { useI18n } from '../../i18n';
import { PERIODS, type Period } from '../../lib/usage';
import type { UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';

/** Which days are added up below the calendar. */
export function Periods({ state: { period, setPeriod } }: { state: UsageState }) {
  const { t } = useI18n();
  const { Views } = useKit();
  return (
    <Views
      label={t('usage.period')}
      value={String(period)}
      options={PERIODS.map((days) => ({ id: String(days), label: t(`usage.days_${days}`) }))}
      onChange={(id) => setPeriod(Number(id) as Period)}
    />
  );
}
