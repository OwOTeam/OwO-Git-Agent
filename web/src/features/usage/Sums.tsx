import { Pencil } from 'lucide-react';
import type { ReactNode } from 'react';
import type { ModelUsage, Usage, UsageSum } from '../../api/types';
import { useI18n } from '../../i18n';
import { costKind, perMillion } from '../../lib/usage';
import type { UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';

/** `$1.20`, or why there is no number. */
function Cost({ sum, local }: { sum: UsageSum; local?: boolean }) {
  const { t, money } = useI18n();
  const kind = costKind(sum, local);
  if (kind === 'local') return <>{t('usage.free')}</>;
  if (kind === 'unknown') return <>{t('usage.unknown')}</>;
  return <>{kind === 'part' ? t('usage.at_least', { cost: money(sum.cost) }) : money(sum.cost)}</>;
}

function Tokens({ sum }: { sum: UsageSum }) {
  const { t, compact } = useI18n();
  const count = sum.input + sum.output;
  return <>{t('usage.tokens', { count, number: compact(count) })}</>;
}

/** `cached` also tells how much of the input was cheaper. With a `plan`, nothing has a price. */
export function Totals({ sum, cached, plan }: { sum: UsageSum; cached?: boolean; plan?: boolean }) {
  const { t, number, compact } = useI18n();
  const { names } = useKit();
  const facts: [string, ReactNode, string?][] = [
    ...(plan ? [] : ([['cost', <Cost key="cost" sum={sum} />]] as [string, ReactNode][])),
    ['requests', number(sum.requests)],
    ['input', compact(sum.input), number(sum.input)],
    ...(cached ? ([['cached', compact(sum.cached), number(sum.cached)]] as [string, ReactNode, string][]) : []),
    ['output', compact(sum.output), number(sum.output)],
  ];
  return (
    <dl className="usage-total">
      {facts.map(([name, value, exact]) => (
        <div key={name}>
          <dt className={names.muted}>{t(`usage.total_${name}`)}</dt>
          <dd title={exact}>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The same requests by model, project and feature. */
export function Breakdown({ usage, state }: { usage: Usage; state: UsageState }) {
  const { t } = useI18n();
  const { IconButton, Note, Tag } = useKit();
  const { agents, edit, nameOf } = state;
  return (
    <>
      {!agents && usage.total.unpriced > 0 && <Note>{t('usage.unpriced', { count: usage.total.unpriced })}</Note>}
      <List
        title={t(agents ? 'usage.agents' : 'usage.models')}
        plan={agents}
        items={usage.models.map((item) => ({
          key: `${item.provider} ${item.model} ${item.local}`,
          name: item.model,
          more: nameOf(item.provider),
          sum: item,
          local: item.local,
          price: !item.local && !agents && <PriceText item={item} />,
          mark: item.own_price && !item.local && <Tag>{t('usage.own_price')}</Tag>,
          // Nobody pays for single requests with a plan.
          action: !item.local && !agents && item.provider !== 'chatgpt' && (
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
        plan={agents}
        items={usage.projects.map((item) => ({
          key: item.id,
          name: item.name ?? t(item.id ? 'usage.removed_project' : 'usage.no_project'),
          sum: item,
        }))}
      />
      {!agents && (
        <List
          title={t('usage.features')}
          items={usage.features.map((item) => ({
            key: item.feature,
            name: t(`usage.feature_${item.feature}`),
            sum: item,
          }))}
        />
      )}
    </>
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

function List({ title, items, plan }: { title: string; items: Item[]; plan?: boolean }) {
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
              {plan ? <Tokens sum={sum} /> : <Cost sum={sum} local={local} />}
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
  if (item.provider === 'chatgpt') return <span className={names.muted}>{t('usage.in_plan')}</span>;
  if (!price) return <span className={names.muted}>{t('usage.no_price')}</span>;
  const [input, cached, output] = [price.input, price.cached, price.output].map((part) => dollars(perMillion(part)));
  return <span className={names.muted}>{t('usage.price', { input: input!, cached: cached!, output: output! })}</span>;
}
