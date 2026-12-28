import { ChartColumn, RefreshCw } from 'lucide-react';
import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { useI18n } from '../../i18n';
import { PERIODS, type Period } from '../../lib/usage';
import type { Resource } from '../../lib/useResource';
import { useAction } from '../../logic/shell';
import type { UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';
import { totalPeriod } from './calendarMarks';

interface Props {
  state: UsageState;
  shown: Resource<{ to: string }>;
  year: Resource<{ to: string }>;
  empty: boolean;
  children: ReactNode;
}

/** Choosing a period also returns from a single day to the totals. */
export function Periods({ state, shown, year, empty, children }: Props) {
  const { t, day } = useI18n();
  const { Button, Card, Empty, Loading, Problem, Views } = useKit();
  const { busy, run } = useAction();
  const { period, setPeriod, choose } = state;
  const to = state.day ? year.data?.to : shown.data?.to ?? year.data?.to;
  const title = t('usage.period_total');
  const talks = state.source === 'talks';
  const refresh = () => run('usage', () => Promise.all([shown.reload(), year.reload()]), false);
  const card = useRef<HTMLDivElement>(null);
  const wasDay = useRef(false);
  // A return from the detail replaces the totals above the calendar, often outside the window.
  useLayoutEffect(() => {
    if (wasDay.current && !state.day) {
      card.current?.scrollIntoView({ block: 'nearest' });
      card.current?.querySelector<HTMLButtonElement>('button[aria-pressed=true]')?.focus({ preventScroll: true });
    }
    wasDay.current = Boolean(state.day);
  }, [state.day]);
  return (
    <div ref={card}>
      <Card title={to ? `${title} · ${day(totalPeriod(to, period).from)} – ${day(to)}` : title}>
        <Views
          label={t('usage.period')}
          value={String(period)}
          options={PERIODS.map((days) => ({ id: String(days), label: t(`usage.days_${days}`) }))}
          onChange={(id) => {
            choose(null);
            setPeriod(Number(id) as Period);
          }}
        />
        {!state.day && (
          <>
            {shown.error && <Problem error={shown.error} onRetry={shown.reload} />}
            {shown.loading && <Loading />}
            {empty && !shown.error && (
              <Empty icon={ChartColumn} title={t(talks ? 'usage.talks_none' : 'usage.none')}>
                <p>{t(talks ? 'usage.talks_none_text' : 'usage.none_text')}</p>
                <Button icon={RefreshCw} busy={busy !== null} onClick={() => void refresh()}>
                  {t('common.try_again')}
                </Button>
              </Empty>
            )}
            {children}
          </>
        )}
      </Card>
    </div>
  );
}
