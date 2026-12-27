import { expect, it } from 'vitest';
import type { Language, Plan, PlanWindow } from '../src/api/types';
import { translate, type Translate } from '../src/i18n';
import type { Lit } from '../src/lib/lamps';
import { trayEntries, TrayLinks } from '../src/logic/tray';

const projects = [{ id: 'a', name: 'shop' }, { id: 'b', name: 'notes' }];
const lamp = (more: Partial<Lit> = {}): Lit => ({
  project: 'a', id: 'worker', agent: 'claude', light: 'works', since: 20,
  doing: { kind: 'thinks' }, until: null, others: 0, back_at: null, ...more,
});
const ask = (text: string, since = 10) => lamp({ id: String(since), since, light: 'waits', doing: { kind: 'asked', text } });
const limit = (minutes: number, left: number, mood = 'enough', scope: string | null = null) =>
  ({ minutes, left, scope, level: 'ok', pace: { mood, resets_at: null } }) as PlanWindow;
const plan = (...windows: PlanWindow[]) => ({ name: 'Codex', windows, watched: true }) as Plan;
function menu(lamps: Lit[], plans: Plan[] = [], language: Language = 'en', names = projects) {
  const t: Translate = (key, values) => translate(language, key, values);
  return trayEntries(t, names, lamps, plans, (doing) => t(`desks.does_${doing.kind}`), 100);
}

it('omits empty groups, removed projects, fading lights and exhausted desks', () => {
  expect(menu([])).toEqual([]);
  expect(menu([lamp({ until: 105 }), lamp({ light: 'limit' }), lamp({ project: 'gone' })], [plan()])).toEqual([]);
  expect(menu([lamp()]).map((row) => row.label)).toEqual(['In progress', 'shop: Claude Code · Thinking']);
});

it('shows simultaneous questions and work, longest first, with both overflow links to the busiest room', () => {
  const waits = Array.from({ length: 8 }, (_, i) => ask(`Q${i}?`, 8 - i));
  const jobs = Array.from({ length: 10 }, (_, i) => lamp({ id: `job${i}`, since: 20 + i }));
  const rows = menu([lamp({ project: 'b', since: 10 }), { ...waits[0]!, also: [...waits.slice(1), ...jobs] }]);
  expect(rows.slice(0, 6).map(({ label }) => label)).toEqual(['Waiting for your reply', 'shop: Q7?', 'shop: Q6?', 'shop: Q5?', 'shop: Q4?', 'shop: Q3?']);
  expect(rows[1]!.target).toEqual({ project: 'a', desk: '1' });
  expect(rows[6]).toEqual({ label: '3 more', target: { project: 'a' } });
  expect(rows[7]).toEqual({ label: 'In progress', target: null });
  expect(rows[8]!.target).toEqual({ project: 'b' });
  expect(rows).toHaveLength(17);
  expect(rows.at(-1)).toEqual(rows[6]);
});

it('keeps only a short first sentence, even with embedded controls, RTL and emoji', () => {
  const names = [{ id: 'a', name: 'متجر\n&\u202e ' + 'x'.repeat(100) }];
  const rows = menu([ask('One? Private.'), ask('Two\nPrivate', 11), ask('三。Private', 12), ask('😀'.repeat(44), 13)], [], 'en', names);
  expect(rows[1]!.label).toMatch(/^\u200eمتجر & x+…\u200e: One\?$/);
  expect(rows.at(-1)!.label).toContain('😀'.repeat(39) + '…');
  expect(JSON.stringify(rows)).not.toMatch(/Private|\u202e|\ufffd/);
  expect(menu([lamp({ doing: { kind: 'asked_you', about: { kind: 'asks', text: 'Now! Private' } } })])[1]!.label).toBe('shop: Now!');
});

it.each([
  ['zh-CN', '等你回答', '正在工作', '额度', 'Codex：5 小时还剩 72%，每周还剩 92%（偏紧）'],
  ['en', 'Waiting for your reply', 'In progress', 'Quota', 'Codex: 5 hours: 72% left, Week: 92% left (running low)'],
  ['de', 'Warten auf deine Antwort', 'In Arbeit', 'Kontingente', 'Codex: 5 Stunden: noch 72 %, Woche: noch 92 % (knapp)'],
] as const)('uses the labels and forecast in %s, never a percentage threshold of its own', (language, waits, works, quota, left) => {
  const rows = menu([lamp(), ask('OK?')], [plan(limit(10080, 92, 'short'), limit(300, 72))], language);
  expect(rows.filter(({ target }) => !target).map(({ label }) => label)).toEqual([waits, works, quota]);
  expect(rows.at(-1)).toEqual({ label: left, target: 'usage' });
});

it('distinguishes model groups and uses the reported level or pace', () => {
  const rows = menu([], [plan({ ...limit(300, 12), level: 'low' }, limit(300, 2, 'unclear', 'one'), limit(300, 76, 'tight', 'two'))]);
  expect(rows.map(({ label }) => label)).toEqual([
    'Quota', 'Codex: 5 hours: 12% left (running low)', 'Codex · one: 5 hours: 2% left', 'Codex · two: 5 hours: 76% left (running low)',
  ]);
});

it('passes only labels and stable ids, and ignores a late click instead of opening the next person', () => {
  const links = new TrayLinks();
  const first = menu([ask('OK?')]);
  const rows = links.update(first);
  expect(links.update(first)).toEqual(rows);
  const id = rows[1]!.id!;
  expect(rows[1]).toEqual({ label: 'shop: OK?', id: expect.any(Number) });
  expect(links.get(id)).toEqual({ project: 'a', desk: '10' });
  expect(links.update(menu([ask('OK?', 11)]))[1]!.id).not.toBe(id);
  expect(links.get(id)).toBeUndefined();
});
