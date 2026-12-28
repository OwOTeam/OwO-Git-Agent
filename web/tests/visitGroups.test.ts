import { describe, expect, it } from 'vitest';
import type { Visit } from '../src/api/visits';
import { visitGroups } from '../src/lib/visitGroups';

const at = (hour: number, minute = 0) => new Date(2026, 11, 28, hour, minute).toISOString();
const now = new Date(at(15));
const visit = (id: number, extra: Partial<Visit> = {}): Visit => ({
  id, connection: String(id), name: 'Codex', tool: 'quotas', project: null, elsewhere: null,
  operation: null, ended: null, why: null, refused: null, count: 1, failed: 0,
  first: at(1, id), last: at(1, id), now: false, ...extra,
});

describe('the recent activity of outside agents (FR-110)', () => {
  it('joins consecutive actions by name across connections and other agents, without changing the source', () => {
    const visits = [
      visit(5, { count: 7, failed: 1 }),
      visit(4, { name: 'Claude Code' }),
      visit(3, { count: 5, first: at(0, 40), failed: 2 }),
      visit(2, { tool: 'board', project: 'shop' }),
      visit(1, { name: 'Claude Code' }),
      visit(0),
    ];
    const groups = visitGroups(visits, now);
    expect(groups).toHaveLength(2);
    expect(groups[0]).toMatchObject({
      today: 14, minimum: false, last: visits[0],
      steps: [
        { tool: 'quotas', count: 12, failed: 3, last: at(1, 5), first: at(0, 40) },
        { tool: 'board', count: 1 },
        { tool: 'quotas', count: 1 },
      ],
    });
    expect(groups[1]).toMatchObject({ today: 2, steps: [{ count: 2 }] });
    expect(visits[0]).toMatchObject({ count: 7, failed: 1, first: at(1, 5) });
  });

  it('keeps the most recent action and puts active agents first, newest within each group', () => {
    const groups = visitGroups([
      visit(4), visit(3, { name: 'second' }), visit(2, { name: 'third', now: true }),
      visit(1, { name: 'second', now: true, tool: 'board' }), visit(0, { name: 'fourth' }),
    ], now);
    expect(groups.map(({ last, active }) => [last.id, active])).toEqual([[3, true], [2, true], [4, false], [0, false]]);
  });

  it('separates unnamed connections, projects, folders, permissions, operations and outcomes', () => {
    const request = visit(5, { tool: 'request_git', project: 'shop', operation: 'commit', ended: 'failed' });
    const groups = visitGroups([
      visit(9, { name: null }), visit(8, { name: null }),
      visit(7, { tool: 'board', project: 'store' }), visit(6, { tool: 'board', project: 'shop' }),
      request, { ...request, id: 4, why: 'gone' }, { ...request, id: 3, ended: 'refused' },
      { ...request, id: 2, ended: 'refused', operation: 'push' },
      visit(1, { elsewhere: { folder: 'a', place: 'not_listed' } }),
      visit(0, { elsewhere: { folder: 'b', place: 'not_listed' } }),
    ], now);
    expect(groups.map(({ steps }) => steps.length)).toEqual([1, 1, 8]);
    expect(visitGroups([visit(1, { refused: 'agents_paused' }), visit(0)], now)[0]?.steps).toHaveLength(2);
  });

  it('counts from local midnight before joining activity and shows a lower bound for incomplete history', () => {
    const yesterday = visit(0, { first: at(-2), last: at(-1), count: 12 });
    expect(visitGroups([yesterday], now)[0]).toMatchObject({ today: 0, minimum: false });
    expect(visitGroups([visit(1, { first: at(0), count: 4 }), yesterday], now)[0])
      .toMatchObject({ today: 4, minimum: false, steps: [{ count: 16 }] });
    expect(visitGroups([visit(0, { first: at(-1), count: 6 })], now)[0]).toMatchObject({ today: 1, minimum: true });
    const full = Array.from({ length: 200 }, (_, index) => visit(200 - index));
    expect(visitGroups(full, now)[0]).toMatchObject({ today: 200, minimum: true });
    expect(visitGroups([], now)).toEqual([]);
  });
});
