import { describe, expect, it } from 'vitest';
import { withRules } from '../src/lib/rules';

describe('withRules', () => {
  it('adds rules at the end, each of them once', () => {
    expect(withRules('', ['a/', 'b/', 'a/'])).toBe('a/\nb/\n');
    expect(withRules('a/', ['a/', '*.log'])).toBe('a/\n*.log\n');
    expect(withRules('a/\r\n', ['a/'])).toBe('a/\r\n');
  });
});
