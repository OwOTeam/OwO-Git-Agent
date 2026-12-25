import { ChartColumn } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { Measure } from '../../lib/calendar';
import { PERIODS, type Period } from '../../lib/usage';
import { useUsage } from '../../logic/usage';
import { useKit } from '../../parts/kit';
import { Calendar } from './Calendar';
import { Day } from './Day';
import { PriceWindow } from './PriceWindow';
import { Plans } from './Plans';
import { Quotas } from './Quotas';
import { Failures } from './Groups';
import { Breakdown, Totals } from './Sums';
import './usage.css';

/** In the settings: what the models used, and what that cost. */
export function UsageSettings() {
  const { t, day: dayText } = useI18n();
  const { Card, Empty, Loading, Problem, Views, names } = useKit();
  const state = useUsage();
  const { period, setPeriod, agents, usage, year, day, choose, measure, setMeasure, editing, edit } = state;
  const { data } = usage;
  return (
    <>
      <Plans />
      <Quotas />
      <Views
        label={t('usage.source')}
        value={agents ? 'agents' : 'models'}
        options={(['models', 'agents'] as const).map((id) => ({ id, label: t(`usage.source_${id}`) }))}
        onChange={(id) => state.setAgents(id === 'agents')}
      />
      {year.data && (
        <Card title={t('usage.calendar')}>
          {/* Nobody pays for single requests with a plan. */}
          {state.canMeasure && (
            <Views
              label={t('people.measure')}
              value={measure}
              options={(['cost', 'tokens'] as const).map((id) => ({ id, label: t(`usage.measure_${id}`) }))}
              onChange={(id) => setMeasure(id as Measure)}
            />
          )}
          <Calendar usage={year.data} agents={agents} measure={measure} chosen={day} onChoose={choose} />
        </Card>
      )}
      {year.error && !year.data && <Problem error={year.error} onRetry={year.reload} />}
      {year.data && day && <Day state={state} from={year.data.from} to={year.data.to} />}
      {!day && (
        <>
          <Views
            label={t('usage.period')}
            value={String(period)}
            options={PERIODS.map((days) => ({ id: String(days), label: t(`usage.days_${days}`) }))}
            onChange={(id) => setPeriod(Number(id) as Period)}
          />
          {usage.error && <Problem error={usage.error} onRetry={usage.reload} />}
          {usage.loading && <Loading />}
          {data?.total.requests === 0 && (
            <Empty icon={ChartColumn} title={t('usage.none')}>
              <p>{t('usage.none_text')}</p>
            </Empty>
          )}
          {data && data.total.requests > 0 && (
            <>
              <Card>
                <Totals usage={data} />
              </Card>
              <Breakdown usage={data} state={state} />
            </>
          )}
          {data && <Failures usage={data} state={state} />}
        </>
      )}
      {data && (
        <Card>
          <p className={names.muted}>{agents ? t('usage.agents_how') : t('usage.how', { day: dayText(data.prices_checked) })}</p>
          <p className={names.muted}>{t('usage.private')}</p>
        </Card>
      )}
      {editing && <PriceWindow item={editing} onClose={() => edit(null)} onSaved={state.priceSaved} />}
    </>
  );
}
