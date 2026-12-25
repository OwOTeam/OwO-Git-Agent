import { ArrowLeft, ChevronLeft, ChevronRight } from 'lucide-react';
import { useEffect, useRef } from 'react';
import type { DayCredit } from '../../api/types';
import { useI18n } from '../../i18n';
import { addDays } from '../../lib/calendar';
import { useQuotaName, useQuotas } from '../../logic/quota';
import type { UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';
import { Failures } from './Groups';
import { Breakdown, Totals } from './Sums';

/** Everything about one day: what was asked, what it took, and what was left afterwards. */
export function Day({ state, from, to }: { state: UsageState; from: string; to: string }) {
  const { t, fullDay } = useI18n();
  const { Button, Card, IconButton, Loading, Problem, names } = useKit();
  const { agents, day, choose, detail } = state;
  const top = useRef<HTMLDivElement>(null);
  const { data } = detail;
  // What was clicked is above, and what it shows can be below the window.
  useEffect(() => {
    if (data) top.current!.scrollIntoView({ block: 'nearest' });
  }, [day, data === undefined]);
  if (!day) return null;
  return (
    <>
      <div ref={top} className="usage-day">
        <Card title={fullDay(day)}>
          <div className={names.row}>
            <Button icon={ArrowLeft} onClick={() => choose(null)}>
              {t('usage.back')}
            </Button>
            <IconButton
              icon={ChevronLeft}
              label={t('usage.day_before')}
              disabled={day <= from}
              onClick={() => choose(addDays(day, -1))}
            />
            <IconButton
              icon={ChevronRight}
              label={t('usage.day_after')}
              disabled={day >= to}
              onClick={() => choose(addDays(day, 1))}
            />
          </div>
          {detail.error && <Problem error={detail.error} onRetry={detail.reload} />}
          {detail.loading && <Loading />}
          {data && (data.usage.total.requests ? <Totals usage={data.usage} cached /> : <p>{t('usage.unused_day')}</p>)}
        </Card>
      </div>
      {data && !agents && <Credit credit={data.credit} />}
      {data && data.usage.total.requests > 0 && <Breakdown usage={data.usage} state={state} />}
      {data && <Failures usage={data.usage} state={state} />}
    </>
  );
}

function Credit({ credit }: { credit: DayCredit[] }) {
  const { t, money } = useI18n();
  const { Card, Tag, names } = useKit();
  const nameOf = useQuotaName();
  const quotas = useQuotas().data ?? [];
  // Models on this computer have no credit.
  if (!credit.length && !quotas.length) return null;
  const tell = ({ before, used, added, reported, currency }: DayCredit) => {
    const amount = (value: number) => money(value, currency);
    return [
      t('usage.credit_before', { amount: amount(before) }),
      used > 0 && t('usage.credit_used', { amount: amount(used) }),
      added > 0 && t('usage.credit_added', { amount: amount(added) }),
      !used && !added && t('usage.credit_same'),
      !reported && t('usage.credit_guess'),
    ].filter(Boolean);
  };
  return (
    <Card title={t('usage.credit')}>
      {!credit.length && <p className={names.muted}>{t('usage.credit_none')}</p>}
      <ul className="usage-list" aria-label={t('usage.credit')}>
        {credit.map((item) => (
          <li key={[item.provider, item.key, item.currency].join(' ')}>
            <span className="usage-list__text">
              <span className="usage-list__name">
                <strong>{nameOf(credit, item)}</strong>
                <Tag>{item.currency}</Tag>
              </span>
              <span className={names.muted}>{tell(item).join(' · ')}</span>
            </span>
            <strong className="usage-list__cost">{t('usage.credit_left', { amount: money(item.after, item.currency) })}</strong>
          </li>
        ))}
      </ul>
    </Card>
  );
}
