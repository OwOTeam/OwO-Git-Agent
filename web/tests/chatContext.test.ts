import { expect, test } from 'vitest';
import { contextLine, contextTone, readContextLimit } from '../src/lib/chatContext';

test('the warning and problem colors start at exactly 80% and 95%', () => {
  expect(contextTone(79_999, 100_000)).toBeNull();
  expect(contextTone(80_000, 100_000)).toBe('warning');
  expect(contextTone(94_999, 100_000)).toBe('warning');
  expect(contextTone(95_000, 100_000)).toBe('problem');
  expect(contextTone(100_001, 100_000)).toBe('problem');
  expect(contextTone(100_001, null)).toBeNull();
});

test('the limit field accepts positive whole numbers that fit the service', () => {
  expect(readContextLimit(' 32000 ')).toBe(32_000);
  expect(readContextLimit('4294967295')).toBe(4_294_967_295);
  for (const invalid of ['', '0', '-1', '1e6', '1.23', '4294967296']) expect(readContextLimit(invalid)).toBeNull();
});

test('the count is kept when the limit is missing or changes', () => {
  const words = {
    language: 'zh-CN' as const,
    compact: (value: number) => new Intl.NumberFormat('zh-CN', { notation: 'compact' }).format(value),
    percent: (part: number, all: number) => new Intl.NumberFormat('zh-CN', { style: 'percent' }).format(part / all),
  };
  expect(contextLine(32_000, null, words)).toBe('3.2 万');
  expect(contextLine(32_000, 200_000, words)).toBe('3.2 万 · 16%');
  expect(contextLine(32_000, 100_000, words, true)).toBe('3.2 万 / 10 万 · 32%');
});
