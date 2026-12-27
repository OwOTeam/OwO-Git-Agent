import { ChartColumn } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { Measure } from '../../lib/calendar';
import { useUsage, type UsageSource, type UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';
import { Calendar } from './Calendar';
import { Day } from './Day';
import { Periods } from './Periods';
import { PriceWindow } from './PriceWindow';
import { Plans } from './Plans';
import { Quotas } from './Quotas';
import { Failures } from './Groups';
import { Breakdown, Totals } from './Sums';
import { Talks } from './Talks';
import './usage.css';

/** In the settings: what the models used, and what that cost. */
export function UsageSettings() {
  const { t } = useI18n();
  const { Views, names } = useKit();
  const state = useUsage();
  const { source, setSource, mayTalks } = state;
  const sources: UsageSource[] = mayTalks ? ['models', 'agents', 'talks'] : ['models', 'agents'];
  return (
    <>
      <Plans />
      <Quotas />
      <Views
        label={t('usage.source')}
        value={source}
        options={sources.map((id) => ({ id, label: t(`usage.source_${id}`) }))}
        onChange={(id) => setSource(id as UsageSource)}
      />
      {source !== 'talks' && <p className={names.muted}>{t(`usage.about_${source}`)}</p>}
      {source === 'talks' ? <Talks state={state} /> : <Ledger state={state} />}
    </>
  );
}

/** What this program has written down itself: requests to models, and its tasks. */
function Ledger({ state }: { state: UsageState }) {
  const { t, day: dayText } = useI18n();
  const { Card, Disclose, Empty, Loading, Problem, Views, names } = useKit();
  const { source, agents, mayTalks, usage, year, day, choose, measure, setMeasure, editing, edit } = state;
  const { data } = usage;
  return (
    <>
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
          <Calendar usage={year.data} source={source} measure={measure} chosen={day} onChoose={choose} />
        </Card>
      )}
      {year.error && !year.data && <Problem error={year.error} onRetry={year.reload} />}
      {year.data && day && <Day state={state} from={year.data.from} to={year.data.to} />}
      {!day && (
        <>
          <Periods state={state} />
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
        <>
          {agents && !mayTalks && <p className={names.muted}>{t('usage.talks_hint')}</p>}
          <Disclose summary={t('usage.how_title')}>
            <p className={names.muted}>{agents ? t('usage.agents_how') : t('usage.how', { day: dayText(data.prices_checked) })}</p>
            <p className={names.muted}>{t('usage.private')}</p>
          </Disclose>
        </>
      )}
      {editing && <PriceWindow item={editing} onClose={() => edit(null)} onSaved={state.priceSaved} />}
    </>
  );
}
