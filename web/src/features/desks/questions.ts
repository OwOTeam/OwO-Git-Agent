import type { Desk, DeskNeed, DeskSpell } from '../../api/desks';
import { teamOf } from '../../lib/seats';

/** A question can remain in the record after the conversation has closed.
 * Only the engine knows whether it still needs an answer. */
export function questionOf(desk: Desk, spell: DeskSpell | null, needs: DeskNeed[]) {
  if (desk.is_helper || !spell || !['asked', 'asks', 'shows_plan'].includes(spell.doing.kind)) return null;
  const waits = needs.some((need) => need.who === desk.id && need.from === spell.from && (need.why === 'question' || need.why === 'plan'));
  return waits ? 'confirmed' : 'unconfirmed';
}

/** The same teams as on the floor, including the lead and indirect reports. */
export function teamsOf(desks: Desk[], leads: Desk[]) {
  const teams = new Map<string, Desk>();
  for (const lead of leads) {
    teams.set(lead.id, lead);
    for (const member of teamOf(desks, lead)) teams.set(member.id, lead);
  }
  return teams;
}
