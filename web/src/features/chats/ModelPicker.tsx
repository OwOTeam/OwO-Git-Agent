import { Bot, CircleAlert, Settings2 } from 'lucide-react';
import type { AnswerSource, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { allTokens, paidBy, runsWhere } from '../../lib/usage';
import type { Assistant } from '../../logic/assistant';
import { useModelPicker } from '../../logic/chatModel';
import { CHATGPT_USAGE } from '../../logic/chatgpt';
import { isGateway } from '../../logic/providers';
import { useLowQuota } from '../../logic/quota';
import { useChatReserve } from '../../logic/reserve';
import { useShell } from '../../logic/shell';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';
import { PickField } from '../../parts/PickField';
import { PermissionLink } from '../PermissionLink';
import { KeyUnread } from '../services/KeyUnread';
import { ProviderOptions } from '../services/ProviderOptions';
import { ContextMeter, ContextWarning } from './ContextMeter';

/** Says who will answer, and lets the user choose somebody else. */
export function ModelButton({ assistant }: { assistant: Assistant }) {
  const { t } = useI18n();
  const { project, answer, current, listed, model } = assistant;
  const target = current ? t('chats.continue', { title: current.title }) : t('chats.new');
  return (
    <>
      <span className="chat-target" hidden={listed} title={target} data-copyable>{target}</span>
      <div className="chat-model-row">
        <CurrentModel project={project} model={model} disabled={answer !== null} />
        <ContextMeter assistant={assistant} />
      </div>
      <ContextWarning assistant={assistant} />
    </>
  );
}

function CurrentModel({ project, model, disabled }: { project: Project; model: Assistant['model']; disabled: boolean }) {
  const { t, money } = useI18n();
  const { Button, Tag } = useKit();
  const { open } = useTools();
  const { loading, current, provider } = model;
  const low = useLowQuota(provider);
  const reserve = useChatReserve(provider);
  if (loading) return null;
  const text = current ?? t('model.none');
  return (
    <span className="model-button">
      <Button
        kind="quiet"
        icon={Bot}
        disabled={disabled}
        label={t('model.button', { model: text })}
        onClick={() => open({ kind: 'model', project })}
      >
        {text}
      </Button>
      {provider === 'chatgpt' && (
        <span className="plan-line">
          <OutLink href={CHATGPT_USAGE}>{t('chatgpt.using')}</OutLink>
        </span>
      )}
      {reserve && <Tag tone="warning">{t('reserve.chat', { keep: reserve.keep })}</Tag>}
      {low && (
        <Tag tone={low.level === 'empty' ? 'problem' : 'warning'} icon={CircleAlert}>
          {t('quota.only_left', { left: money(Math.max(low.left ?? 0, 0), low.currency) })}
        </Tag>
      )}
    </span>
  );
}

/** Beside where it runs: what the user pays with. Nothing to say for an own machine, nor for a gateway. */
const BY = { plan: 'model.by_plan', key: 'model.by_key', own: null } as const;

/** Which model answers questions about this project. Everything else keeps the usual one. */
export function ModelWindow({ project, onClose }: { project: Project; onClose: () => void }) {
  const { t, explain } = useI18n();
  const { openSettings } = useShell();
  const { Button, Field, Loading, Problem, Window, names } = useKit();
  const picker = useModelPicker(project, onClose);
  const { providers, provider, unlisted } = picker;
  const by = provider && !isGateway(provider) ? BY[paidBy(provider)] : null;
  const where = provider && [t(runsWhere(provider, picker.model)), by && t(by)].filter(Boolean).join(' · ');
  const refused = providers.all.some(providers.refuses) ? t('model.refused') : null;
  const said = picker.passedOn
    ? t('model.passed_on')
    : unlisted
      ? t('model.no_list', { reason: explain(unlisted) })
      : picker.asking
        ? t('model.loading')
        : picker.unknown && t('model.not_found');
  return (
    <Window
      title={t('model.title', { project: project.name })}
      onClose={onClose}
      footer={
        <>
          <Button
            icon={Settings2}
            onClick={() => {
              onClose();
              openSettings('models');
            }}
          >
            {t('model.more')}
          </Button>
          <Button kind="primary" busy={picker.busy} disabled={!picker.canSave} onClick={() => void picker.save()}>
            {t('model.use')}
          </Button>
        </>
      }
    >
      {providers.error && <Problem error={providers.error} onRetry={providers.reload} />}
      {providers.loading && <Loading />}
      {!providers.loading && !providers.error && (
        <Field label={t('models.provider')} hint={[where, refused].filter(Boolean).join(' · ') || undefined}>
          <select
            className={names.input}
            aria-label={t('models.provider')}
            value={picker.chosen?.provider ?? ''}
            onChange={(event) => picker.chooseProvider(event.target.value)}
          >
            <option value="">{t('model.default_provider', { name: picker.usual?.name ?? t('model.none') })}</option>
            <ProviderOptions all={providers.all} refuses={providers.refuses} />
          </select>
        </Field>
      )}
      {(refused || (picker.passedOn && project.ai_policy === 'local_only')) && (
        <div className={names.row}>
          <PermissionLink onClose={onClose} />
        </div>
      )}
      {!providers.loading && !providers.error && picker.unread && <KeyUnread onRetry={providers.reload} />}
      {!providers.loading && !providers.error && (
        <Field label={t('model.model')} hint={(picker.unread ? null : picker.issue || said) || undefined}>
          <PickField
            label={t('model.model')}
            className={names.input}
            value={picker.chosen ? picker.model : picker.follow}
            disabled={!provider || !!picker.issue || providers.refuses(provider)}
            onFocus={(event) => { if (!picker.chosen) event.target.select(); }}
            options={provider && !providers.refuses(provider) ? picker.models : []}
            spellCheck={false}
            onChange={picker.chooseModel}
          />
        </Field>
      )}
      {picker.chosen?.model.trim() && <p className={names.muted}>{t('model.only_here', { project: project.name })}</p>}
    </Window>
  );
}

/** Under an answer: who gave it, and what it took. */
export function SourceLine({ source }: { source: AnswerSource | null | undefined }) {
  const { t, number, money } = useI18n();
  const { names } = useKit();
  // Answers of older versions do not say it.
  if (!source) return null;
  const { model, local, tokens, cost, provider } = source;
  const parts = [
    model,
    tokens && t('usage.tokens', { count: allTokens(tokens), number: number(allTokens(tokens)) }),
    provider === 'chatgpt' ? t('usage.in_plan') : local ? t('usage.free') : cost === null ? t('usage.unknown') : t('usage.about', { cost: money(cost) }),
  ];
  return <p className={`source-line ${names.muted}`}>{parts.filter(Boolean).join(' · ')}</p>;
}
