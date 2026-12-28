import { Layers, Pencil } from 'lucide-react';
import type { ReactNode } from 'react';
import type { ModelUsage, Project, Usage, UsageSum } from '../../api/types';
import { useI18n } from '../../i18n';
import { costKind, isAllPlan, perMillion } from '../../lib/usage';
import type { UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';
import { ProjectLogo } from '../pictures';
import { LocalModels, PaidTag, Tokens } from './Groups';

/** `$1.20`, or why there is no number. */
function Cost({ sum }: { sum: UsageSum }) {
  const { t, money } = useI18n();
  const kind = costKind(sum);
  if (kind === 'unknown') return <>{t('usage.unknown')}</>;
  const cost = money(sum.cost);
  return kind === 'part' ? <Rough text="usage.at_least" cost={cost} /> : <>{cost}</>;
}

/** The words around an amount are small in the totals, so that both fit on one line. */
export function Rough({ text, cost }: { text: 'usage.about' | 'usage.at_least'; cost: string }) {
  const { t } = useI18n();
  const [before, after] = t(text, { cost: '\n' }).split('\n');
  return (
    <>
      {before && <small>{before}</small>}
      {cost}
      {after && <small>{after}</small>}
    </>
  );
}

/** `cached` also tells how much of the input was cheaper. */
export function Totals({ usage, cached }: { usage: Usage; cached?: boolean }) {
  const { t, number, compact } = useI18n();
  const sum = usage.total;
  const facts: Fact[] = [
    ['cost', isAllPlan(usage.models) ? t('usage.by_plan') : <Cost key="cost" sum={sum} />],
    ['requests', number(sum.requests)],
    ['input', compact(sum.input), number(sum.input)],
    ...(cached ? ([['cached', compact(sum.cached), number(sum.cached)]] as Fact[]) : []),
    ['output', compact(sum.output), number(sum.output)],
  ];
  return <Facts facts={facts} />;
}

/** The end of a name in the texts, what to show, and the exact number behind it. */
type Fact = [name: string, value: ReactNode, exact?: string];

export function Facts({ facts }: { facts: Fact[] }) {
  const { t } = useI18n();
  const { names } = useKit();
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
  const { IconButton, Note, Tag, names } = useKit();
  const { agents, edit, nameOf, projects } = state;
  const { unpriced } = usage.total;
  const models = usage.models.filter(({ local }) => !local);
  return (
    <>
      {unpriced > 0 && (agents
        ? <p className={names.muted}>{t('usage.agents_unpriced', { count: unpriced })}</p>
        : <Note>{t('usage.unpriced', { count: unpriced })}</Note>
      )}
      <List
        title={t(agents ? 'usage.agents' : 'usage.models')}
        items={models.map((item) => ({
          key: `${item.provider} ${item.model} ${item.paid}`,
          name: item.model,
          more: nameOf(item.provider),
          sum: item,
          tokens: item.paid === 'plan',
          price: !agents && <PriceText item={item} />,
          mark: agents ? <PaidTag paid={item.paid} /> : item.own_price && <Tag>{t('usage.own_price')}</Tag>,
          // Nobody pays for single requests with a plan.
          action: !agents && item.provider !== 'chatgpt' && (
            <IconButton
              icon={Pencil}
              label={t('usage.change_price', { model: item.model })}
              onClick={() => edit(item)}
            />
          ),
        }))}
      />
      {!agents && <LocalModels usage={usage} state={state} />}
      <List
        title={t('usage.projects')}
        items={usage.projects.map((item) => ({
          key: item.id,
          name: item.name ?? t(item.id ? 'usage.removed_project' : 'usage.no_project'),
          sum: item,
          tokens: agents,
          logo: projects.find((project) => project.id === item.id) ?? null,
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
  /** Shows them instead of the cost. */
  tokens?: boolean;
  price?: ReactNode;
  mark?: ReactNode;
  action?: ReactNode;
  /** A project's logo, `null` for one with no match (removed, or none at all). Left out: no logo column. */
  logo?: Project | null;
}

export function List({ title, items }: { title: string; items: Item[] }) {
  const { t, number, compact } = useI18n();
  const { Card, names } = useKit();
  if (!items.length) return null;
  return (
    <Card title={title}>
      <ul className="usage-list" aria-label={title}>
        {items.map(({ key, name, more, sum, tokens, price, mark, action, logo }) => (
          <li key={key} data-marked={mark ? '' : undefined}>
            {logo !== undefined && (logo ? <ProjectLogo project={logo} size={20} /> : <Layers size={20} aria-hidden />)}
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
            <strong className="usage-list__cost">{tokens ? <Tokens sum={sum} /> : <Cost sum={sum} />}</strong>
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
