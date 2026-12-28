import { expect, test, vi } from 'vitest';
import type { Card } from '../src/api/types';
import { agentIssue, forTask, resumeDraft, sentDraft } from '../src/logic/tasks';

// The real handover imports the application shell, which needs a browser.
vi.mock('../src/logic/handover', () => ({}));

const first = { text: 'my words', card: { id: 'a', numbering: 1 } as Card };
const second = { text: 'other words', card: { id: 'b' } as Card };

test('coming back keeps my words and uses the fresh card for the request', () => {
  const fresh = { prefilled: true, text: 'prefill', card: { ...first.card, numbering: 2 } };
  expect(resumeDraft([{ ...first, prefilled: true }], fresh)).toEqual([fresh]);
  const again = resumeDraft(resumeDraft([first], second), fresh);
  expect(again).toEqual([{ ...first, card: fresh.card }, second]);
  expect(resumeDraft(resumeDraft(again, { ...second, text: 'prefill', prefilled: true }), fresh)).toEqual(again);
  expect(sentDraft(again, again[0]!)).toEqual([{ text: '', card: null }, second]);
  expect(sentDraft([first], first)).toEqual([]);
  expect(sentDraft([second, first], first)).toEqual([second]);
  const edited = { ...first, text: '' };
  expect(sentDraft([edited], first)).toEqual([edited]);
  expect(resumeDraft([edited], fresh)[0]?.text).toBe('');
});

test('a unique line can move, but another file or an ambiguous line cannot inherit a draft', () => {
  const line = { path: 'TODO.md', text: 'print', file: 'old', alone: true };
  const old = { ...first, card: { ...first.card, line } as Card };
  const next = (changes: Partial<typeof line>, id = 'a') => resumeDraft([old], {
    text: 'prefill', card: { id, line: { ...line, file: 'new', ...changes } } as Card,
  })[0]?.text;
  expect(next({}, 'b')).toBe(first.text);
  expect(next({ alone: false })).toBe('prefill');
  expect(next({ path: 'other' })).toBe('prefill');
  expect(next({ text: 'another' })).toBe('prefill');
});

test('choosing a plan withdraws both permissions even after changing back', () => {
  const plan = forTask({ agent: 'codex', permission: 'plan', push: true, tree: true });
  expect(plan).toMatchObject({ push: false, tree: false });
  expect(forTask({ ...plan, permission: 'manual' })).toMatchObject({ push: false, tree: false });
});

test('block an unavailable agent, without treating an unread account or gateway as signed out', () => {
  const agent = { installed: true, checked_at: '2026-12-27T23:10:00Z', signed_in: false, gateway: false, error: null };
  expect(agentIssue({ ...agent, installed: false })).toBe('plan.missing_text');
  expect(agentIssue(agent)).toBe('plan.signed_out');
  expect(agentIssue({ ...agent, checked_at: null })).toBeNull();
  expect(agentIssue({ ...agent, signed_in: true })).toBeNull();
  expect(agentIssue({ ...agent, gateway: true })).toBeNull();
  expect(agentIssue({ ...agent, error: 'agent_failed' })).toBeNull();
});
