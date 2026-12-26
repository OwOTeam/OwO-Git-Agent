import type { Desk, DeskEvent, DeskItem, DeskNeed, DeskSpell, DeskState } from '../api/desks';
import type { WorkEnd } from '../api/work';

/** `absent`: it had not begun yet. */
export type SeatState = DeskState | 'absent';
export type ItemState = WorkEnd | 'waiting';

export interface ItemLook {
  item: DeskItem;
  state: ItemState;
  /** Seconds since it runs, waits, or how long it took. `null` if nobody can say. */
  time: number | null;
  /** Seconds it probably still takes, from the times before. */
  left: number | null;
}

/** What a desk looks like at a moment. */
export interface DeskLook {
  state: SeatState;
  spell: DeskSpell | null;
  /** What goes on beside it. */
  items: ItemLook[];
  /** What waits in the line or had its turn there and still runs, also if it waits for it itself. */
  lined: ItemLook[];
  /** Its place among what the user has to do, from 1. */
  need: number | null;
}

const holds = ({ from, to }: { from: number; to: number | null }, at: number) => from <= at && (to === null || at < to);

/** The desk with an id, also if its conversation goes on in a new record since. */
export const deskOf = (desks: Desk[], id: string | null) => desks.find((desk) => desk.id === id || desk.before.some((one) => one === id));

/** The stretch around a moment. They follow each other without gaps. */
export function spellAt(spells: DeskSpell[], at: number): DeskSpell | null {
  return spells.findLast(({ from }) => from <= at) ?? null;
}

/** When the state began that it is in, however often its work changed meanwhile. */
export function stateSince(spells: DeskSpell[], at: number): number | null {
  let since: number | null = null;
  const now = spellAt(spells, at);
  for (const spell of spells.filter(({ from }) => from <= at).reverse()) {
    if (spell.state !== now?.state) break;
    since = spell.from;
  }
  return since;
}

function itemAt(item: DeskItem, at: number): ItemLook {
  const { from, to, end, line, usual } = item;
  if (to !== null && to <= at) return { item, state: end, time: to - (line?.[1] ?? from), left: null };
  if (line && holds({ from: line[0], to: line[1] }, at)) return { item, state: 'waiting', time: at - line[0], left: null };
  if (end === 'unclear') return { item, state: end, time: null, left: null };
  const time = at - (line?.[1] ?? from);
  return { item, state: 'running', time, left: usual !== null && usual > time ? usual - time : null };
}

/** What went on beside it since it was asked for something, and what still does. */
export function itemsAt(desk: Desk, at: number): ItemLook[] {
  const asked = desk.asked.findLast((time) => time <= at) ?? 0;
  const begun = desk.items.filter(({ from }) => from <= at).map((item) => itemAt(item, at));
  return begun.filter(({ item, state }) => item.from >= asked || state === 'running' || state === 'waiting');
}

/** What only the user can do at a moment. Whoever waits longest comes first. */
export const needsAt = (needs: DeskNeed[], at: number) => needs.filter((need) => holds(need, at));

/** Only then it matters how old the news about a desk are. */
export const isGoingOn = (state: SeatState) => state === 'working' || state === 'in_line' || state === 'your_turn';

export const eventsUntil = (events: DeskEvent[], at: number) => events.filter((event) => event.at <= at);

/** Tells desks with the same name apart: when it was at work last, or since when it is. */
export function lastSeen({ spells }: Desk): { how: 'since' | 'until'; at: number } | null {
  const last = spells.at(-1);
  if (!last) return null;
  if (isGoingOn(last.state)) return { how: 'since', at: spells[0]!.from };
  const active = spells.findLastIndex(({ state }) => isGoingOn(state));
  if (active < 0) return { how: 'until', at: last.from };
  // It can have been silent for long before it said its last words.
  const rests = spells.slice(active + 1).find(({ state }) => state !== 'unclear');
  return { how: 'until', at: rests?.from ?? spells[active]!.to ?? last.from };
}

/** A desk that several things are wanted from has the number of the first one. */
export function lookAt(desk: Desk, needs: DeskNeed[], at: number): DeskLook {
  const spell = spellAt(desk.spells, at);
  const need = needs.findIndex(({ who }) => who === desk.id);
  const all = spell ? itemsAt(desk, at) : [];
  const goesOn = ({ state }: ItemLook) => state === 'running' || state === 'waiting';
  return {
    state: spell?.state ?? 'absent',
    spell,
    items: all.filter(({ item }) => item.beside),
    lined: all.filter((one) => one.item.line && goesOn(one)),
    need: need < 0 ? null : need + 1,
  };
}

/** Whose heavy work runs or waits for its turn. What runs comes first, and then whoever waits longest. */
export function inLine<Of>(desks: Of[], look: (desk: Of) => DeskLook) {
  const all = desks.flatMap((desk) => look(desk).lined.map(({ item, state }) => ({ desk, item, its: state, since: item.line![0] })));
  return all.sort((a, b) => a.its.localeCompare(b.its) || a.since - b.since);
}

/** How far something is on its way from one desk to the other, from 0 to 1, that takes `long` seconds. */
export const underWay = (events: DeskEvent[], at: number, long: number) =>
  events.filter((event) => event.to !== null && event.at <= at && at < event.at + long).map((event) => ({ event, way: (at - event.at) / long }));

/** At least so far back, however early it is in the day. */
const LEAST = 12 * 3600;

/** From when on the desks are read: midnight at the place of the user, or twelve hours. */
export function dayBefore(now: number): number {
  const day = new Date(now * 1000);
  const midnight = new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime() / 1000;
  return Math.min(midnight, Math.floor((now - LEAST) / 3600) * 3600);
}

/** The part of the day in which something happened, up to now. */
export function rangeOf(desks: Desk[], since: number, now: number) {
  const first = Math.min(now - 60, ...desks.flatMap(({ spells }) => spells.slice(0, 1).map(({ from }) => from)));
  return { from: Math.max(since, first), to: now };
}
