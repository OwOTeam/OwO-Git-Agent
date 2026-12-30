import { Check, Plus, RefreshCw, Settings2, Plug } from 'lucide-react';
import { useRef, useState, type RefObject } from 'react';
import { GIT_OPERATIONS } from '../../api/taskTypes';
import type { Agent, GitOperation, Provider } from '../../api/types';
import { useI18n } from '../../i18n';
import { isPassedOn, paidBy, runsWhere } from '../../lib/usage';
import { useProviderForm, useProviders } from '../../logic/models';
import { isGateway } from '../../logic/providers';
import { useQuotas } from '../../logic/quota';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { PickField } from '../../parts/PickField';
import { ProviderOptions } from './ProviderOptions';
import { SettingsTarget } from '../guide/SettingsTarget';
import { HookCard } from '../follow/HookCard';
import { HoldCard } from '../holding/HoldCard';
import { ServersLine } from '../mcp/ServersLine';
import { PermissionLink } from '../PermissionLink';
import { ProviderKeys } from '../ProviderKeys';
import { AccountMark } from '../usage/AccountMark';
import { VisitsCard } from '../visits/VisitsCard';
import { KeyUnread } from './KeyUnread';
import { Subscriptions } from './Subscriptions';
import '../usage/usage.css';
import './services.css';

/** OpenAI and ChatGPT are one company, and differ in who pays. So the list is sorted by that. */
const PAYS = { plan: 'services.pays_plan', key: 'services.pays_key', own: 'services.pays_own' } as const;

/** Nobody knows what a gateway of the user costs, nor a model that the local program passes on. */
const paysHint = (item: Provider) => (isGateway(item) || isPassedOn(item.current_model) ? null : PAYS[paidBy(item)]);

/** In the settings: who does the work, and with which account. */
export function AiServices() {
  const { t } = useI18n();
  const { Card, Choice, Loading, Problem, names } = useKit();
  const { settings, saveSettings } = useShell();
  // Capture the opener before the window takes focus and the provider list loads.
  const [destination] = useState(() => {
    const opener = document.activeElement;
    const agent = opener?.closest<HTMLElement>('[data-task-agent]')?.dataset.taskAgent;
    if (agent) return agent;
    if (opener?.closest('[data-from-mcp]')) return 'servers';
    const label = opener?.closest('.desks__follow')?.querySelector('[role=switch]')?.getAttribute('aria-label');
    if (label === t('follow.project')) return 'follow';
    if (label === t('hold.project')) return 'hold';
  });
  const state = useProviders();
  const { providers, all, isUsed } = state;
  if (providers.error && !providers.data) return <Problem error={providers.error} onRetry={providers.reload} />;
  if (!providers.data) return <Loading />;
  const ready = all.filter((item) => item.ready || isUsed(item) || (item.key_unread && item.set_up));
  const keyed = all.filter((item) => !item.plan);
  const chosen = ready.find((item) => item.id === settings.default_provider);
  return (
    <>
      <Card title={t('services.who')}>
        <Choice label={t('services.questions')} hint={chosen && paysHint(chosen) && t(paysHint(chosen)!)}>
          <select
            className={names.input}
            aria-label={t('services.questions')}
            value={settings.default_provider ?? ''}
            onChange={(event) => void saveSettings({ default_provider: event.target.value })}
          >
            {!settings.default_provider && <option value="">{t('services.nobody')}</option>}
            <ProviderOptions all={ready} refuses={(item) => !item.ready} />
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
        <div className={names.row}>
          <PermissionLink />
        </div>
      </Card>
      <Rehearsing />
      <Subscriptions onAccount={providers.reload} target={destination === 'claude' || destination === 'codex' ? destination : undefined} />
      <Keys all={keyed} shown={ready.filter((item) => !item.plan && (item.key_place || item.key_unread || !item.needs_key || isUsed(item)))} state={state} />
      <SettingsTarget label={t('servers.title')} from={() => destination === 'servers'}>
        <ServersLine />
      </SettingsTarget>
      <VisitsCard />
      <SettingsTarget label={t('follow.title')} from={() => destination === 'follow'}>
        <HookCard />
      </SettingsTarget>
      <SettingsTarget label={t('hold.title')} from={() => destination === 'hold'}>
        <HoldCard />
      </SettingsTarget>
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
              {t(`operation_kind.${operation}`)}
              <input
                type="checkbox"
                role="switch"
                className="switch"
                checked={!without.includes(operation)}
                onChange={(event) => toggle(operation, event.target.checked)}
              />
            </label>
          ))}
        </fieldset>
      )}
    </Card>
  );
}

function Keys({ all, shown, state }: { all: Provider[]; shown: Provider[]; state: ReturnType<typeof useProviders> }) {
  const { t, money } = useI18n();
  const { Button, Card, IconButton, Tag, names } = useKit();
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
              <AccountMark of={item.id} name={item.name} />
              <span className="usage-list__text">
                <span className="usage-list__name">
                  <strong>{item.name}</strong>
                  {state.isUsed(item) && <Tag icon={Check}>{t('models.in_use')}</Tag>}
                </span>
                <span className={names.muted}>
                  {item.key_unread
                    ? t('error.key_unreadable')
                    : [item.current_model, alias(item), credit && t('services.left', { left: credit })].filter(Boolean).join(' · ')}
                </span>
              </span>
              <span className="usage-list__end">
                <Where provider={item} />
              </span>
              {item.key_unread && <IconButton icon={RefreshCw} label={t('common.try_again')} onClick={() => void state.providers.reload()} />}
              <Button icon={Settings2} label={t('services.set_up_one', { name: item.name })} onClick={() => setOpen(item.id)}>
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

/** Whether what is sent leaves this computer. */
function Where({ provider }: { provider: Provider }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  return <Tag>{t(runsWhere(provider, provider.current_model))}</Tag>;
}

function ProviderWindow({ all, first, state, onClose }: { all: Provider[]; first: string; state: ReturnType<typeof useProviders>; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Field, Window, names } = useKit();
  const [id, choose] = useState(first || all.find((item) => !item.ready)?.id || all[0]!.id);
  const provider = all.find((item) => item.id === id)!;
  const form = useProviderForm(provider, state.providers.reload);
  const fields = useRef<HTMLFormElement>(null);
  const blocked = form.missingKey || form.busy !== null;
  const select = (next: string) => {
    form.switchTo(all.find((item) => item.id === next)!);
    choose(next);
  };
  const options = (list: Provider[]) =>
    list.map((item) => (
      <option key={item.id} value={item.id}>
        {item.name}
      </option>
    ));
  return (
    <Window
      title={first ? provider.name : t('services.add')}
      mark={first && <Where provider={provider} />}
      onClose={onClose}
      footer={
        <>
          <Button icon={Plug} disabled={blocked} busy={form.busy === 'test'} onClick={() => void form.test()}>
            {t('models.test')}
          </Button>
          <Button kind="primary" disabled={blocked} busy={form.busy === 'save'} onClick={() => fields.current?.requestSubmit()}>
            {t(form.inUse ? 'models.save_provider' : 'models.use')}
          </Button>
        </>
      }
    >
      {!first && (
        <Field label={t('models.provider')}>
          <span className="card-title">
            <select className={names.input} aria-label={t('models.provider')} value={id} disabled={form.busy !== null} onChange={(event) => select(event.target.value)}>
              <optgroup label={t('models.main')}>{options(all.filter((item) => item.primary))}</optgroup>
              <optgroup label={t('models.other')}>{options(all.filter((item) => !item.primary))}</optgroup>
            </select>
            <Where provider={provider} />
          </span>
        </Field>
      )}
      {/* First, because changing the key is what people come back for. */}
      {provider.keys.some((key) => key.place !== 'environment') && <ProviderKeys provider={provider} onSaved={state.providers.reload} />}
      {provider.key_unread && <KeyUnread onRetry={state.providers.reload} />}
      <ProviderForm current={state.all.find(state.isUsed)?.name} key={id} provider={provider} form={form} fields={fields} />
    </Window>
  );
}

function ProviderForm({ provider, current, form, fields }: {
  provider: Provider;
  current?: string;
  form: ReturnType<typeof useProviderForm>;
  fields: RefObject<HTMLFormElement | null>;
}) {
  const { t } = useI18n();
  const { Button, Field, Tag, names } = useKit();
  const { busy, inUse, models } = form;
  const address = (
    <Field label={t('models.url')} hint={t(form.isGateway ? 'models.gateway_url' : 'models.url_hint')}>
      <input
        className={names.input}
        value={form.url}
        spellCheck={false}
        required={form.isGateway}
        placeholder={provider.base_url || 'https://…/v1'}
        onChange={(event) => form.setUrl(event.target.value)}
      />
    </Field>
  );
  return (
    <form
      ref={fields}
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        void form.save();
      }}
    >
      {(inUse || !(provider.primary || form.isGateway)) && (
        <div className={names.row}>
          {inUse && <Tag icon={Check}>{t('models.in_use')}</Tag>}
          {!(provider.primary || form.isGateway) && <Tag tone="open">{t('models.untested')}</Tag>}
        </div>
      )}
      {form.isGateway && (
        <>
          <Field label={t('models.gateway_name')} hint={t('models.gateway_name_hint')}>
            <input className={names.input} value={form.name} maxLength={40} onChange={(event) => form.setName(event.target.value)} />
          </Field>
          {address}
        </>
      )}
      {!form.hasKeys && (
        <Field label={t('models.key')} hint={form.missingKey && current && !inUse
          ? t('models.need_key_current', { provider: current })
          : form.keyHint}>
          <input
            className={names.input}
            type="password"
            autoComplete="off"
            required={provider.needs_key && !provider.key_place && !provider.key_unread}
            value={form.key}
            onChange={(event) => form.setKey(event.target.value)}
          />
        </Field>
      )}
      <Field label={t('models.model')} hint={t('models.model_hint')}>
        <PickField
          className={names.input}
          label={t('models.model')}
          options={models}
          value={form.model}
          spellCheck={false}
          onChange={form.setModel}
        />
      </Field>
      <div className={names.row}>
        <Button icon={RefreshCw} disabled={form.missingKey || busy !== null} busy={busy === 'models'} onClick={() => void form.loadModels()}>
          {t('models.load')}
        </Button>
        {models.length > 0 && (
          <span className={names.muted} role="status">
            {t('models.loaded', { count: models.length })}
          </span>
        )}
      </div>
      {!form.isGateway && address}
      {/* Preserve native Enter submission when the visible action is in the window footer. */}
      <input type="submit" hidden disabled={form.missingKey || busy !== null} />
    </form>
  );
}
