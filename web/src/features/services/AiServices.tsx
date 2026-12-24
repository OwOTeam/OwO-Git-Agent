import { Check, Copy, Plus, RefreshCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import { GIT_OPERATIONS } from '../../api/taskTypes';
import type { Agent, GitOperation, Plan, Provider } from '../../api/types';
import { useI18n } from '../../i18n';
import { useProviderForm, useProviders } from '../../logic/models';
import { useAgentTools, usePlanForm, usePlans, useRefreshPlans, useWindowName } from '../../logic/plans';
import { useQuotas } from '../../logic/quota';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { ProviderKeys } from '../ProviderKeys';
import { ChatGptAccount } from './ChatGptAccount';
import { ToolServers } from './ToolServers';
import '../usage/usage.css';

/** In the settings: who does the work, and with which account. */
export function AiServices() {
  const { t } = useI18n();
  const { Card, Choice, Loading, Problem, names } = useKit();
  const { settings, saveSettings } = useShell();
  const state = useProviders();
  const { providers, isUsed } = state;
  if (providers.error && !providers.data) return <Problem error={providers.error} onRetry={providers.reload} />;
  if (!providers.data) return <Loading />;
  const ready = providers.data.filter((item) => item.ready || isUsed(item));
  const keyed = providers.data.filter((item) => !item.plan);
  return (
    <>
      <Card title={t('services.who')}>
        <Choice label={t('services.questions')}>
          <select
            className={names.input}
            aria-label={t('services.questions')}
            value={settings.default_provider ?? ''}
            onChange={(event) => void saveSettings({ default_provider: event.target.value })}
          >
            {!settings.default_provider && <option value="">{t('services.nobody')}</option>}
            {ready.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name}
              </option>
            ))}
          </select>
        </Choice>
        <Choice label={t('services.tasks')} hint={t('services.each_project')}>
          <select
            className={names.input}
            aria-label={t('services.tasks')}
            value={settings.default_agent ?? 'codex'}
            onChange={(event) => void saveSettings({ default_agent: event.target.value as Agent })}
          >
            <option value="codex">Codex</option>
            <option value="claude">Claude Code</option>
          </select>
        </Choice>
      </Card>
      <Rehearsing />
      <Subscriptions onAccount={providers.reload} />
      <Keys all={keyed} shown={ready.filter((item) => !item.plan && (item.key_place || !item.needs_key || isUsed(item)))} state={state} />
      <ToolServers />
    </>
  );
}

/** Which changes with Git are shown before they happen. */
function Rehearsing() {
  const { t } = useI18n();
  const { Card, Choice, names } = useKit();
  const { settings, saveSettings } = useShell();
  const { on, without } = settings.rehearse;
  const toggle = (operation: GitOperation, wanted: boolean) => {
    const rest = without.filter((item) => item !== operation);
    void saveSettings({ rehearse: { on, without: wanted ? rest : [...rest, operation] } });
  };
  return (
    <Card title={t('rehearse.title')}>
      <Choice label={t('rehearse.switch')} hint={t(on ? 'rehearse.on_hint' : 'rehearse.off_hint')}>
        <input
          type="checkbox"
          role="switch"
          className="switch"
          aria-label={t('rehearse.switch')}
          checked={on}
          onChange={(event) => void saveSettings({ rehearse: { on: event.target.checked, without } })}
        />
      </Choice>
      {on && (
        <fieldset className="rehearse-list">
          <legend className={names.muted}>{t('rehearse.which')}</legend>
          {GIT_OPERATIONS.map((operation) => (
            <label key={operation} className={names.check}>
              <input
                type="checkbox"
                checked={!without.includes(operation)}
                onChange={(event) => toggle(operation, event.target.checked)}
              />
              {t(`operation_kind.${operation}`)}
            </label>
          ))}
        </fieldset>
      )}
    </Card>
  );
}

function Subscriptions({ onAccount }: { onAccount: () => Promise<unknown> }) {
  const { t } = useI18n();
  const { Button, Card, Loading, Problem, Tag, names } = useKit();
  const plans = usePlans();
  const { refresh, busy } = useRefreshPlans();
  const [editing, edit] = useState<Plan | null>(null);
  const nameOf = useWindowName();
  // Whoever looks here wants to know, although nothing was used yet.
  const unknown = plans.data?.some((plan) => !plan.checked_at && !plan.error && plan.installed);
  useEffect(() => {
    if (unknown) void refresh();
  }, [unknown, refresh]);
  return (
    <Card title={t('services.subscriptions')}>
      {!plans.data && (plans.error ? <Problem error={plans.error} onRetry={plans.reload} /> : <Loading />)}
      <ul className="usage-list" aria-label={t('services.subscriptions')}>
        {plans.data?.map((plan) => {
          const missing = !plan.installed ? 'missing' : busy ? 'asking' : plan.gateway ? 'gateway' : !plan.signed_in ? 'signed_out' : null;
          const left = plan.windows.map((window) => t('plan.left_in', { name: nameOf(window), left: window.left }));
          return (
            <li key={plan.agent}>
              <span className="usage-list__text">
                <span className="usage-list__name">
                  <strong>{plan.name}</strong>
                  {plan.installed && !plan.signed_in && !busy && !plan.gateway && <Tag tone="warning">{t('plan.signed_out')}</Tag>}
                </span>
                <span className={names.muted}>
                  {missing ? t(`plan.${missing}_text`) : left.length ? left.join(' · ') : t(plan.subscription ? 'plan.no_limits' : 'plan.with_key')}
                </span>
              </span>
              {plan.installed && <Button onClick={() => edit(plan)}>{t('services.set_up')}</Button>}
            </li>
          );
        })}
        <ChatGptAccount onChanged={onAccount} />
      </ul>
      {editing && <AgentWindow plan={editing} onClose={() => edit(null)} />}
    </Card>
  );
}

const SIGN_IN = { claude: 'claude auth login', codex: 'codex login' } as const;

export function AgentWindow({ plan, onClose }: { plan: Plan; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Choice, Field, Window, names } = useKit();
  const { notify } = useShell();
  const form = usePlanForm(plan, onClose);
  const tools = useAgentTools(plan.agent);
  const steps = [...new Set([0, 10, 20, 30, 50, form.threshold])].sort((a, b) => a - b);
  return (
    <Window
      title={plan.name}
      onClose={onClose}
      footer={
        <Button kind="primary" busy={form.busy} onClick={() => void form.save()}>
          {t('common.save')}
        </Button>
      }
    >
      {!plan.signed_in && !plan.gateway && (
        <>
          <p>{t('plan.sign_in')}</p>
          <div className={names.row}>
            <code className={names.mono}>{SIGN_IN[plan.agent]}</code>
            <Button
              icon={Copy}
              onClick={() => {
                void navigator.clipboard.writeText(SIGN_IN[plan.agent]).then(() => notify({ tone: 'ok', title: t('plan.copied') }));
              }}
            >
              {t('plan.copy')}
            </Button>
          </div>
        </>
      )}
      <Field label={t('plan.warn_at')}>
        <select className={names.input} value={form.threshold} onChange={(event) => form.setThreshold(Number(event.target.value))}>
          {steps.map((percent) => (
            <option key={percent} value={percent}>
              {percent ? t('plan.percent', { percent }) : t('quota.off')}
            </option>
          ))}
        </select>
      </Field>
      {/* Counts at once, unlike what is saved below. */}
      <Choice label={t('plan.tools', { name: plan.name })} hint={t('plan.tools_text')}>
        <input
          type="checkbox"
          role="switch"
          className="switch"
          aria-label={t('plan.tools', { name: plan.name })}
          checked={tools.connected ?? false}
          disabled={tools.busy}
          onChange={(event) => void tools.set(event.target.checked)}
        />
      </Choice>
    </Window>
  );
}

function Keys({ all, shown, state }: { all: Provider[]; shown: Provider[]; state: ReturnType<typeof useProviders> }) {
  const { t, money } = useI18n();
  const { Button, Card, Tag, names } = useKit();
  const quotas = useQuotas();
  const [open, setOpen] = useState<string | null>(null);
  /** Of the key in use, in every currency that was ever paid in. */
  const left = (id: string) => {
    const purses = quotas.data?.filter((quota) => quota.provider === id && quota.used && quota.left !== null && quota.level) ?? [];
    return purses.map((quota) => money(Math.max(quota.left!, 0), quota.currency)).join(', ');
  };
  const alias = (item: Provider) => item.keys.length > 1 && item.keys.find((key) => key.used)?.alias;
  return (
    <Card title={t('services.keys')}>
      <ul className="usage-list" aria-label={t('services.keys')}>
        {shown.map((item) => {
          const credit = left(item.id);
          return (
            <li key={item.id}>
              <span className="usage-list__text">
                <span className="usage-list__name">
                  <strong>{item.name}</strong>
                  {state.isUsed(item) && <Tag tone="active" icon={Check}>{t('models.in_use')}</Tag>}
                </span>
                <span className={names.muted}>
                  {[item.current_model, alias(item), item.local ? t('models.local') : credit && t('services.left', { left: credit })]
                    .filter(Boolean)
                    .join(' · ')}
                </span>
              </span>
              <Button label={t('services.set_up_one', { name: item.name })} onClick={() => setOpen(item.id)}>
                {t('services.set_up')}
              </Button>
            </li>
          );
        })}
      </ul>
      <div className={names.row}>
        <Button icon={Plus} onClick={() => setOpen('')}>
          {t('services.add')}
        </Button>
      </div>
      {open !== null && <ProviderWindow all={all} first={open} state={state} onClose={() => setOpen(null)} />}
    </Card>
  );
}

function ProviderWindow({ all, first, state, onClose }: { all: Provider[]; first: string; state: ReturnType<typeof useProviders>; onClose: () => void }) {
  const { t } = useI18n();
  const { Field, Window, names } = useKit();
  const [id, choose] = useState(first || all.find((item) => !item.ready)?.id || all[0]!.id);
  const provider = all.find((item) => item.id === id)!;
  const options = (list: Provider[]) =>
    list.map((item) => (
      <option key={item.id} value={item.id}>
        {item.name}
      </option>
    ));
  return (
    <Window title={first ? provider.name : t('services.add')} onClose={onClose}>
      {!first && (
        <Field label={t('models.provider')}>
          <select className={names.input} value={id} onChange={(event) => choose(event.target.value)}>
            <optgroup label={t('models.main')}>{options(all.filter((item) => item.primary))}</optgroup>
            <optgroup label={t('models.other')}>{options(all.filter((item) => !item.primary))}</optgroup>
          </select>
        </Field>
      )}
      <ProviderForm key={id} provider={provider} onSaved={state.providers.reload} />
      {provider.keys.some((key) => key.place !== 'environment') && <ProviderKeys provider={provider} onSaved={state.providers.reload} />}
    </Window>
  );
}

function ProviderForm({ provider, onSaved }: { provider: Provider; onSaved: () => Promise<void> }) {
  const { t } = useI18n();
  const { Button, Field, Tag, names } = useKit();
  const form = useProviderForm(provider, onSaved);
  const { busy, inUse, models } = form;
  return (
    <form
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        void form.save();
      }}
    >
      <div className={names.row}>
        <span className={names.muted}>{t(provider.local ? 'models.local' : 'models.cloud')}</span>
        {inUse && <Tag tone="active" icon={Check}>{t('models.in_use')}</Tag>}
        {!provider.primary && <Tag tone="open">{t('models.untested')}</Tag>}
      </div>
      {!form.hasKeys && (
        <Field label={t('models.key')} hint={form.keyHint}>
          <input
            className={names.input}
            type="password"
            autoComplete="off"
            value={form.key}
            onChange={(event) => form.setKey(event.target.value)}
          />
        </Field>
      )}
      <Field label={t('models.model')} hint={t('models.model_hint')}>
        <input
          className={names.input}
          list="model-names"
          value={form.model}
          spellCheck={false}
          onChange={(event) => form.setModel(event.target.value)}
        />
      </Field>
      <datalist id="model-names">
        {models.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
      <div className={names.row}>
        <Button icon={RefreshCw} busy={busy === 'models'} onClick={() => void form.loadModels()}>
          {t('models.load')}
        </Button>
        {models.length > 0 && (
          <span className={names.muted} role="status">
            {t('models.loaded', { count: models.length })}
          </span>
        )}
      </div>
      <Field label={t('models.url')} hint={t('models.url_hint')}>
        <input
          className={names.input}
          value={form.url}
          spellCheck={false}
          placeholder={provider.base_url || 'https://…/v1'}
          onChange={(event) => form.setUrl(event.target.value)}
        />
      </Field>
      <div className={names.row}>
        <Button busy={busy === 'test'} onClick={() => void form.test()}>
          {t('models.test')}
        </Button>
        <Button type="submit" kind="primary" busy={busy === 'save'}>
          {t(inUse ? 'common.save' : 'models.use')}
        </Button>
      </div>
    </form>
  );
}
