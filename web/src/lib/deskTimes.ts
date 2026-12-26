import type { Desk, DeskEvent, DeskState } from '../api/desks';

export interface TimePart {
  from: number;
  to: number;
  state: DeskState;
}

export interface TimeTick {
  at: number;
  /** From 0 to 1. */
  place: number;
  /** What stands above it: the day and the hour, the hour, or nothing because there is no room. */
  says: 'day' | 'clock' | null;
}

interface Span {
  from: number;
  to: number;
}

const MINUTE = 60;
const STEPS = [5, 10, 15, 30, 60, 120, 180, 360].map((minutes) => minutes * MINUTE);
/** Room for one label beside another. */
const LABEL = 64;
/** And after one that also names the day. */
const DAY_LABEL = 150;
/** The moment that is shown stands at the end most of the time. */
const END_LABEL = 96;

export const placeIn = ({ from, to }: Span, at: number) => Math.max(0, Math.min(1, (at - from) / (to - from)));

/** The same state for a while is one line, whatever it did meanwhile. */
export function partsOf({ spells }: Desk, range: Span): TimePart[] {
  const found: TimePart[] = [];
  for (const { from, to, state } of spells) {
    const end = Math.min(to ?? range.to, range.to);
    if (end < range.from) continue;
    const last = found.at(-1);
    if (last?.state === state) last.to = end;
    else found.push({ from: Math.max(from, range.from), to: end, state });
  }
  return found;
}

const isBefore = (at: number, other: number) => new Date(at * 1000).toDateString() !== new Date(other * 1000).toDateString();

/** Full hours or parts of them at the place of the user, as many as fit. */
export function ticksIn(range: Span, width: number): TimeTick[] {
  const most = Math.max(2, Math.floor(width / LABEL));
  const step = STEPS.find((one) => (range.to - range.from) / one <= most) ?? STEPS.at(-1)!;
  const day = new Date(range.from * 1000);
  const midnight = new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime() / 1000;
  const ticks: TimeTick[] = [];
  for (let at = midnight + Math.ceil((range.from - midnight) / step) * step; at <= range.to; at += step) {
    const place = placeIn(range, at);
    const first = ticks[0];
    // The day stands only in front of the first one. That takes room, so what is too close stays without words.
    const isCovered = (1 - place) * width < END_LABEL || (first && isBefore(first.at, range.to) && (place - first.place) * width < DAY_LABEL);
    const says = isCovered ? null : first ? 'clock' : 'day';
    ticks.push({ at, place, says });
  }
  return ticks;
}

/** When somebody was at work for the last time. A line ends there. */
export function endOf(desk: Desk): number {
  const last = desk.spells.at(-1);
  const isOver = last && (last.state === 'done' || last.state === 'halted' || last.state === 'unclear');
  return isOver ? last.from : Infinity;
}

/** What the line of a desk does in one row of the list. The latest row is on top. */
export interface Track {
  above: boolean;
  below: boolean;
  /** Its line leaves the first one here, or comes back to it. */
  bend: 'out' | 'back' | null;
}

export function tracksOf(desks: Desk[], event: DeskEvent): Track[] {
  return desks.map((desk, column) => {
    const from = desk.spells[0]?.from ?? Infinity;
    const to = endOf(desk);
    const isOut = column > 0 && event.kind === 'handed_out' && event.to === desk.id;
    const isBack = column > 0 && event.from === desk.id && (event.kind === 'merged' || event.kind === 'returned');
    const isOn = from <= event.at && event.at <= to;
    return {
      above: !isOut && isOn && event.at < to,
      below: !isBack && !isOut && from < event.at && isOn,
      bend: isOut ? 'out' : isBack ? 'back' : null,
    };
  });
}
