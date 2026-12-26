import { useRef, useState } from 'react';
import type { Desk } from '../api/desks';
import { deskOf, lookAt, needsAt } from '../lib/desks';
import { capacity } from '../lib/floor/office';
import { isAwake, openTeams, type Team } from '../lib/floor/teams';
import { aloneOf, SEATS, seated, teamOf } from '../lib/seats';
import type { DesksState } from './desks';

/** A team as it sits in the office. */
export interface Crew {
  lead: Desk;
  /** In their places. */
  seats: Desk[];
  /** Without a seat. */
  others: Desk[];
}

/** Names of the places of those who work for nobody. */
const ALONE = 'alone';

/**
 * Who sits where when all teams share one office. Areas and seats belong to the
 * present: looking back moves nobody, and whoever sits keeps the place.
 */
export function useCrews(state: DesksState) {
  const { view, leads, now } = state;
  const [wanted, setWanted] = useState<string[]>([]);
  const kept = useRef<{ areas: string[]; seats: Record<string, string[]> }>({ areas: [], seats: {} });
  const desks = view?.desks ?? [];
  const waiting = view ? needsAt(view.needs, now) : [];
  const look = (desk: Desk) => lookAt(desk, waiting, now);

  /** Whoever goes on in a new record is still the same. */
  const today = (ids: string[], among: Desk[]) => [...new Set(ids.map((id) => deskOf(among, id)?.id ?? id))];
  const sit = (name: string, members: Desk[], most: number) => {
    const ids = seated(today(kept.current.seats[name] ?? [], members), members, look, most);
    kept.current.seats[name] = ids;
    return { seats: ids.flatMap((id) => deskOf(members, id) ?? []), others: members.filter(({ id }) => !ids.includes(id)) };
  };

  const teams: Team[] = leads.map((lead) => ({ lead, members: teamOf(desks, lead) }));
  const areas = openTeams(today(kept.current.areas, leads), teams, (team) => isAwake(team, look, now), today(wanted, leads));
  kept.current.areas = areas;
  const open: Crew[] = areas.flatMap((id) => {
    const team = teams.find(({ lead }) => lead.id === id);
    if (!team) return [];
    const known = [id, ...team.lead.before].find((one) => kept.current.seats[one]) ?? id;
    return [{ lead: team.lead, ...sit(known, team.members, SEATS) }];
  });
  const resting = teams.filter(({ lead }) => !areas.includes(lead.id));
  const largest = Math.max(0, ...open.map(({ seats }) => seats.length));
  const { rooms, alone } = capacity(open.length, largest, resting.length);
  const single = sit(ALONE, aloneOf(desks, leads), alone);
  return {
    open,
    closed: resting.slice(0, rooms),
    single,
    /** Everybody who is only listed. */
    others: [...open.flatMap(({ others }) => others), ...single.others, ...resting.slice(rooms).flatMap(({ lead, members }) => [lead, ...members])],
    /** Gives a team that rests an area. */
    wake: (lead: Desk) => setWanted((old) => [lead.id, ...old.filter((id) => id !== lead.id)]),
  };
}

