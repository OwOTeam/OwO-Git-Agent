import { describe, expect, it } from 'vitest';
import { canChat, costKind, priceOf, readPrice, usageBars } from '../src/lib/usage';

const sum = { requests: 1, input: 10, cached: 0, output: 5, cost: 7, unpriced: 0 };

describe('usage', () => {
  it('shows days without a request as well', () => {
    const days = [
      { ...sum, day: '2026-12-22' },
      { ...sum, day: '2026-12-24' },
    ];
    const bars = usageBars({ from: '2026-12-18', to: '2026-12-24', days });
    expect(bars).toHaveLength(7);
    expect(bars.map((bar) => bar.cost)).toEqual([0, 0, 0, 0, 7, 0, 7]);
    expect(bars[6]).toEqual({ from: '2026-12-24', to: '2026-12-24', cost: 7, tokens: 15 });
  });

  it('puts several days into one bar when there are many, and loses none', () => {
    const days = Array.from({ length: 365 }, (_, at) => ({
      ...sum,
      day: new Date(Date.UTC(2026, 0, 1 + at)).toISOString().slice(0, 10),
    }));
    const bars = usageBars({ from: '2026-01-01', to: '2026-12-31', days });
    expect(bars.length).toBeLessThanOrEqual(53);
    expect(bars.reduce((all, bar) => all + bar.cost, 0)).toBe(365 * 7);
    expect(bars.at(-1)!.to).toBe('2026-12-31');
  });

  it('reads prices as people write them', () => {
    expect([' 2 ', '0.15', '0,15', '$1.5', '0'].map(readPrice)).toEqual([2000, 150, 150, 1500, 0]);
    expect(['', 'two', '-1', '1.2.3', '1e9'].map(readPrice)).toEqual([null, null, null, null, null]);
    expect(priceOf('2', '', '10')).toEqual({ input: 2000, cached: 2000, cache_write: 2000, output: 10_000 });
    expect(priceOf('2', 'x', '10')).toBeNull();
  });

  it('never calls an unknown cost free', () => {
    expect(costKind(sum)).toBe('known');
    expect(costKind({ ...sum, unpriced: 1 })).toBe('unknown');
    expect(costKind({ ...sum, requests: 3, unpriced: 1 })).toBe('part');
    expect(costKind(sum, true)).toBe('local');
  });

  it('offers only models that can answer', () => {
    const names = ['gpt-6-sol', 'text-embedding-3-large', 'gpt-4o-mini-tts', 'whisper-1', 'deepseek-flash', 'qwen3:8b'];
    expect(names.filter(canChat)).toEqual(['gpt-6-sol', 'deepseek-flash', 'qwen3:8b']);
  });
});
