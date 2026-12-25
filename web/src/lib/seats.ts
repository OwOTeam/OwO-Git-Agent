import type { Desk } from '../api/desks';
import type { DeskLook } from './desks';

/** Around the one that leads. More of them cannot be told apart by their colours. */
export const SEATS = 6;

const chiefOf = (desks: Desk[], desk: Desk) => desks.find(({ id }) => id === desk.chief);

/** Everybody above it. Records that name each other in a circle are no reason to stop here. */
function above(desks: Desk[], desk: Desk): Desk[] {
  const found: Desk[] = [];
  for (let next = chiefOf(desks, desk); next && next !== desk && !found.includes(next); next = chiefOf(desks, next)) found.push(next);
  return found;
}

const latest = ({ spells }: Desk) => spells.at(-1)?.from ?? 0;

/**
 * Those that lead a team of their own. Without any, the one with the most
 * helpers has the main place, so that nobody has to look for it.
 */
export function leadsOf(desks: Desk[]): Desk[] {
  const strong = desks.filter((desk) => desk.leads && !above(desks, desk).some(({ leads }) => leads));
  if (strong.length) return strong.sort((a, b) => latest(b) - latest(a));
  const helpers = (desk: Desk) => desks.filter(({ chief }) => chief === desk.id).length;
  const weak = desks.filter((desk) => helpers(desk) > 0 && !chiefOf(desks, desk));
  return weak.sort((a, b) => helpers(b) - helpers(a) || latest(b) - latest(a)).slice(0, 1);
}

/** Those who belong to a lead, each behind the one that sent it, and then all who belong to nobody. */
export function around(desks: Desk[], lead: Desk | null, leads: Desk[]): Desk[] {
  const below = (chief: Desk, seen: Desk[]): Desk[] =>
    desks.filter((desk) => desk.chief === chief.id && !seen.includes(desk)).flatMap((desk) => [desk, ...below(desk, [...seen, desk])]);
  const team = lead ? below(lead, [lead]) : [];
  const isElsewhere = (desk: Desk) => leads.some((one) => one === desk || above(desks, desk).includes(one));
  const alone = desks.filter((desk) => !isElsewhere(desk) && !chiefOf(desks, desk)).flatMap((desk) => [desk, ...below(desk, [desk])]);
  return [...team, ...alone];
}

/** Who needs the user comes first, then who is at work or has failed. Those that ended give way. */
function rank({ state, need }: DeskLook) {
  if (need !== null) return 0;
  return state === 'failed' || state === 'working' || state === 'in_line' || state === 'your_turn' ? 1 : 2;
}

/**
 * Who has a seat, by their places. Whoever sits keeps the place, so that
 * nothing jumps, until somebody comes who is more urgent.
 */
export function seated(before: string[], members: Desk[], look: (desk: Desk) => DeskLook): string[] {
  const ranks = new Map(members.map((desk) => [desk.id, rank(look(desk))]));
  const sits = (desk: Desk) => (before.includes(desk.id) ? 0 : 1);
  const chosen = members
    .toSorted((a, b) => ranks.get(a.id)! - ranks.get(b.id)! || sits(a) - sits(b) || latest(b) - latest(a))
    .slice(0, SEATS)
    .map(({ id }) => id);
  const fresh = members.map(({ id }) => id).filter((id) => chosen.includes(id) && !before.includes(id));
  // The free places are taken from the front. The others move up only if somebody is gone for good.
  const places = before.map((id) => (chosen.includes(id) ? id : fresh.shift()));
  return [...places, ...fresh].filter((id) => id !== undefined);
}
