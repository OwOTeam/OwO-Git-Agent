import { CircleAlert, Pencil, RefreshCw, RotateCcw } from 'lucide-react';
import { useState } from 'react';
import type { Quota } from '../../api/types';
import { useI18n } from '../../i18n';
import { share, tier } from '../../lib/quota';
import { useFolds } from '../../lib/folds';
import { usePurseName, useQuotaForm, useQuotaName, useQuotas, useRefreshQuotas } from '../../logic/quota';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { AccountGroup } from './AccountGroup';
import { AccountMark } from './AccountMark';
import { LevelTag } from './LevelTag';

/** What is left with every provider that costs something. */
export function Quotas() {
  const { t, money } = useI18n();
  const { Card, IconButton, Problem, names } = useKit();
  const quotas = useQuotas();
  const folds = useFolds('owo-quota-folds');
  const { refresh, busy } = useRefreshQuotas();
  const nameOf = useQuotaName();
  const keyOf = usePurseName();
  const [editing, edit] = useState<Quota | null>(null);
  if (quotas.error && !quotas.data) return <Problem error={quotas.error} onRetry={quotas.reload} />;
  const all = quotas.data ?? [];
  if (!all.length) return null;
  // The keys and currencies of one provider belong together.
  const providers = [...new Set(all.map((quota) => quota.provider))].map((id) => {
    const purses = all.filter((quota) => quota.provider === id);
    return { id, name: purses[0]!.name, purses };
  });
  // Two amounts of one account look alike without it.
  const hasTwo = (quota: Quota) => all.some((other) => other !== quota && other.provider === quota.provider && other.key === quota.key);
  const worst = (purses: Quota[]) => (['empty', 'low'] as const).find((level) => purses.some((quota) => quota.watched && quota.level === level));
  const brief = (quota: Quota) => {
    const key = keyOf(all, quota);
    if (quota.error || quota.left === null) return `${key}: ${t('talks.unknown')}`;
    return t('quota.brief', { name: key, left: money(Math.max(quota.left, 0), quota.currency) });
  };
  const row = (quota: Quota, marked: boolean) => (
    <Row
      key={[quota.provider, quota.key, quota.currency].join(' ')}
      quota={quota}
      name={nameOf(all, quota)}
      marked={marked}
      showCurrency={hasTwo(quota)}
      onEdit={() => edit(quota)}
    />
  );
  return (
    <Card
      title={t('quota.title')}
      mark={all.some((quota) => quota.reported || quota.error) && (
        <IconButton icon={RefreshCw} label={t('quota.refresh')} busy={busy} onClick={() => void refresh()} />
      )}
    >
      <p className={names.muted}>{t('quota.text')}</p>
      <Gliding className="usage-list" aria-label={t('quota.title')}>
        {providers.map(({ id, name, purses }) =>
          providers.length > 1 && purses.length > 1 ? (
            <AccountGroup
              key={id}
              id={id}
              name={name}
              tags={worst(purses) && <LevelTag level={worst(purses)!} />}
              summary={[purses.map(brief).join(' · ')]}
              state={folds}
            >
              {purses.map((quota) => row(quota, false))}
            </AccountGroup>
          ) : (
            purses.map((quota) => row(quota, providers.length > 1))
          ),
        )}
      </Gliding>
      {editing && <QuotaWindow quota={editing} name={nameOf(all, editing)} onClose={() => edit(null)} />}
    </Card>
  );
}

interface RowProps {
  quota: Quota;
  name: string;
  /** With the two letters of the provider in front. */
  marked: boolean;
  showCurrency: boolean;
  onEdit: () => void;
}

function Row({ quota, name, marked, showCurrency, onEdit }: RowProps) {
  const { t, money, dateTime } = useI18n();
  const { Button, IconButton, Tag, names } = useKit();
  const { reported, watched, currency, start, threshold, left, level, since, unpriced, error } = quota;
  const amount = (value: number | null) => money(Math.max(value ?? 0, 0), currency);
  const bad = watched && (level === 'low' || level === 'empty');
  const unused = left === 0 && level === null;
  const label = showCurrency ? `${name} ${currency}` : name;
  return (
    <li>
      {marked && <AccountMark of={quota.provider} name={quota.name} />}
      <span className="usage-list__text">
        <span className="usage-list__name">
          <strong>{name}</strong>
          {showCurrency && <Tag>{currency}</Tag>}
          {bad && <LevelTag level={level} />}
          {!watched && <Tag tone="open">{t('quota.off')}</Tag>}
        </span>
        {unused && <span className={names.muted}>{t('quota.unused')}</span>}
        {left !== null && !unused && (
          <>
            <span
              className="quota-bar"
              data-left={tier(Math.round(share(left, start)))}
              role="meter"
              aria-label={t('quota.left_of', { name: label })}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(share(left, start))}
              aria-valuetext={amount(left)}
            >
              <span style={{ width: `${share(left, start)}%` }} />
              {threshold !== null && <i style={{ insetInlineStart: `${share(threshold, start)}%` }} />}
            </span>
            <span className={names.muted}>
              {t('quota.of', { start: amount(start) })}
              {watched && threshold !== null && ` · ${t('quota.warns_at', { threshold: amount(threshold) })}`}
            </span>
            <span className={names.muted}>
              {since && t(reported ? 'quota.checked' : 'quota.counted', { time: dateTime(since) })}
              {unpriced > 0 && ` · ${t('quota.unpriced', { count: unpriced })}`}
            </span>
          </>
        )}
        {left === null && !error && (
          <span className={names.muted}>{t(watched ? 'quota.unknown' : 'quota.not_watched')}</span>
        )}
        {error && (
          <span className="quota-failed">
            <CircleAlert size={16} aria-hidden />
            <span>{t('quota.failed', { reason: t(`error.${error}`) })}</span>
          </span>
        )}
      </span>
      {left === null ? (
        <Button icon={Pencil} onClick={onEdit}>{t('quota.set')}</Button>
      ) : (
        <>
          <strong className="usage-list__cost">{amount(left)}</strong>
          <IconButton icon={Pencil} label={t('quota.change', { name: label })} onClick={onEdit} />
        </>
      )}
    </li>
  );
}

function QuotaWindow({ quota, name, onClose }: { quota: Quota; name: string; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Field, Window, names } = useKit();
  const form = useQuotaForm(quota, onClose);
  const field = (name: 'start' | 'threshold', value: string, set: (text: string) => void, usual: string) => (
    <Field
      label={t(`quota.field_${name}`, { currency: quota.currency })}
      hint={t(`quota.hint_${name}${quota.reported || name === 'threshold' ? '' : '_own'}`)}
    >
      <input
        className={names.input}
        inputMode="decimal"
        value={value}
        placeholder={usual}
        data-focus={name === 'start' || undefined}
        onChange={(event) => set(event.target.value)}
      />
    </Field>
  );
  return (
    <Window
      title={t('quota.window', { name })}
      onClose={onClose}
      footer={
        <>
          {quota.left !== null && (
            <Button
              icon={RotateCcw}
              busy={form.busy === 'restart'}
              disabled={!form.valid || form.busy !== null}
              onClick={() => void form.restart()}
            >
              {t('quota.restart')}
            </Button>
          )}
          <Button
            kind="primary"
            busy={form.busy === 'save'}
            disabled={!form.valid || form.busy !== null}
            onClick={() => void form.save()}
          >
            {t('quota.save_credit')}
          </Button>
        </>
      }
    >
      <p className={names.muted}>
        {t(quota.reported ? 'quota.how_reported' : 'quota.how_counted', { name: quota.name })}
      </p>
      {field('start', form.start, form.setStart, form.usualStart)}
      {field('threshold', form.threshold, form.setThreshold, form.usualThreshold)}
      <label className={names.check}>
        <input type="checkbox" checked={form.watched} onChange={(event) => form.setWatched(event.target.checked)} />
        {t('quota.watch')}
      </label>
    </Window>
  );
}
