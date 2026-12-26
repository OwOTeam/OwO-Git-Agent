import { useState } from 'react';
import type { AgentModel } from '../../api/agentModels';
import type { Agent, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { effortsOf, findOffer, lacksName, modelText, NO_MODEL, type ModelLevel } from '../../lib/agentModels';
import { useOffers } from '../../logic/agentModels';
import { AGENT_NAMES } from '../../logic/agents';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';

const [FOLLOW, OWN, TYPED] = ['', ' own', ' typed'];

/**
 * The model of an agent and how hard it thinks. A `value` of null follows
 * `next`, the level behind this one. Without `next`, there is nothing to follow.
 */
export function ModelFields({
  agent,
  project,
  value,
  next,
  onChange,
}: {
  agent: Agent;
  project?: Project;
  value: AgentModel | null;
  next?: { model: AgentModel; level: ModelLevel };
  onChange: (value: AgentModel | null) => void;
}) {
  const { t } = useI18n();
  const { Field, names } = useKit();
  const { data: offers, error, allowed } = useOffers(agent, project);
  const [wantsToType, setTyping] = useState(false);
  // Once the choice is kept elsewhere, there is nothing left to type.
  const typing = lacksName(value) || (wantsToType && value !== null);
  const name = AGENT_NAMES[agent];
  const now = value ?? next?.model ?? NO_MODEL;
  const { efforts, usual } = effortsOf(agent, offers, now);
  const follows = next && next.level !== 'agent' ? next : undefined;
  const own = modelText(offers?.own ?? NO_MODEL);
  const listed = offers?.models ?? [];
  // A name that was typed earlier, or that is no longer offered.
  const strange = value?.model && !listed.some(({ model }) => model === value.model) ? value.model : null;
  const chosen = typing ? TYPED : value ? (value.model ?? OWN) : follows ? FOLLOW : OWN;
  const choose = (id: string) => {
    setTyping(id === TYPED);
    // Until there is a name, nobody can start with this.
    if (id === TYPED) return onChange({ model: value?.model ?? '', effort: null });
    if (id === FOLLOW) return onChange(null);
    // Each model has levels of its own.
    const model = id === OWN ? null : id;
    const kept = effortsOf(agent, offers, { model, effort: null }).efforts.find((effort) => effort === value?.effort);
    // Leaving it to the agent is only a choice where something else would count.
    onChange(follows || model || kept ? { model, effort: kept ?? null } : null);
  };
  const from = value ? 'task' : follows ? follows.level : 'agent';
  const goesOn = next?.level === 'before';
  // To go back to it in a conversation, somebody has to know its name.
  const canLeave = !goesOn || !!offers?.own.model || chosen === OWN;
  const means = findOffer(offers, now.model)?.means;
  const hints = [
    next && !(goesOn && value) && t(`model.from_${from}`, { agent: name }),
    // What a short name such as "opus" stands for.
    means && now.model !== means && t('model.means', { model: means }),
  ].filter(Boolean);
  return (
    <Gliding as="div" className="model-fields">
      <Field label={t('model.model')} hint={hints.join(' · ') || undefined}>
        <select className={names.input} value={chosen} onChange={(event) => choose(event.target.value)}>
          {follows && (
            <option value={FOLLOW}>
              {t(`model.follow_${follows.level}`, { model: modelText(follows.model) || t('model.own_short', { agent: name }) })}
            </option>
          )}
          {canLeave && <option value={OWN}>{own ? t('model.own', { agent: name, model: own }) : t('model.own_unknown', { agent: name })}</option>}
          {listed.map((offer) => (
            <option key={offer.model} value={offer.model}>
              {offer.means ? `${offer.name} (${offer.means})` : offer.name}
            </option>
          ))}
          {strange && !typing && <option value={strange}>{strange}</option>}
          <option value={TYPED}>{t('model.type')}</option>
        </select>
      </Field>
      {typing && (
        <Field label={t('model.name')}>
          <input
            className={names.input}
            value={value?.model ?? ''}
            placeholder={agent === 'claude' ? 'claude-opus-5-6' : 'gpt-5.5'}
            spellCheck={false}
            autoCapitalize="none"
            onChange={(event) => onChange({ model: event.target.value.trim(), effort: value?.effort ?? null })}
          />
        </Field>
      )}
      <Field label={t('model.effort')}>
        <select
          className={names.input}
          value={now.effort ?? ''}
          disabled={!efforts.length}
          onChange={(event) => onChange({ model: now.model, effort: event.target.value || null })}
        >
          <option value="">{!efforts.length ? t('model.no_effort') : usual ? t('model.usual_effort', { effort: usual }) : t('model.own_unknown', { agent: name })}</option>
          {[...efforts, ...(now.effort && !efforts.includes(now.effort) ? [now.effort] : [])].map((effort) => (
            <option key={effort} value={effort}>
              {effort}
            </option>
          ))}
        </select>
      </Field>
      {!allowed && <p className={names.muted}>{t('model.list_later', { agent: name })}</p>}
      {(error || offers?.error) && <p className={names.muted}>{t('model.no_offers', { agent: name })}</p>}
    </Gliding>
  );
}
