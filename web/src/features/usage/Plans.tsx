import { CircleAlert, Pencil } from 'lucide-react';
import { useState } from 'react';
import type { Plan } from '../../api/types';
import { useI18n } from '../../i18n';
import { tier } from '../../lib/quota';
import { planName, useKindName, usePlans, useWindowName } from '../../logic/plans';
import { useKit } from '../../parts/kit';
import { AgentWindow } from '../services/Subscriptions';

/** What is left of the subscriptions, one line for each limit. */
export function Plans() {
  const { t, dateTime } = useI18n();
  const { Card, IconButton, Tag, names } = useKit();
  const plans = usePlans();
  const nameOf = useWindowName();
  const kindOf = useKindName();
  const [editing, edit] = useState<Plan | null>(null);
  const rows = (plans.data ?? []).flatMap((plan) => plan.windows.map((window) => ({ plan, window })));
  if (!rows.length) return null;
  return (
    <Card title={t('plan.title')}>
      <ul className="usage-list" aria-label={t('plan.title')}>
        {rows.map(({ plan, window }) => {
          const bad = plan.watched && window.level !== 'ok';
          const name = nameOf(window);
          const kind = kindOf(plan);
          return (
            <li key={`${plan.agent} ${window.minutes} ${window.scope}`}>
              <span className="usage-list__text">
                <span className="usage-list__name">
                  <strong>{planName(plan)}</strong>
                  {kind && <Tag>{kind}</Tag>}
                  <span className={names.muted}>{name}</span>
                  {bad && (
                    <Tag tone={window.level === 'empty' ? 'problem' : 'warning'} icon={CircleAlert}>
                      {t(`quota.${window.level}`)}
                    </Tag>
                  )}
                </span>
                <span
                  className="quota-bar"
                  data-left={tier(window.left)}
                  role="meter"
                  aria-label={t('quota.left_of', { name: `${plan.name} ${name}` })}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={window.left}
                >
                  <span style={{ width: `${window.left}%` }} />
                  {plan.watched && <i style={{ insetInlineStart: `${plan.threshold}%` }} />}
                </span>
                <span className={names.muted}>
                  {[
                    window.resets_at && t('plan.resets', { time: dateTime(window.resets_at) }),
                    plan.watched ? t('quota.warns_at', { threshold: `${plan.threshold}%` }) : t('quota.off'),
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                </span>
              </span>
              <strong className="usage-list__cost">{t('plan.left', { left: window.left })}</strong>
              <IconButton icon={Pencil} label={t('quota.change', { name: plan.name })} onClick={() => edit(plan)} />
            </li>
          );
        })}
      </ul>
      {editing && <AgentWindow plan={editing} onClose={() => edit(null)} />}
    </Card>
  );
}
