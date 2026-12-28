import { describe, expect, it } from 'vitest';
import { heatLevel, totalPeriod } from '../src/features/usage/calendarMarks';
import { addDays, calendarDays, daysShown } from '../src/lib/calendar';
import { PERIODS, canChat, costKind, isAllPlan, isPassedOn, paidBy, priceOf, readPrice, runsWhere, timeText } from '../src/lib/usage';

const sum = { requests: 1, input: 10, cached: 0, output: 5, cost: 7, unpriced: 0 };

describe('usage', () => {
  it('tells OpenAI from ChatGPT by who pays', () => {
    const by = (plan: boolean, local: boolean) => paidBy({ plan, local });
    expect([by(false, false), by(true, false), by(false, true)]).toEqual(['key', 'plan', 'own']);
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
    // What is known costs nothing, so "at least" would say nothing.
    expect(costKind({ ...sum, requests: 3, unpriced: 1, cost: 0 })).toBe('unknown');
  });

  it('distinguishes no use, free use, unknown prices and partly priced days', () => {
    const from = '2026-03-01';
    const days = [
      { ...sum, day: '2026-03-02', cost: 0 },
      { ...sum, day: '2026-03-03', cost: 0, unpriced: 1 },
      { ...sum, day: '2026-03-04', requests: 2, unpriced: 1 },
    ];
    const year = { from, to: '2026-03-04', days };
    expect(calendarDays(year, 'cost').map((item) => heatLevel(item, 'cost'))).toEqual([0, 1, 'unknown', 4]);
    expect(calendarDays(year, 'tokens').map((item) => heatLevel(item, 'tokens'))).toEqual([0, 4, 4, 4]);
  });

  it('outlines the same dates that count, including today and partial weeks', () => {
    // Every possible last weekday, across the leap day and the change to summer time.
    for (let at = 0; at < 7; at++) {
      const to = addDays('2024-03-31', at);
      const days = calendarDays({ from: addDays(to, 1 - daysShown(to)), to, days: [] }, 'tokens');
      for (const period of PERIODS) {
        const { includes, edges } = totalPeriod(to, period);
        expect(days.filter((item) => edges(item) !== undefined)).toEqual(days.slice(-period));
        expect(includes(addDays(to, -period))).toBe(false);
        expect(includes(addDays(to, 1 - period))).toBe(true);
        expect(includes(addDays(to, 1))).toBe(false);
        expect(edges(days.at(-period)!)).toMatch(/top.*left/);
        expect(edges(days.at(-1)!)).toMatch(/bottom.*right/);
        if (period >= 30) expect(edges(days[days.length - 17]!)).not.toMatch(/left|right/);
      }
    }
  });

  it('says that a subscription pays only if it pays for everything', () => {
    const model = (paid: 'plan' | 'key' | null) =>
      ({ ...sum, provider: 'codex', model: 'm', local: false, price: null, own_price: false, paid, time: null, timed: 0, speed: null }) as const;
    expect(isAllPlan([model('plan'), model('plan')])).toBe(true);
    expect(isAllPlan([model('plan'), model(null)])).toBe(false);
    expect(isAllPlan([model('key')])).toBe(false);
    expect(isAllPlan([])).toBe(false);
  });

  it('writes how long something took', () => {
    const texts = [400, 9940, 12_300, 59_700, 125_000, 3_599_800, 11_100_000].map((time) => timeText(time, 'en'));
    expect(texts).toEqual(['0.4 sec', '9.9 sec', '12 sec', '1 min', '2 min 5 sec', '1 hr', '3 hr 5 min']);
    expect(timeText(125_000, 'zh-CN')).toBe('2分钟 5秒');
  });

  it('offers only models that can answer', () => {
    const names = ['gpt-6-sol', 'text-embedding-3-large', 'gpt-4o-mini-tts', 'whisper-1', 'deepseek-flash', 'qwen3:8b'];
    expect(names.filter(canChat)).toEqual(['gpt-6-sol', 'deepseek-flash', 'qwen3:8b']);
  });

  it('knows the models that Ollama passes on, like the service', () => {
    expect(['gemma4:cloud', 'gpt-oss:120b-cloud', ' GLM:Cloud ', 'gemma4', 'cloud:7b', 'icloud', ''].filter(isPassedOn)).toEqual(['gemma4:cloud', 'gpt-oss:120b-cloud', ' GLM:Cloud ']);
  });

  it('says where a provider runs', () => {
    const place = (local: boolean, this_computer: boolean) => runsWhere({ local, this_computer });
    expect([place(true, true), place(true, false), place(false, false)]).toEqual(['models.local', 'models.network', 'models.cloud']);
    // With a model that its server passes on.
    expect(runsWhere({ local: true, this_computer: true }, 'gemma4:cloud')).toBe('models.cloud');
  });
});
