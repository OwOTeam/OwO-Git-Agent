import type { Card, NewTask, Plan, Project, TaskState } from '../api/types';

export type Choice = Omit<NewTask, 'route' | 'seen_route' | 'text' | 'check' | 'card' | 'model' | 'seen_model'>;

/**
 * What was chosen last in a project. Pushing, and an agent that asks for
 * nothing, are decided anew for every task.
 */
const USUAL = { permission: 'auto', tree: false, push: false } as const;
export const forTask = (choice: Choice): Choice => choice.permission === 'plan' ? { ...choice, tree: false, push: false } : choice;
export const remembered = (project: Project, agent: Choice['agent']): Choice => {
  const text = localStorage.getItem(`owo-task-${project.id}`);
  // Earlier versions have noted more.
  const { agent: used, permission, tree } = { ...USUAL, agent, ...(text ? (JSON.parse(text) as Partial<Choice>) : {}) };
  const last: Choice = { agent: used, permission, tree, push: false };
  return last.permission === 'full' ? { ...last, permission: USUAL.permission } : forTask(last);
};

export function agentIssue(agent?: Pick<Plan, 'installed' | 'checked_at' | 'signed_in' | 'gateway' | 'error'>) {
  if (agent && !agent.installed) return 'plan.missing_text';
  return agent?.checked_at && !agent.signed_in && !agent.gateway && !agent.error ? 'plan.signed_out' : null;
}
export type Draft = { text: string; card: Card | null; prefilled?: boolean };
export const blank: Draft = { text: '', card: null };
/** A file line can get another card's id after a scan. Only restore an unambiguous match. */
export function resumeDraft(old: Draft[], incoming: Draft): Draft[] {
  const { card } = incoming;
  const matches = ({ card: other }: Draft) => card && other && (card.line
    ? other.line?.path === card.line.path && ((other.id === card.id && other.line.file === card.line.file) ||
      (other.line.alone && card.line.alone && other.line.text === card.line.text))
    : !other.line && other.id === card.id);
  const kept = old.find(matches);
  return [kept && !kept.prefilled ? { card, text: kept.text } : incoming, ...old.filter((one) => one.card && !one.prefilled && !matches(one))];
}

// A late reply must not erase edits made after the request was sent.
export function sentDraft(old: Draft[], draft: Draft) {
  return old[0] === draft && old.length > 1 ? [blank, ...old.slice(1)] : old.filter((one) => one !== draft);
}


export const isActive = (state: TaskState) => state === 'working' || state === 'asking';
export const isClosed = (state: TaskState) => state === 'accepted' || state === 'discarded';
