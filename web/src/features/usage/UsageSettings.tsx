import type { ReactNode } from 'react';
import { useI18n } from '../../i18n';
import { useUsage, type UsageSource, type UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';
import { SettingsTarget } from '../guide/SettingsTarget';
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
  const accounts = (
    <SettingsTarget label={t('quota.show')} from={(opener) => opener?.textContent === t('quota.show')}>
      <div className={`usage-accounts ${names.stack}`}>
        <Plans />
        <Quotas />
      </div>
    </SettingsTarget>
  );
  return (
    <>
      <Views
        label={t('usage.source')}
        value={source}
        options={sources.map((id) => ({ id, label: t(`usage.source_${id}`) }))}
        onChange={(id) => setSource(id as UsageSource)}
      />
      {source !== 'talks' && <p className={names.muted}>{t(`usage.about_${source}`)}</p>}
      {source === 'talks' ? <Talks state={state}>{accounts}</Talks> : <Ledger state={state}>{accounts}</Ledger>}
    </>
  );
}

/** What this program has written down itself: requests to models, and its tasks. */
function Ledger({ state, children }: { state: UsageState; children: ReactNode }) {
  const { t, day: dayText } = useI18n();
  const { Disclose, Problem, names } = useKit();
  const { agents, mayTalks, usage, year, day, measure, setMeasure, editing, edit } = state;
  const { data } = usage;
  return (
    <>
      <Periods state={state} shown={usage} year={year} empty={data?.total.requests === 0}>
        {data && data.total.requests > 0 && <Totals usage={data} />}
      </Periods>
      {year.data && (
        <Calendar state={state} usage={year.data} measure={measure} onMeasure={state.canMeasure ? setMeasure : undefined} />
      )}
      {year.error && !year.data && <Problem error={year.error} onRetry={year.reload} />}
      {year.data && day && <Day state={state} from={year.data.from} to={year.data.to} />}
      {children}
      {!day && data && data.total.requests > 0 && <Breakdown usage={data} state={state} />}
      {!day && data && <Failures usage={data} state={state} />}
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
