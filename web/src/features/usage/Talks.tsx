import { useState, type ReactNode } from 'react';
import type { TalkUsage, UsageSum } from '../../api/types';
import { useI18n } from '../../i18n';
import type { Measure } from '../../lib/calendar';
import { costKind } from '../../lib/usage';
import { AGENT_NAMES } from '../../logic/agents';
import { useTalkUsage } from '../../logic/talkUsage';
import type { UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';
import { Calendar } from './Calendar';
import { DayCard } from './Day';
import { Periods } from './Periods';
import { Facts, List, Rough } from './Sums';

/** Conversations in a terminal, the desktop program or an editor. Nobody has paid what they would have cost here. */
export function Talks({ state, children }: { state: UsageState; children: ReactNode }) {
  const { t, day: dayText } = useI18n();
  const { Disclose, Note, Problem, names } = useKit();
  const { day } = state;
  const { year, shown } = useTalkUsage(state);
  const [measure, setMeasure] = useState<Measure>('tokens');
  const { data } = shown;
  const some = data && data.total.requests > 0;
  const progress = data?.reading ?? year.data?.reading;
  // Otherwise nobody can say that there was nothing.
  const complete = data && !data.reading && !data.failed.length && !data.unread;
  const [only] = data?.agents.length === 1 ? data.agents : [];
  return (
    <>
      <p className={names.muted}>{t('usage.talks_text')}</p>
      {/* Says why numbers are missing, so it is not folded away. */}
      {only && <p className={names.muted}>{t('usage.talks_only', { name: AGENT_NAMES[only] })}</p>}
      {/* Not announced: it changes every two seconds. */}
      {progress && <Note>{t(progress.all ? 'usage.reading' : 'usage.reading_begins', { ...progress })}</Note>}
      {data?.failed.map((agent) => <Note key={agent}>{t('usage.talks_failed', { name: AGENT_NAMES[agent] })}</Note>)}
      {data && data.unread > 0 && <Note>{t('usage.talks_unread', { count: data.unread })}</Note>}
      <Periods state={state} shown={shown} year={year} empty={Boolean(!some && complete)}>
        {some && <Totals usage={data} />}
      </Periods>
      {year.data && <Calendar state={state} usage={year.data} measure={measure} onMeasure={setMeasure} />}
      {year.error && !year.data && <Problem error={year.error} onRetry={year.reload} />}
      {year.data && day && (
        <DayCard state={state} detail={shown} from={year.data.from} to={year.data.to}>
          {some && <Totals usage={data} />}
          {!some && complete && <p>{t('usage.unused_day')}</p>}
        </DayCard>
      )}
      {children}
      {some && <Lists usage={data} state={state} />}
      {data && (
        <Disclose summary={t('usage.how_title')}>
          <p className={names.muted}>{t('usage.talks_how', { day: dayText(data.prices_checked) })}</p>
          <p className={names.muted}>{t('usage.talks_since')}</p>
          {data.agents.includes('codex') && <p className={names.muted}>{t('usage.talks_speed')}</p>}
          <p className={names.muted}>{t('usage.talks_private')}</p>
        </Disclose>
      )}
    </>
  );
}

/** What it would have cost through the API, always marked as such. */
function Would({ sum }: { sum: UsageSum }) {
  const { t, money } = useI18n();
  const { names } = useKit();
  const kind = costKind(sum);
  const text = kind === 'unknown' ? 'usage.would_unknown' : kind === 'part' ? 'usage.would_least' : 'usage.would';
  return <span className={names.muted}>{t(text, { cost: money(sum.cost) })}</span>;
}

function Totals({ usage: { total } }: { usage: TalkUsage }) {
  const { t, money, number, compact } = useI18n();
  const kind = costKind(total);
  const text = kind === 'part' ? 'usage.at_least' : 'usage.about';
  const would = kind === 'unknown' ? t('usage.would_unknown') : <Rough key="would" text={text} cost={money(total.cost)} />;
  return (
    <Facts
      facts={[
        ['requests', number(total.requests)],
        ['input', compact(total.input), number(total.input)],
        ['cached', compact(total.cached), number(total.cached)],
        ['output', compact(total.output), number(total.output)],
        ['would', would],
      ]}
    />
  );
}

function Lists({ usage, state }: { usage: TalkUsage; state: UsageState }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { unpriced } = usage.total;
  const about = (sum: UsageSum) => ({ sum, tokens: true, price: <Would sum={sum} /> });
  return (
    <>
      {unpriced > 0 && <p className={names.muted}>{t('usage.talks_unpriced', { count: unpriced })}</p>}
      <List
        title={t('usage.models')}
        items={usage.models.map((item) => ({
          key: `${item.agent} ${item.model}`,
          name: item.model,
          more: AGENT_NAMES[item.agent],
          ...about(item),
        }))}
      />
      <List
        title={t('usage.projects')}
        items={usage.projects.map((item) => ({
          key: item.id,
          name: item.name ?? t(item.id ? 'usage.removed_project' : 'usage.other_folder'),
          logo: state.projects.find((project) => project.id === item.id) ?? null,
          ...about(item),
        }))}
      />
      <List
        title={t('usage.programs')}
        items={usage.programs.map((item) => ({
          key: `${item.agent} ${item.program}`,
          name: t(`usage.program_${item.program}`),
          more: AGENT_NAMES[item.agent],
          ...about(item),
        }))}
      />
    </>
  );
}
