import type { AgentModel } from '../api/agentModels';
import type { Agent, Project } from '../api/types';
import { useI18n } from '../i18n';
import { effortsOf, findOffer, modelTitle, NO_MODEL, type ModelLevel } from '../lib/agentModels';
import { AGENT_NAMES } from './agents';
import { useOffers } from './agentModels';

export const [FOLLOW, OWN, TYPED] = ['', ' own', ' typed'];

export interface Next {
  model: AgentModel;
  level: ModelLevel;
}

/**
 * Which models an agent has and what choosing one of them means. A `value` of
 * null follows `next`, the level behind this one.
 */
export function useModelChoice(agent: Agent, project: Project | undefined, value: AgentModel | null, next: Next | undefined, asks = true) {
  const { t } = useI18n();
  const resource = useOffers(agent, project, asks);
  const { data: offers, isSure } = resource;
  const now = value ?? next?.model ?? NO_MODEL;
  const { efforts, usual } = effortsOf(agent, offers, now);
  const follows = next && next.level !== 'agent' ? next : undefined;
  const own = modelTitle(offers, offers?.own ?? NO_MODEL);
  const listed = offers?.models ?? [];
  // A name that was typed earlier, or that is no longer offered.
  const strange = value?.model && !listed.some(({ model }) => model === value.model) ? value.model : null;
  const chosen = value ? (value.model ?? OWN) : follows ? FOLLOW : OWN;
  // To go back to it in a conversation, somebody has to know its name.
  const canLeave = next?.level !== 'before' || !!offers?.own.model || chosen === OWN;
  const means = findOffer(offers, now.model)?.means;
  return {
    ...resource, offers, now, efforts, usual, follows, listed, strange, chosen, canLeave,
    /** What a short name such as "opus" stands for. */
    means: means && now.model !== means ? means : null,
    followText: follows && t(`model.follow_${follows.level}`, { model: modelTitle(offers, follows.model) || t('model.own_short') }),
    ownText: own ? t(isSure ? 'model.own' : 'model.own_usually', { model: own }) : t('model.own_unknown', { agent: AGENT_NAMES[agent] }),
    /** The value for an entry of the list. Each model has levels of its own. */
    pick: (id: string): AgentModel | null => {
      if (id === TYPED) return { model: value?.model ?? '', effort: null };
      if (id === FOLLOW) return null;
      const model = id === OWN ? null : id;
      const kept = effortsOf(agent, offers, { model, effort: null }).efforts.find((effort) => effort === value?.effort);
      // Leaving it to the agent is only a choice where something else would count.
      return follows || model || kept ? { model, effort: kept ?? null } : null;
    },
    /** For the button: the name people know, or the one of the agent. */
    title: findOffer(offers, now.model ?? offers?.own.model ?? null)?.name ?? now.model ?? offers?.own.model ?? AGENT_NAMES[agent],
    level: now.effort ?? usual,
  };
}

export type ModelChoice = ReturnType<typeof useModelChoice>;
