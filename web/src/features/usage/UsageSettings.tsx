import { ChartColumn, Pencil } from 'lucide-react';
import type { ReactNode } from 'react';
import type { ModelUsage, UsageSum } from '../../api/types';
import { useI18n } from '../../i18n';
import { costKind, perMillion, PERIODS, usageBars, type Period } from '../../lib/usage';
import { useUsage, type UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';
import { Bars } from '../people/Bars';
import { PriceWindow } from './PriceWindow';
import { Quotas } from './Quotas';
import './usage.css';

/** In the settings: what the models used, and what that cost. */
export function UsageSettings() {
  const { t, day } = useI18n();
  const { Card, Empty, IconButton, Loading, Note, Problem, Tag, Views, names } = useKit();
  const state = useUsage();
  const { period, setPeriod, usage, editing, edit, nameOf } = state;
  const { data } = usage;
  return (
    <>
      <Quotas />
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
          <Totals sum={data.total} />
          {data.total.unpriced > 0 && <Note>{t('usage.unpriced', { count: data.total.unpriced })}</Note>}
          <Chart state={state} />
          <List
            title={t('usage.models')}
            items={data.models.map((item) => ({
              key: `${item.provider} ${item.model} ${item.local}`,
              name: item.model,
              more: nameOf(item.provider),
              sum: item,
              local: item.local,
              price: !item.local && <PriceText item={item} />,
              mark: item.own_price && !item.local && <Tag>{t('usage.own_price')}</Tag>,
              action: !item.local && (
                <IconButton
                  icon={Pencil}
                  label={t('usage.change_price', { model: item.model })}
                  onClick={() => edit(item)}
                />
              ),
            }))}
          />
          <List
            title={t('usage.projects')}
            items={data.projects.map((item) => ({
              key: item.id,
              name: item.name ?? t(item.id ? 'usage.removed_project' : 'usage.no_project'),
              sum: item,
            }))}
          />
          <List
            title={t('usage.features')}
            items={data.features.map((item) => ({
              key: item.feature,
              name: t(`usage.feature_${item.feature}`),
              sum: item,
            }))}
          />
        </>
      )}
      {data && (
        <Card>
          <p className={names.muted}>{t('usage.how', { day: day(data.prices_checked) })}</p>
          <p className={names.muted}>{t('usage.private')}</p>
        </Card>
      )}
      {editing && (
        <PriceWindow
          item={editing}
          onClose={() => edit(null)}
          onSaved={() => {
            edit(null);
            void usage.reload();
          }}
        />
      )}
    </>
  );
}

/** `$1.20`, or why there is no number. */
function Cost({ sum, local }: { sum: UsageSum; local?: boolean }) {
  const { t, money } = useI18n();
  const kind = costKind(sum, local);
  if (kind === 'local') return <>{t('usage.free')}</>;
  if (kind === 'unknown') return <>{t('usage.unknown')}</>;
  return <>{kind === 'part' ? t('usage.at_least', { cost: money(sum.cost) }) : money(sum.cost)}</>;
}

function Totals({ sum }: { sum: UsageSum }) {
  const { t, number, compact } = useI18n();
  const { Card, names } = useKit();
  const facts: [string, ReactNode, string?][] = [
    ['cost', <Cost key="cost" sum={sum} />],
    ['requests', number(sum.requests)],
    ['input', compact(sum.input), number(sum.input)],
    ['output', compact(sum.output), number(sum.output)],
  ];
  return (
    <Card>
      <dl className="usage-total">
        {facts.map(([name, value, exact]) => (
          <div key={name}>
            <dt className={names.muted}>{t(`usage.total_${name}`)}</dt>
            <dd title={exact}>{value}</dd>
          </div>
        ))}
      </dl>
    </Card>
  );
}

function Chart({ state }: { state: UsageState }) {
  const { t, compact, money } = useI18n();
  const { Card, Views } = useKit();
  const { measure, setMeasure, usage } = state;
  const bars = usageBars(usage.data!).map(({ from, to, ...bar }) => ({ from, to, value: bar[measure] }));
  const tell = (value: number) =>
    measure === 'cost' ? money(value) : t('usage.tokens', { count: value, number: compact(value) });
  return (
    <Card title={t('usage.over_time')}>
      <div className="usage-chart">
        <Views
          label={t('people.measure')}
          value={measure}
          options={(['cost', 'tokens'] as const).map((id) => ({ id, label: t(`usage.measure_${id}`) }))}
          onChange={(id) => setMeasure(id as 'cost' | 'tokens')}
        />
        <Bars
          large
          bars={bars}
          highest={Math.max(...bars.map((bar) => bar.value))}
          label={t('usage.chart', { measure: t(`usage.measure_${measure}`) })}
          tell={tell}
          scale={measure === 'cost' ? money : compact}
        />
      </div>
    </Card>
  );
}

interface Item {
  key: string;
  name: string;
  more?: string;
  sum: UsageSum;
  local?: boolean;
  price?: ReactNode;
  mark?: ReactNode;
  action?: ReactNode;
}

function List({ title, items }: { title: string; items: Item[] }) {
  const { t, number, compact } = useI18n();
  const { Card, names } = useKit();
  return (
    <Card title={title}>
      <ul className="usage-list" aria-label={title}>
        {items.map(({ key, name, more, sum, local, price, mark, action }) => (
          <li key={key}>
            <span className="usage-list__text">
              <span className="usage-list__name">
                <strong>{name}</strong>
                {more && <span className={names.muted}>{more}</span>}
                {mark}
              </span>
              <span className={names.muted}>
                {t('usage.requests', { count: sum.requests, number: number(sum.requests) })} ·{' '}
                {t('usage.in_out', { input: compact(sum.input), output: compact(sum.output) })}
              </span>
              {price}
            </span>
            <strong className="usage-list__cost">
              <Cost sum={sum} local={local} />
            </strong>
            {action}
          </li>
        ))}
      </ul>
    </Card>
  );
}

function PriceText({ item }: { item: ModelUsage }) {
  const { t, dollars } = useI18n();
  const { names } = useKit();
  const { price } = item;
  if (!price) return <span className={names.muted}>{t('usage.no_price')}</span>;
  const [input, cached, output] = [price.input, price.cached, price.output].map((part) => dollars(perMillion(part)));
  return <span className={names.muted}>{t('usage.price', { input: input!, cached: cached!, output: output! })}</span>;
}
