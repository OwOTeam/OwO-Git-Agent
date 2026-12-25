import { ApiError } from '../../api/client';
import type { ModelUsage, Usage, UsageSum } from '../../api/types';
import { useI18n } from '../../i18n';
import { timeText } from '../../lib/usage';
import type { UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';

export function Tokens({ sum }: { sum: UsageSum }) {
  const { t, compact } = useI18n();
  const count = sum.input + sum.output;
  return <>{t('usage.tokens', { count, number: compact(count) })}</>;
}

/** Whether an agent uses its subscription or a key that is charged. */
export function PaidTag({ paid }: { paid: ModelUsage['paid'] }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  return <Tag tone={paid ? 'plain' : 'warning'}>{t(`usage.paid_${paid ?? 'unknown'}`)}</Tag>;
}

/** They cost nothing. What counts is how long they take. */
export function LocalModels({ usage, state }: { usage: Usage; state: UsageState }) {
  const { t, language, number, compact } = useI18n();
  const { Card, names } = useKit();
  const models = usage.models.filter(({ local }) => local);
  // One day does not say that they were never used.
  if (!models.length && state.day) return null;
  return (
    <Card title={t('usage.local')}>
      <p className={names.muted}>
        {t(models.length ? 'usage.local_text' : state.knowsLocal ? 'usage.local_none_now' : 'usage.local_none')}
      </p>
      {models.length > 0 && (
        <ul className="usage-list" aria-label={t('usage.local')}>
          {models.map((item) => (
            <li key={`${item.provider} ${item.model}`}>
              <span className="usage-list__text">
                <span className="usage-list__name">
                  <strong>{item.model}</strong>
                  <span className={names.muted}>{state.nameOf(item.provider)}</span>
                </span>
                <span className={names.muted}>
                  {t('usage.requests', { count: item.requests, number: number(item.requests) })} ·{' '}
                  {t('usage.in_out', { input: compact(item.input), output: compact(item.output) })}
                </span>
                <span className={names.muted}>
                  {item.time === null
                    ? t('usage.no_time')
                    : [
                        item.timed < item.requests
                          ? t('usage.time_some', { count: item.timed, number: number(item.timed), time: timeText(item.time, language) })
                          : t('usage.time', { time: timeText(item.time, language) }),
                        item.speed !== null && t('usage.speed', { number: number(item.speed) }),
                      ]
                        .filter(Boolean)
                        .join(' · ')}
                </span>
              </span>
              <strong className="usage-list__cost">
                <Tokens sum={item} />
              </strong>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

/** What went wrong, and how often. */
export function Failures({ usage, state }: { usage: Usage; state: UsageState }) {
  const { t, explain, number } = useI18n();
  const { Card, names } = useKit();
  if (!usage.failures.length) return null;
  return (
    <Card title={t('usage.failures')}>
      <p className={names.muted}>{t('usage.failures_text')}</p>
      <ul className="usage-list" aria-label={t('usage.failures')}>
        {usage.failures.map(({ provider, model, code, requests }) => (
          <li key={`${provider} ${model} ${code}`}>
            <span className="usage-list__text">
              <span className="usage-list__name">
                <strong>{model}</strong>
                <span className={names.muted}>{state.nameOf(provider)}</span>
              </span>
              <span>{explain(new ApiError(code, ''))}</span>
            </span>
            <strong className="usage-list__cost">{t('usage.times', { count: requests, number: number(requests) })}</strong>
          </li>
        ))}
      </ul>
    </Card>
  );
}
