import { Copy, RefreshCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Plan, Program } from '../../api/types';
import { useI18n } from '../../i18n';
import { lacksName } from '../../lib/agentModels';
import { toClipboard } from '../../lib/clipboard';
import { isTaskAgent, useCreditsText, useKindName, usePeriodName, usePlanForm, usePlans, useRefreshPlans, useWindowName, windowGroups } from '../../logic/plans';
import { useAgentTools } from '../../logic/agentTools';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import { ModelFields } from '../tasks/ModelFields';
import '../tasks/tasks.css';
import { AccountMark } from '../usage/AccountMark';
import { ChatGptAccount } from './ChatGptAccount';

/** The accounts with a subscription, and what is left of each. */
export function Subscriptions({ onAccount }: { onAccount: () => Promise<unknown> }) {
  const { t } = useI18n();
  const { Button, Card, Loading, Problem, Tag, names } = useKit();
  const plans = usePlans();
  const { refresh, busy } = useRefreshPlans();
  const [editing, edit] = useState<Plan | null>(null);
  const nameOf = useWindowName();
  const periodOf = usePeriodName();
  const kindOf = useKindName();
  const creditsOf = useCreditsText();
  const shown = plans.data?.filter((plan) => plan.installed || plan.agent !== 'antigravity');
  // Whoever looks here wants to know, although nothing was used yet.
  const unknown = shown?.some((plan) => !plan.checked_at && !plan.error && plan.installed);
  useEffect(() => {
    if (unknown) void refresh();
  }, [unknown, refresh]);
  return (
    <Card title={t('services.subscriptions')}>
      {!plans.data && (plans.error ? <Problem error={plans.error} onRetry={plans.reload} /> : <Loading />)}
      <ul className="usage-list" aria-label={t('services.subscriptions')}>
        {shown?.map((plan) => {
          const missing = !plan.installed ? 'missing' : busy ? 'asking' : plan.gateway ? 'gateway' : plan.error ? (plan.windows.length ? null : 'failed') : !plan.signed_in ? 'signed_out' : null;
          // The desktop app of Claude has a sign-in of its own. People have one and wonder about the other.
          const why = missing === 'signed_out' && plan.agent === 'claude' ? 'plan.signed_out_claude' : `plan.${missing}_text`;
          const kind = !busy && kindOf(plan);
          const groups = windowGroups(plan.windows);
          const left = plan.windows.map((window) => t('plan.left_in', { name: nameOf(window), left: window.left }));
          return (
            <li key={plan.agent}>
              <AccountMark of={plan.agent} name={plan.name} />
              <span className="usage-list__text">
                <span className="usage-list__name">
                  <strong>{plan.name}</strong>
                  {kind && <Tag>{kind}</Tag>}
                  {plan.installed && !plan.signed_in && !plan.error && !busy && !plan.gateway && <Tag tone="warning">{t('plan.signed_out')}</Tag>}
                </span>
                {!missing && groups ? (
                  groups.map(({ scope, windows }) => (
                    <span key={scope} className={names.muted}>
                      {[scope, ...windows.map((window) => t('plan.left_in', { name: periodOf(window), left: window.left }))].join(' · ')}
                    </span>
                  ))
                ) : (
                  <span className={names.muted}>
                    {missing ? t(why) : left.length ? left.join(' · ') : t(plan.subscription ? 'plan.no_limits' : 'plan.with_key')}
                  </span>
                )}
                {!missing && plan.credits && <span className={names.muted}>{creditsOf(plan)}</span>}
              </span>
              {plan.installed && <Button onClick={() => edit(plan)}>{t('services.set_up')}</Button>}
            </li>
          );
        })}
        <ChatGptAccount onChanged={onAccount} asking={busy} />
      </ul>
      {shown?.some((plan) => plan.installed) && (
        <div className={names.row}>
          {/* After signing in to another account in a terminal. */}
          <Button icon={RefreshCw} busy={busy} onClick={() => void refresh()}>
            {t('quota.refresh')}
          </Button>
        </div>
      )}
      {editing && <AgentWindow plan={editing} onClose={() => edit(null)} />}
    </Card>
  );
}

const SIGN_IN: Record<Program, string> = { claude: 'claude auth login', codex: 'codex login', antigravity: 'agy login' };

export function AgentWindow({ plan, onClose }: { plan: Plan; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Choice, Field, Window, names } = useKit();
  const { notify } = useShell();
  const form = usePlanForm(plan, onClose);
  const tools = useAgentTools();
  const taskAgent = isTaskAgent(plan.agent);
  const tool = tools.agents?.find((item) => item.agent === plan.agent);
  const showTools = !tools.agents || Boolean(tool);
  const toolsHint = plan.agent === 'antigravity' ? `${t('plan.tools_text')} ${t('pack.antigravity_tools')}` : t('plan.tools_text');
  const steps = [...new Set([0, 10, 20, 30, 50, form.threshold])].sort((a, b) => a - b);
  const keepBad = form.keepSessionBad || form.keepWeekBad;
  const missingModel = taskAgent && lacksName(form.model);
  const cannotSave = missingModel || keepBad;
  return (
    <Window
      title={plan.name}
      onClose={onClose}
      footer={
        <>
          {/* What is wrong with a number stands at its field. */}
          {missingModel && <span className={names.muted}>{t('model.name_missing')}</span>}
          <Button kind="primary" busy={form.busy} disabled={cannotSave} onClick={() => void form.save()}>
            {t('common.save')}
          </Button>
        </>
      }
    >
      {showTools && (
        /* Counts at once, so it stands apart from what is saved below. */
        <Choice label={t('plan.tools', { name: plan.name })} hint={toolsHint}>
          <Tick
            type="checkbox"
            role="switch"
            className="switch"
            aria-label={t('plan.tools', { name: plan.name })}
            checked={tool?.connected ?? false}
            busy={tools.busy !== null}
            disabled={!tool}
            onChange={(event) => void tools.set(plan.agent, event.target.checked)}
          />
        </Choice>
      )}
      {!plan.signed_in && !plan.gateway && !plan.error && (
        <>
          <p>{t('plan.sign_in')}</p>
          <div className={names.row}>
            <code className={names.mono}>{SIGN_IN[plan.agent]}</code>
            <Button
              icon={Copy}
              onClick={() => {
                void toClipboard(SIGN_IN[plan.agent]).then(() => notify({ tone: 'ok', title: t('plan.copied') }));
              }}
            >
              {t('plan.copy')}
            </Button>
          </div>
        </>
      )}
      {plan.installed && isTaskAgent(plan.agent) && <ModelFields agent={plan.agent} value={form.model} onChange={form.setModel} />}
      <Field label={t('plan.warn_at')} hint={t('plan.warn_hint')}>
        <select className={names.input} value={form.threshold} onChange={(event) => form.setThreshold(Number(event.target.value))}>
          {steps.map((percent) => (
            <option key={percent} value={percent}>
              {percent ? t('plan.percent', { percent }) : t('quota.off')}
            </option>
          ))}
        </select>
      </Field>
      <Field label={t('plan.keep_session')} hint={form.keepSessionBad ? t('plan.keep_invalid') : undefined}>
        <input
          className={names.input}
          type="number"
          min={0}
          max={90}
          step={1}
          inputMode="numeric"
          aria-invalid={form.keepSessionBad || undefined}
          value={form.keepSession}
          onChange={(event) => form.setKeepSession(event.target.value)}
        />
      </Field>
      <Field label={t('plan.keep_week')} hint={form.keepWeekBad ? t('plan.keep_invalid') : t('plan.keep_hint')}>
        <input
          className={names.input}
          type="number"
          min={0}
          max={90}
          step={1}
          inputMode="numeric"
          aria-invalid={form.keepWeekBad || undefined}
          value={form.keepWeek}
          onChange={(event) => form.setKeepWeek(event.target.value)}
        />
      </Field>
    </Window>
  );
}
