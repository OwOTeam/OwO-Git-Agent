import { describe, expect, it } from 'vitest';
import { momentText } from '../src/lib/moment';
import { UnderWay } from '../src/lib/underWay';

const at = (day: number, hour: number) => new Date(2026, 11, day, hour, 40).getTime() / 1000;

describe('a moment', () => {
  it('names the day if it was not today', () => {
    const say = (day: number, language = 'zh-CN') => momentText(at(day, 22), at(25, 23), language);
    expect(say(25)).toBe('22:40');
    expect(say(24)).toBe('昨天 22:40');
    expect(say(24, 'de')).toBe('gestern 22:40');
    expect(say(22)).toContain('22日');
    expect(say(22, 'de')).toMatch(/22\. Dez.*22:40/);
  });
});

describe('a request under way', () => {
  it('is not sent again by the clock before it is answered', () => {
    const under = new UnderWay();
    const [first, second] = [under.begin('a', 0), under.begin('a', 10)];
    first();
    expect(under.has('a', 20)).toBe(true);
    second();
    expect(under.has('a', 20)).toBe(false);
  });

  it('counts only for the same thing, and not for ever', () => {
    const under = new UnderWay();
    const old = under.begin('a', 0);
    under.begin('b', 0);
    old();
    expect([under.has('a', 1), under.has('b', 1), under.has('b', 61_000)]).toEqual([false, true, false]);
  });
});
