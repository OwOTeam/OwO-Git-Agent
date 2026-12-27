import type { Desk } from '../api/desks';
import { isGoingOn, type DeskLook } from './desks';

/** Around the one that leads. More of them cannot be told apart by their colours. */
export const SEATS = 6;

/** With more people in the picture, what is written about each of them hides the others. Then only how they are is left. */
const TALKATIVE = 5;
export const isBrief = (people: number) => people > TALKATIVE;

const chiefOf = (desks: Desk[], desk: Desk) => desks.find(({ id }) => id === desk.chief);

/** Everybody above it. Records that name each other in a circle are no reason to stop here. */
function above(desks: Desk[], desk: Desk): Desk[] {
  const found: Desk[] = [];
  for (let next = chiefOf(desks, desk); next && next !== desk && !found.includes(next); next = chiefOf(desks, next)) found.push(next);
  return found;
}

export const latest = ({ spells }: Desk) => spells.at(-1)?.from ?? 0;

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

const below = (desks: Desk[], chief: Desk, seen: Desk[]): Desk[] =>
  desks.filter((desk) => desk.chief === chief.id && !seen.includes(desk)).flatMap((desk) => [desk, ...below(desks, desk, [...seen, desk])]);

/** Those who belong to a lead, each behind the one that sent it. */
export const teamOf = (desks: Desk[], lead: Desk): Desk[] => below(desks, lead, [lead]);

/** All who belong to nobody that leads, and whoever they have sent. */
export function aloneOf(desks: Desk[], leads: Desk[]): Desk[] {
  const isElsewhere = (desk: Desk) => leads.some((one) => one === desk || above(desks, desk).includes(one));
  return desks.filter((desk) => !isElsewhere(desk) && !chiefOf(desks, desk)).flatMap((desk) => [desk, ...below(desks, desk, [desk])]);
}

/** The team of a lead, and then all who belong to nobody. */
export const around = (desks: Desk[], lead: Desk | null, leads: Desk[]): Desk[] => [...(lead ? teamOf(desks, lead) : []), ...aloneOf(desks, leads)];

/** Who needs the user comes first, then who is at work or has failed. Those that ended give way. */
function rank({ state, need }: DeskLook) {
  if (need !== null) return 0;
  return state === 'failed' || isGoingOn(state) ? 1 : 2;
}

/** Free places are taken from the front. The others move up only if somebody is gone for good. */
export function inPlaces(before: string[], chosen: string[]): string[] {
  const fresh = chosen.filter((id) => !before.includes(id));
  const places = before.map((id) => (chosen.includes(id) ? id : fresh.shift()));
  return [...places, ...fresh].filter((id) => id !== undefined);
}

/**
 * Who has a seat, by their places. Whoever sits keeps the place, so that
 * nothing jumps, until somebody comes who is more urgent.
 */
export function seated(before: string[], members: Desk[], look: (desk: Desk) => DeskLook, most = SEATS): string[] {
  const ranks = new Map(members.map((desk) => [desk.id, rank(look(desk))]));
  const sits = (desk: Desk) => (before.includes(desk.id) ? 0 : 1);
  const chosen = members
    .toSorted((a, b) => ranks.get(a.id)! - ranks.get(b.id)! || sits(a) - sits(b) || latest(b) - latest(a))
    .slice(0, most)
    .map(({ id }) => id);
  return inPlaces(before, members.map(({ id }) => id).filter((id) => chosen.includes(id)));
}
