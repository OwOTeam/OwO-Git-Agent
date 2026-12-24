import { describe, expect, it } from 'vitest';
import { inUnits, readUnits, remainder, share, tier } from '../src/lib/quota';

describe('credit', () => {
  it('reads amounts as people write them', () => {
    expect(['20', ' 12,5 ', '¥50', '$0.01', '7 €'].map(readUnits)).toEqual([20e9, 12.5e9, 50e9, 0.01e9, 7e9]);
    expect(readUnits('  ')).toBeNull();
    expect(['ten', '-1', '1.2.3', '1e9', '1234567890'].map(readUnits)).toEqual(Array(5).fill(undefined));
  });

  it('writes them the way they can be read again', () => {
    for (const language of ['en', 'de', 'zh-CN']) expect(readUnits(inUnits(1234.5e9, language))).toBe(1234.5e9);
    expect(remainder(50e9)).toBe(10e9);
  });

  it('turns yellow at the half and red below a fifth', () => {
    expect([100, 51, 50, 20, 19, 0].map(tier)).toEqual(['much', 'much', 'half', 'half', 'little', 'little']);
  });

  it('never fills the bar beyond its ends', () => {
    expect([share(5, 10), share(20, 10), share(-3, 10), share(null, 10), share(5, null)]).toEqual([50, 100, 0, 0, 0]);
  });
});
