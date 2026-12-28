import type { Agent, WorkActor } from '../api/types';
import type { AgentGroup } from '../lib/actors';

export type TalkFilter = 'all' | 'waiting' | 'failed';

/** Use the same verdict as the label, including whether the user can still respond. */
const waiting = ({ outcome }: WorkActor) => outcome?.waits;
const failed = ({ outcome }: WorkActor) => outcome?.state === 'failed';
const priority = (actor: WorkActor) => waiting(actor) ? 0 : failed(actor) ? 1 : !actor.outcome ? 2 : 3;

/** The groups already exclude helpers. Counting happens before filtering, so the other choice keeps its number. */
export function conversationsFor(groups: AgentGroup[], filter: TalkFilter, grouped: boolean) {
  const all = groups.flatMap(({ talks }) => talks);
  const shown: { agent: Agent | null; talks: WorkActor[] }[] = [];
  const lists = grouped ? groups : [{ agent: null, talks: all }];
  for (const { agent, talks } of lists) {
    const rows = talks.filter((actor) => filter === 'all' || (filter === 'waiting' ? waiting(actor) : failed(actor)));
    rows.sort((a, b) => priority(a) - priority(b) || Date.parse(b.active_at) - Date.parse(a.active_at));
    if (rows.length) shown.push({ agent, talks: rows });
  }
  return { shown, waiting: all.filter(waiting).length, failed: all.filter(failed).length };
}
