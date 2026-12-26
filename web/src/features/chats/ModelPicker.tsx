import { Bot, CircleAlert, Settings2 } from 'lucide-react';
import type { AnswerSource, ModelChoice, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { allTokens, paidBy, runsWhere } from '../../lib/usage';
import { useChatModel, useModelPicker } from '../../logic/chatModel';
import { CHATGPT_USAGE } from '../../logic/chatgpt';
import { isGateway } from '../../logic/providers';
import { useLowQuota } from '../../logic/quota';
import { useShell } from '../../logic/shell';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';
import { Tick } from '../../parts/Tick';

/** Says who will answer, and lets the user choose somebody else. */
export function ModelButton({ project, disabled }: { project: Project; disabled: boolean }) {
  const { t, money } = useI18n();
  const { Button, Tag } = useKit();
  const { open } = useTools();
  const { loading, current, provider } = useChatModel(project);
  const low = useLowQuota(provider);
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
  const { Button, Card, Loading, Problem, Tag, Window, names } = useKit();
  const { usual } = useChatModel(project);
  const picker = useModelPicker(project, onClose);
  const { offers, shown } = picker;
  const option = (choice: ModelChoice | null, name: string, hint?: string | null, disabled = false) => (
    <label key={name} className={names.check}>
      <Tick
        type="radio"
        name="chat-model"
        checked={picker.isChosen(choice)}
        disabled={disabled}
        onChange={() => picker.choose(choice)}
      />
      <span className="model-list__name">
        {name}
        {hint && <span className={names.muted}>{hint}</span>}
      </span>
    </label>
  );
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
          <Button kind="primary" busy={picker.busy} onClick={() => void picker.save()}>
            {t('model.use')}
          </Button>
        </>
      }
    >
      <p className={names.muted}>{t('model.text')}</p>
      <div className="model-list">{option(null, t('model.usual'), usual ?? t('model.none'))}</div>
      {picker.searchable && (
        <input
          type="search"
          className={names.input}
          value={picker.search}
          placeholder={t('model.search')}
          aria-label={t('model.search')}
          onChange={(event) => picker.setSearch(event.target.value)}
        />
      )}
      {offers.error && <Problem error={offers.error} onRetry={offers.reload} />}
      {offers.loading && <Loading label={t('model.loading')} />}
      {shown.map(({ provider, models, error, refused, passedOn, refuses }) => {
        const by = isGateway(provider) ? null : BY[paidBy(provider)];
        return (
          <Card key={provider.id} title={provider.name} mark={<Tag>{[t(runsWhere(provider)), by && t(by)].filter(Boolean).join(' · ')}</Tag>}>
            {refused && <p className={names.muted}>{t('model.refused')}</p>}
            {error && <p className={names.muted}>{t('model.no_list', { reason: explain(error) })}</p>}
            <div className="model-list" role="radiogroup" aria-label={provider.name}>
              {models.map((model) =>
                option({ provider: provider.id, model }, model, passedOn(model) ? t('model.passed_on') : null, refuses(model)),
              )}
              {!models.length && <span className={names.muted}>{t('model.not_found')}</span>}
            </div>
          </Card>
        );
      })}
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
