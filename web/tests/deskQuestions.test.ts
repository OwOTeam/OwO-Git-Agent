import { expect, test } from 'vitest';
import type { Desk, DeskNeed, DeskSpell } from '../src/api/desks';
import { questionOf, teamsOf } from '../src/features/desks/questions';

const lead = { id: 'lead' } as Desk;
const member = { id: 'member', chief: 'lead' } as Desk;

test('only the same question still listed by the engine is confirmed', () => {
  const need = { who: 'member', from: 30, why: 'question' } as DeskNeed;
  const spell = { from: 30, doing: { kind: 'asked' } } as DeskSpell;
  expect(questionOf(member, spell, [need])).toBe('confirmed');
  expect(questionOf(member, spell, [])).toBe('unconfirmed');
  expect(questionOf(member, spell, [{ ...need, from: 20 }, { ...need, who: 'other' }])).toBe('unconfirmed');
  expect(questionOf({ ...member, is_helper: true }, spell, [need])).toBeNull();
  expect(questionOf(member, null, [need])).toBeNull();
});

test('the team includes its lead and indirect members, leaving independent desks alone', () => {
  const desks = [lead, member, { id: 'other' } as Desk, { id: 'child', chief: 'member' } as Desk];
  const teams = teamsOf(desks, [lead]);
  for (const id of ['lead', 'member', 'child']) expect(teams.get(id)).toBe(lead);
  expect(teams.has('other')).toBe(false);
});
