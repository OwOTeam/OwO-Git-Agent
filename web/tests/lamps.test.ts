import { beforeEach, describe, expect, it, vi, type Mock } from 'vitest';
import type { Light, ProjectLamp } from '../src/api/follow';
import { byUrgency, LampStore, LINGER, litNow, LOST, newsOf, signOf } from '../src/lib/lamps';

const NOW = 1_800_000_000;
const lamp = (project: string, light: Light = 'works', more: Partial<ProjectLamp> = {}): ProjectLamp => ({
  project,
  light,
  agent: 'claude',
  id: `talk-${project}`,
  doing: { kind: 'thinks' },
  since: NOW - 180,
  others: 0,
  back_at: null,
  ...more,
});

describe('the lamps of the projects', () => {
  let store: LampStore;
  let drawn: Mock<() => void>;
  const lit = () => store.all().map(({ project, light }) => `${project} ${light}`);

  beforeEach(() => {
    store = new LampStore();
    drawn = vi.fn<() => void>();
    store.subscribe(drawn);
  });

  it('do not flicker between two turns of an agent', () => {
    store.hear([lamp('shop')], NOW);
    expect(store.of('shop')!.until).toBeNull();
    // The turn is over. Its lamp stays, but no longer claims that somebody works.
    expect(store.hear([], NOW + 5)).toEqual([]);
    expect(store.of('shop')!.until).toBe(NOW + LINGER);
    // The next turn begins, and nobody has noticed anything.
    expect(store.hear([lamp('shop')], NOW + 10)).toEqual([]);
    expect(store.of('shop')!.until).toBeNull();
    // The end is counted from the last answer in which it worked, not from each one after it.
    for (const later of [15, 20]) store.hear([], NOW + later);
    expect(lit()).toEqual(['shop works']);
    expect(store.hear([], NOW + 10 + LINGER)).toEqual([{ project: 'shop', what: 'ends' }]);
    expect(lit()).toEqual([]);
  });

  it('say at once that somebody waits, and that nobody waits any more', () => {
    store.hear([lamp('shop')], NOW);
    expect(store.hear([lamp('shop', 'waits')], NOW + 5)).toEqual([{ project: 'shop', what: 'asks' }]);
    expect(lit()).toEqual(['shop waits']);
    // It got its answer, goes on, and asks once more: that is news again.
    expect(store.hear([lamp('shop')], NOW + 6)).toEqual([]);
    expect(store.hear([lamp('shop', 'waits')], NOW + 8)).toEqual([{ project: 'shop', what: 'asks' }]);
    store.hear([], NOW + 10);
    expect(lit()).toEqual([]);
    store.hear([lamp('shop', 'limit')], NOW + 15);
    store.hear([], NOW + 20);
    expect(lit()).toEqual([]);
  });

  it('are only drawn again where something has changed', () => {
    const answer = () => [lamp('shop'), lamp('site', 'waits', { doing: { kind: 'asks', text: 'Which size?' } })];
    store.hear(answer(), NOW);
    const [all, shop, site] = [store.all(), store.of('shop'), store.of('site')];
    expect(drawn).toHaveBeenCalledTimes(1);
    store.hear(answer(), NOW + 5);
    expect(drawn).toHaveBeenCalledTimes(1);
    expect(store.all()).toBe(all);
    // The next step in one project leaves the lamp of the other as it is.
    store.hear([lamp('shop', 'works', { doing: { kind: 'reads' } }), answer()[1]!], NOW + 10);
    expect(drawn).toHaveBeenCalledTimes(2);
    expect(store.of('shop')).not.toBe(shop);
    expect(store.of('site')).toBe(site);
    store.hear([], NOW + 15);
    // One that goes out soon does not change with every answer either.
    const resting = store.all();
    store.hear([], NOW + 20);
    expect(store.all()).toBe(resting);
  });

  it('are not read out when the page has just been opened, or was away', () => {
    expect(store.hear([lamp('shop')], NOW)).toEqual([]);
    expect(store.hear([lamp('site')], NOW + LOST + 1)).toEqual([]);
    // What was on an hour ago does not go on for a moment.
    expect(lit()).toEqual(['site works']);
  });

  it('go out when the service is silent for long', () => {
    store.miss(NOW);
    store.hear([lamp('shop')], NOW);
    store.miss(NOW + 5);
    expect(lit()).toEqual(['shop works']);
    store.miss(NOW + LOST - 1);
    expect(lit()).toEqual(['shop works']);
    store.miss(NOW + LOST);
    expect(lit()).toEqual([]);
    expect(store.hear([lamp('shop')], NOW + LOST + 5)).toEqual([]);
  });

  it('stop telling whoever has left', () => {
    store.subscribe(drawn)();
    store.hear([lamp('shop')], NOW);
    expect(drawn).not.toHaveBeenCalled();
  });
});

it('only the beginning, a question and the end are news', () => {
  const at = (...lamps: ProjectLamp[]) => litNow([], lamps, NOW, NOW);
  expect(newsOf(at(), at(lamp('a')))).toEqual([{ project: 'a', what: 'starts' }]);
  // Another step, or one more at work.
  expect(newsOf(at(lamp('a')), at(lamp('a', 'works', { doing: { kind: 'reads' }, others: 2 })))).toEqual([]);
  expect(newsOf(at(), at(lamp('a', 'waits')))).toEqual([{ project: 'a', what: 'asks' }]);
  // It was answered and goes on.
  expect(newsOf(at(lamp('a', 'waits')), at(lamp('a')))).toEqual([]);
  // Whoever has no quota does not work, and never began.
  expect(newsOf(at(lamp('a')), at(lamp('a', 'limit')))).toEqual([{ project: 'a', what: 'ends' }]);
  expect(newsOf(at(), at(lamp('a', 'limit')))).toEqual([]);
  expect(newsOf(at(lamp('a', 'limit')), at())).toEqual([]);
});

it('one sign for many projects shows what is most urgent', () => {
  const lamps = litNow([], [lamp('a', 'limit'), lamp('b'), lamp('c', 'waits'), lamp('d')], NOW, NOW);
  expect(signOf(lamps)).toEqual({ light: 'waits', count: 1 });
  expect(signOf(lamps.filter(({ light }) => light !== 'waits'))).toEqual({ light: 'works', count: 2 });
  expect(signOf(lamps.slice(0, 1))).toEqual({ light: 'limit', count: 1 });
  expect(signOf([])).toBeNull();
  expect(byUrgency(lamps).map(({ project }) => project)).toEqual(['c', 'b', 'd', 'a']);
});
