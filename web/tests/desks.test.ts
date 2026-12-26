import { expect, test } from 'vitest';
import type { Desk, DeskEvent, DeskItem, DeskNeed, DeskSpell, DeskState } from '../src/api/desks';
import { dayBefore, deskOf, eventsUntil, isGoingOn, itemsAt, lastSeen, lookAt, needsAt, rangeOf, spellAt, stateSince, underWay, type DeskLook } from '../src/lib/desks';
import { endOf, partsOf, ticksIn, tracksOf } from '../src/lib/deskTimes';
import { around, leadsOf, seated, SEATS } from '../src/lib/seats';
import { wire } from '../src/lib/wires';

const spell = (from: number, to: number | null, state: DeskState): DeskSpell => ({ from, to, state, doing: { kind: 'thinks' }, step: null, steps: null });

const desk = (id: string, more: Partial<Desk> = {}): Desk => ({
  agent: 'claude',
  id,
  before: [],
  title: id,
  role: null,
  is_helper: false,
  live: false,
  chief: null,
  leads: false,
  below: 0,
  model: null,
  folder: '/p',
  branch: null,
  asked: [],
  spells: [spell(100, null, 'working')],
  items: [],
  ...more,
});

const item = (id: string, more: Partial<DeskItem>): DeskItem => ({ id, name: id, category: 'test', from: 100, to: null, end: 'running', beside: true, line: null, usual: null, helper: null, ...more });
const event = (more: Partial<DeskEvent>): DeskEvent => ({ id: 'x', at: 100, kind: 'told', from: 'a', to: 'lead', title: '', ...more });

test('a moment looks the same from both directions', () => {
  const one = desk('a', {
    asked: [100, 400],
    spells: [spell(100, 200, 'working'), spell(200, 300, 'in_line'), spell(300, 350, 'failed'), spell(350, null, 'working')],
    items: [
      item('first', { from: 120, to: 300, end: 'failed', line: [120, 200] }),
      item('second', { from: 420, to: 500, end: 'done' }),
      item('third', { from: 430, usual: 100 }),
    ],
  });
  const needs: DeskNeed[] = [{ who: 'a', from: 300, to: 350, why: 'plan' }];
  const look = (at: number) => JSON.stringify(lookAt(one, needsAt(needs, at), at));
  const moments = Array.from({ length: 60 }, (_, at) => 50 + at * 10);
  const forwards = moments.map(look);
  const backwards = moments.toReversed().map(look).toReversed();
  expect(backwards).toEqual(forwards);
  // The end belongs to what comes next.
  expect(spellAt(one.spells, 200)?.state).toBe('in_line');
  expect(lookAt(one, [], 50)).toEqual({ state: 'absent', spell: null, items: [], lined: [], need: null });
});

test('how old the news are is only said about somebody who is at it', () => {
  const states = ['working', 'in_line', 'your_turn', 'done', 'halted', 'failed', 'unclear', 'absent'] as const;
  expect(states.filter(isGoingOn)).toEqual(['working', 'in_line', 'your_turn']);
});

test('an old id leads to the desk of the new record', () => {
  const all = [desk('c', { before: ['a', 'b'] }), desk('d')];
  expect(['a', 'b', 'c', 'd', 'e', null].map((id) => deskOf(all, id)?.id)).toEqual(['c', 'c', 'c', 'd', undefined, undefined]);
});

test('desks with the same name are told apart by when they were at work', () => {
  const seen = (...spells: DeskSpell[]) => lastSeen(desk('a', { spells }));
  expect(seen(spell(100, 200, 'working'), spell(200, 300, 'done'), spell(300, null, 'halted'))).toEqual({ how: 'until', at: 200 });
  expect(seen(spell(100, 200, 'halted'), spell(200, null, 'in_line'))).toEqual({ how: 'since', at: 100 });
  expect(seen(spell(100, 200, 'working'), spell(200, 500, 'unclear'), spell(500, null, 'done'))).toEqual({ how: 'until', at: 500 });
  expect(seen(spell(100, 200, 'working'), spell(200, null, 'unclear'))).toEqual({ how: 'until', at: 200 });
  // All that is known of the day is that it rests.
  expect(seen(spell(100, null, 'done'))).toEqual({ how: 'until', at: 100 });
  expect(seen()).toBeNull();
});

test('every item has a result of its own, and it does not know the future', () => {
  const one = desk('a', {
    asked: [100, 400],
    items: [
      item('failed', { from: 120, to: 300, end: 'failed', line: [120, 200] }),
      item('still', { from: 130 }),
      item('lost', { from: 410, end: 'unclear' }),
      item('known', { from: 430, usual: 100 }),
    ],
  });
  const states = (at: number) => itemsAt(one, at).map(({ item: { id }, state, time, left }) => [id, state, time, left]);
  expect(states(150)).toEqual([['failed', 'waiting', 30, null], ['still', 'running', 20, null]]);
  expect(states(250)).toEqual([['failed', 'running', 50, null], ['still', 'running', 120, null]]);
  expect(states(300)).toEqual([['failed', 'failed', 100, null], ['still', 'running', 170, null]]);
  // A new request: what is over belongs to the one before.
  expect(states(450)).toEqual([['still', 'running', 320, null], ['lost', 'unclear', null, null], ['known', 'running', 20, 80]]);
  // It takes longer than usual, so nothing can be said about the rest.
  expect(states(600).at(-1)).toEqual(['known', 'running', 170, null]);
});

test('the numbers are the same at the top and at the desks', () => {
  const needs: DeskNeed[] = [
    { who: 'b', from: 10, to: null, why: 'plan' },
    { who: 'a', from: 20, to: null, why: 'permission' },
    { who: 'b', from: 30, to: null, why: 'long', what: 'Tests' },
  ];
  expect(lookAt(desk('b'), needs, 200).need).toBe(1);
  expect(lookAt(desk('a'), needs, 200).need).toBe(2);
  expect(lookAt(desk('c'), needs, 200).need).toBeNull();
});

test('events are on their way for a moment', () => {
  const events = [event({ at: 100 }), event({ id: 'y', at: 200, to: null })];
  expect(underWay(events, 105, 20).map(({ way }) => way)).toEqual([0.25]);
  expect(underWay(events, 130, 20)).toEqual([]);
  expect(underWay(events, 205, 20)).toEqual([]);
  expect(eventsUntil(events, 199)).toHaveLength(1);
});

test('the state goes back to when it began', () => {
  const spells = [spell(1, 5, 'done'), spell(5, 7, 'working'), spell(7, 9, 'working'), spell(9, null, 'done')];
  expect(stateSince(spells, 8)).toBe(5);
  expect(stateSince(spells, 20)).toBe(9);
  expect(stateSince(spells, 0)).toBeNull();
});

test('the day begins at midnight, or twelve hours ago', () => {
  const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime() / 1000;
  expect(dayBefore(at(25, 15, 20))).toBe(at(25, 0));
  expect(dayBefore(at(25, 9, 20))).toBe(at(24, 21));
  expect(rangeOf([desk('a', { spells: [spell(500, null, 'done')] })], 100, 1000)).toEqual({ from: 500, to: 1000 });
  expect(rangeOf([desk('a')], 300, 1000)).toEqual({ from: 300, to: 1000 });
});

const busy = (): DeskLook => ({ state: 'working', spell: null, items: [], lined: [], need: null });
const rested = (): DeskLook => ({ state: 'done', spell: null, items: [], lined: [], need: null });

test('teams are around those that lead, and helpers alone make no team', () => {
  const lead = desk('lead', { leads: true });
  const own = desk('own', { chief: 'lead', leads: true });
  const deep = desk('deep', { chief: 'own' });
  const other = desk('other', { leads: true, spells: [spell(900, null, 'done')] });
  const theirs = desk('theirs', { chief: 'other' });
  const alone = desk('alone');
  const helper = desk('alone:h', { chief: 'alone', is_helper: true });
  const all = [lead, alone, own, other, theirs, deep, helper];
  const leads = leadsOf(all);
  expect(leads.map(({ id }) => id)).toEqual(['other', 'lead']);
  expect(around(all, lead, leads).map(({ id }) => id)).toEqual(['own', 'deep', 'alone', 'alone:h']);
  // Nobody leads others: whoever has helpers has the place in the middle.
  expect(leadsOf([alone, helper, desk('c')]).map(({ id }) => id)).toEqual(['alone']);
  expect(leadsOf([alone, desk('c')])).toEqual([]);
  expect(around([alone, desk('c')], null, []).map(({ id }) => id)).toEqual(['alone', 'c']);
});

test('whoever sits keeps the place until somebody needs it more', () => {
  const members = Array.from({ length: 9 }, (_, at) => desk(`${at}`, { spells: [spell(at, null, 'working')] }));
  const first = seated([], members.slice(0, 6), rested);
  expect(first).toEqual(['0', '1', '2', '3', '4', '5']);
  // Others that are over do not push anybody away.
  expect(seated(first, members, rested)).toEqual(first);
  // One is at work: it takes the place of the one that has rested longest.
  const look = (id: string) => (one: Desk) => (one.id === id ? busy() : rested());
  const next = seated(first, members, look('7'));
  expect(next).toHaveLength(SEATS);
  expect(next).toContain('7');
  expect(next.filter((id) => first.includes(id))).toEqual(first.filter((id) => id !== '0'));
  expect(next.indexOf('7')).toBe(0);
  // Whoever needs the user comes before all who are at work.
  const waiting = seated(next, members, (one) => (one.id === '8' ? { ...busy(), need: 1 } : busy()));
  expect(waiting).toContain('8');
  expect(waiting.filter((id, at) => id === next[at])).toHaveLength(SEATS - 1);
});

test('one line for each state, and the hours at the place of the user', () => {
  const one = desk('a', { spells: [spell(100, 200, 'working'), spell(200, 300, 'working'), spell(300, null, 'done')] });
  expect(partsOf(one, { from: 150, to: 400 })).toEqual([{ from: 150, to: 300, state: 'working' }, { from: 300, to: 400, state: 'done' }]);
  const start = new Date(2026, 11, 25, 8, 10).getTime() / 1000;
  const ticks = ticksIn({ from: start, to: start + 5 * 3600 }, 640);
  expect(ticks.map(({ at }) => new Date(at * 1000).getMinutes() % 30)).toEqual(ticks.map(() => 0));
  expect(ticks.length).toBeLessThanOrEqual(11);
  // Twelve hours over midnight: only the first says the day, and its neighbour gives it room.
  const night = new Date(2026, 11, 25, 16).getTime() / 1000;
  const says = ticksIn({ from: night, to: night + 12 * 3600 }, 1000).map((tick) => tick.says);
  expect(says.slice(0, 4)).toEqual(['day', null, 'clock', 'clock']);
  // The time that is shown now needs the room of the last two.
  expect(ticks.map((tick) => tick.says !== null)).toEqual(ticks.map((_, at) => at < ticks.length - 2));
  expect(endOf(one)).toBe(300);
  expect(endOf(desk('b'))).toBe(Infinity);
});

test('in the list of events, a line begins where work was handed out and ends where it came back', () => {
  const lead = desk('lead', { spells: [spell(10, null, 'working')] });
  const one = desk('a', { chief: 'lead', spells: [spell(101, 200, 'working'), spell(200, null, 'done')] });
  const track = (more: Partial<DeskEvent>) => tracksOf([lead, one], event(more))[1];
  expect(track({ at: 100, kind: 'handed_out', from: 'lead', to: 'a' })).toEqual({ above: false, below: false, bend: 'out' });
  expect(track({ at: 150 })).toEqual({ above: true, below: true, bend: null });
  expect(track({ at: 300, kind: 'merged', from: 'a' })?.bend).toBe('back');
  expect(track({ at: 50, from: 'lead', to: null })).toEqual({ above: false, below: false, bend: null });
});

test('lines run through the gaps', () => {
  const lead = { x: 300, y: 0, width: 400, height: 100 };
  const left = wire(lead, { x: 24, y: 140, width: 300, height: 90 }, 32, 1000);
  expect(left).toMatch(/^M500 100V/);
  expect(left).toMatch(/V174Q8 184 18 184H24$/);
  // In one column, they run down at the side of the first one.
  expect(wire({ x: 0, y: 0, width: 320, height: 80 }, { x: 26, y: 100, width: 294, height: 90 }, 12, 320)).toBe('M12 80V134Q12 144 22 144H26');
});

test('counts a command in the foreground in the line, and not beside', () => {
  const lined = item('own', { from: 420, beside: false, line: [420, 440] });
  const own = desk('a', { asked: [400], spells: [spell(400, null, 'working')], items: [lined, item('other', { from: 430 })] });
  const names = (at: number) => {
    const look = lookAt(own, [], at);
    return [look.items, look.lined].map((some) => some.map(({ item: one, state }) => `${one.id} ${state}`));
  };
  expect(names(435)).toEqual([['other running'], ['own waiting']]);
  expect(names(450)).toEqual([['other running'], ['own running']]);
});
