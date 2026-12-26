// Which teams have an area of their own in the office, and which rest in a room.

import type { Desk } from '../../api/desks';
import { isGoingOn, type DeskLook } from '../desks';
import { inPlaces, latest } from '../seats';
import { AREAS } from './office';

export interface Team {
  lead: Desk;
  members: Desk[];
}

/** Seconds without anything new until a team gives its area away. */
const QUIET = 3600;

const lastOf = ({ lead, members }: Team) => Math.max(...[lead, ...members].map(latest));

/** Whether anything is going on, has just ended or waits for the user. */
export function isAwake(team: Team, look: (desk: Desk) => DeskLook, now: number): boolean {
  const looks = [team.lead, ...team.members].map(look);
  return now - lastOf(team) < QUIET || looks.some(({ state, need }) => isGoingOn(state) || need !== null);
}

/**
 * The teams with an area, by their places. Whoever has one keeps it for as long
 * as anything goes on. `wanted` were opened by the user, the last one first:
 * they come before all others, and the quietest one makes room.
 */
export function openTeams(before: string[], teams: Team[], isAwakeNow: (team: Team) => boolean, wanted: string[]): string[] {
  const wish = ({ lead }: Team) => (wanted.includes(lead.id) ? wanted.indexOf(lead.id) : wanted.length);
  const sits = ({ lead }: Team) => (before.includes(lead.id) ? 0 : 1);
  const ordered = teams.toSorted((a, b) => wish(a) - wish(b) || sits(a) - sits(b) || lastOf(b) - lastOf(a));
  const awake = ordered.filter((team) => wanted.includes(team.lead.id) || isAwakeNow(team));
  // There is always one, or the office would be empty.
  const chosen = (awake.length ? awake : teams.toSorted((a, b) => lastOf(b) - lastOf(a)).slice(0, 1)).slice(0, AREAS);
  return inPlaces(before, chosen.map(({ lead }) => lead.id));
}
