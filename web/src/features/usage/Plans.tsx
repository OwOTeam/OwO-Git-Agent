import { Settings } from 'lucide-react';
import { useId, useState, type ReactNode } from 'react';
import type { Plan, PlanWindow } from '../../api/types';
import { useI18n } from '../../i18n';
import { useFolds } from '../../lib/folds';
import { tier } from '../../lib/quota';
import { planName, useCreditsText, useKindName, usePlanLines, usePlans, useWhatThen, useWindowName } from '../../logic/plans';
import { useKit } from '../../parts/kit';
import { sharesOf } from '../desks/quota';
import { AgentWindow } from '../services/Subscriptions';
import { AccountGroup } from './AccountGroup';
import { LevelTag } from './LevelTag';

/** What is left of the subscriptions: one line for each limit, and with several accounts one folder for each. */
export function Plans() {
  const { t } = useI18n();
  const { Button, Card, Tag } = useKit();
  const plans = usePlans();
  const leftOf = usePlanLines();
  const creditsOf = useCreditsText();
  const kindOf = useKindName();
  const folds = useFolds('owo-plan-folds');
  const [editing, edit] = useState<Plan | null>(null);
  const shown = (plans.data ?? []).filter((plan) => plan.windows.length > 0);
  if (!shown.length) return null;
  const kindTag = (plan: Plan) => kindOf(plan) && <Tag>{kindOf(plan)}</Tag>;
  const change = (plan: Plan) => (
    <Button icon={Settings} label={`${t('services.set_up')} · ${plan.name}`} onClick={() => edit(plan)}>{t('services.set_up')}</Button>
  );
  return (
    <Card title={t('plan.title')}>
      <ul className="usage-list" aria-label={t('plan.title')}>
        {shown.length === 1 ? (
          <Limits plan={shown[0]!} name={planName(shown[0]!)} tag={kindTag(shown[0]!)} end={change(shown[0]!)} />
        ) : (
          shown.map((plan) => {
            const worst = plan.watched && (['empty', 'low'] as const).find((level) => plan.windows.some((window) => window.level === level));
            return (
              <AccountGroup
                key={plan.agent}
                id={plan.agent}
                name={planName(plan)}
                tags={
                  <>
                    {kindTag(plan)}
                    {worst && <LevelTag level={worst} />}
                  </>
                }
                summary={[...leftOf(plan), creditsOf(plan) ?? ''].filter(Boolean)}
                end={change(plan)}
                state={folds}
              >
                <Limits plan={plan} />
              </AccountGroup>
            );
          })
        )}
      </ul>
      {editing && <AgentWindow plan={editing} onClose={() => edit(null)} />}
    </Card>
  );
}

interface LimitsProps {
  plan: Plan;
  /** Of the account, where no folder says it already. */
  name?: string;
  tag?: ReactNode;
  end?: ReactNode;
}

/** The rows of one subscription: its limits, and the credits beside it. */
function Limits({ plan, name, tag, end }: LimitsProps) {
  const { t } = useI18n();
  const { names } = useKit();
  const creditsOf = useCreditsText();
  return (
    <>
      {plan.windows.map((window) => (
        <Limit key={`${window.minutes} ${window.scope}`} plan={plan} window={window} name={name} tag={tag} end={end} />
      ))}
      {plan.credits && (
        <li>
          <span className="usage-list__text">
            <span className="usage-list__name">
              {name && <strong>{plan.name}</strong>}
              <span className={name && names.muted}>{t('plan.credits')}</span>
            </span>
            <span className={names.muted}>{creditsOf(plan)}</span>
          </span>
        </li>
      )}
    </>
  );
}

function Limit({ plan, window, name, tag, end }: LimitsProps & { window: PlanWindow }) {
  const { t, dateTime } = useI18n();
  const { names } = useKit();
  const nameOf = useWindowName();
  const whatThen = useWhatThen();
  const period = nameOf(window);
  const { left, used, keep } = sharesOf(plan, window);
  const pattern = useId();
  return (
    <li>
      <span className="usage-list__text">
        <span className="usage-list__name">
          {name && <strong>{name}</strong>}
          {tag}
          <span className={name && names.muted}>{period}</span>
          {plan.watched && window.level !== 'ok' && <LevelTag level={window.level} />}
        </span>
        <span
          className="quota-bar"
          data-left={tier(left)}
          role="meter"
          aria-label={t('quota.left_of', { name: `${plan.name} ${period}` })}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={left}
        >
          <svg width="100%" height="8" aria-hidden>
            <rect className="quota-bar__left" width={`${left}%`} height="8" rx="4" />
            {keep > 0 && (
              <>
                <pattern id={pattern} width="6" height="6" patternUnits="userSpaceOnUse">
                  <path d="M-1 1L1 -1M0 6L6 0M5 7L7 5" />
                </pattern>
                <rect className="quota-bar__kept" width={`${keep}%`} height="8" rx="2" fill={`url(#${pattern})`} />
              </>
            )}
            {plan.watched && <line x1={`${plan.threshold}%`} x2={`${plan.threshold}%`} y1="-3" y2="11" />}
          </svg>
        </span>
        <span className={names.muted}>
          {[
            t('plan.used_share', { used }),
            window.resets_at && t('plan.resets', { time: dateTime(window.resets_at) }),
            plan.credits && whatThen(plan, window),
            plan.watched ? t('quota.warns_at', { threshold: `${plan.threshold}%` }) : t('quota.off'),
            keep > 0 && t('plan.kept', { keep }),
          ]
            .filter(Boolean)
            .join(' · ')}
        </span>
      </span>
      <strong className="usage-list__cost">{t('plan.left', { left })}</strong>
      {end}
    </li>
  );
}
