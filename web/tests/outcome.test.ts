import { expect, test } from 'vitest';
import type { DeskDoing } from '../src/api/desks';
import type { WorkActor, WorkOutcome } from '../src/api/work';
import de from '../src/i18n/de.json';
import en from '../src/i18n/en.json';
import zh from '../src/i18n/zh-CN.json';
import { howOf, type How } from '../src/lib/outcome';
import { outcomeLook } from '../src/parts/results';

const actor = (outcome: WorkOutcome | null, isHelper = false) =>
  ({ agent: 'codex', id: isHelper ? 'helper' : 'a', parent: isHelper ? { actor: 'a', how: 'helper' } : null, outcome }) as WorkActor;

const came = (state: WorkOutcome['state'], doing: DeskDoing, waits = false): WorkOutcome => ({ state, doing, waits });

test('each way in which a turn can end has a word of its own', () => {
  const rows: [WorkOutcome | null, How][] = [
    [null, 'working'],
    [came('your_turn', { kind: 'wants_permission' }), 'permission'],
    [came('your_turn', { kind: 'asks', text: 'A4?' }), 'question'],
    [came('your_turn', { kind: 'shows_plan' }), 'question'],
    [came('halted', { kind: 'asked', text: 'A4?' }), 'question'],
    [came('halted', { kind: 'left', steps: 3 }), 'left'],
    [came('halted', { kind: 'unfinished' }), 'unfinished'],
    [came('halted', { kind: 'stopped' }), 'stopped'],
    [came('done', { kind: 'finished' }), 'done'],
    [came('failed', { kind: 'broke', why: 'limit', what: '' }), 'failed'],
    [came('unclear', { kind: 'cut_off' }), 'unclear'],
    [came('unclear', { kind: 'silent', since: 0 }), 'unclear'],
  ];
  for (const [outcome, how] of rows) expect(howOf(actor(outcome)), JSON.stringify(outcome)).toBe(how);
});

test('the user does not have to answer a helper', () => {
  expect(howOf(actor(came('halted', { kind: 'asked', text: 'A4?' }), true))).toBe('halted');
  expect(howOf(actor(came('halted', { kind: 'left', steps: 1 }), true))).toBe('left');
  expect(howOf(actor(came('halted', { kind: 'shows_plan' }), true))).toBe('halted');
});

test('the service can replace a hook’s result as the record catches up', () => {
  const withStepsLeft = howOf(actor(came('halted', { kind: 'left', steps: 2 }, true)));
  expect(outcomeLook(withStepsLeft, true).tone).toBe('decide');
  expect(howOf(actor(null))).toBe('working');
  const stopped = howOf(actor(came('halted', { kind: 'stopped' })));
  expect(outcomeLook(stopped, false).tone).toBe('over');
});

test('only what the user can still do something about is orange', () => {
  for (const how of ['question', 'left', 'unfinished', 'permission', 'asked_you'] as const) {
    expect(outcomeLook(how, true).tone).toBe('decide');
    expect(outcomeLook(how, false).tone).toBe('over');
    // The picture stays, so the same thing is still seen to be the same.
    expect(outcomeLook(how, false).icon).toBe(outcomeLook(how, true).icon);
  }
  for (const waits of [true, false]) {
    expect(outcomeLook('done', waits).tone).toBe('good');
    expect(outcomeLook('failed', waits).tone).toBe('problem');
    for (const how of ['stopped', 'unclear', 'halted'] as const) expect(outcomeLook(how, waits).tone).toBe('over');
  }
});

test('no language says any more that a conversation is only open', () => {
  for (const words of [de, en, zh] as Record<string, string>[]) {
    expect(Object.keys(words).filter((key) => /^talks\.is_(idle|recent)$/.test(key))).toEqual([]);
    expect(words['desks.maybe_question_hint']?.trim().length).toBeGreaterThan(0);
  }
});
