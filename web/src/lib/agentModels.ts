import type { AgentModel, AgentModels, AgentOffer, AgentOffers } from '../api/agentModels';
import type { Agent } from '../api/types';

export type ModelLevel = 'task' | 'project' | 'settings' | 'agent';

export const NO_MODEL: AgentModel = { model: null, effort: null };

/** For a name that is not in the list: the levels the agents write down themselves. */
const USUAL_EFFORTS: Record<Agent, string[]> = {
  claude: ['low', 'medium', 'high', 'xhigh', 'max'],
  codex: ['low', 'medium', 'high', 'xhigh'],
};

/** What counts without a choice for this one task. The service decides the same way. */
export function inherited(agent: Agent, project: AgentModels | null, settings: AgentModels): { model: AgentModel; level: ModelLevel } {
  if (project?.[agent]) return { model: project[agent], level: 'project' };
  if (settings[agent]) return { model: settings[agent], level: 'settings' };
  return { model: NO_MODEL, level: 'agent' };
}

export const findOffer = (offers: AgentOffers | undefined, model: string | null): AgentOffer | undefined =>
  offers?.models.find((offer) => offer.model === model) ?? offers?.models.find((offer) => offer.means === model && model !== null);

/** The levels to choose from, and the one it has without a choice, if somebody knows it. */
export function effortsOf(agent: Agent, offers: AgentOffers | undefined, { model }: AgentModel): { efforts: string[]; usual: string | null } {
  const own = offers?.own ?? NO_MODEL;
  const offer = findOffer(offers, model ?? own.model);
  return { efforts: offer?.efforts ?? USUAL_EFFORTS[agent], usual: model ? (offer?.effort ?? null) : own.effort };
}

/** Such as `opus · high`, or nothing if the agent decides both. */
export const modelText = ({ model, effort }: AgentModel) => [model, effort].filter(Boolean).join(' · ');

/** Whether what works is what was chosen. A short name stands for a longer one. */
export function isAsChosen(chosen: string | null, works: string | null): boolean {
  if (!chosen || !works) return true;
  const plain = chosen.toLowerCase().replace(/\[.*$/, '');
  return works.toLowerCase().includes(plain) || !/^(claude-|gpt-|fable$|opus$|sonnet$|haiku$)/.test(plain);
}
