import { describe, expect, it } from 'vitest';
import type { QueueEntry } from '../src/api/queue';
import { countQueue, hasStarted } from '../src/logic/queue';

const entry = (more: Partial<QueueEntry>) => ({ id: 1, state: 'waiting', ran: null, ...more }) as QueueEntry;

describe('the line of heavy work', () => {
  it('counts what has begun, also while it is being ended', () => {
    const entries = [
      entry({ state: 'running', ran: 3 }),
      entry({ state: 'gave_way', ran: 8000 }),
      entry({ state: 'ending', ran: 5 }),
      // Cancelled before its turn, so no work gets lost.
      entry({ state: 'ending' }),
      entry({ state: 'lacks_space' }),
      entry({}),
    ];
    expect(entries.map(hasStarted)).toEqual([true, true, true, false, false, false]);
    expect(countQueue({ paused: false, places: 1, entries })).toEqual({ paused: false, running: 3, waiting: 3 });
  });
});
