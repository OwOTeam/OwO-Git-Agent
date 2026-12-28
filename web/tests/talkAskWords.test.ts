import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import type { Language } from '../src/api/types';
import { LanguageProvider, useI18n } from '../src/i18n';
import { estimatedTalkTokens } from '../src/lib/talkAskWords';

function estimate(language: Language, tokens: number | null) {
  function Label() {
    return estimatedTalkTokens(tokens, useI18n());
  }
  return renderToStaticMarkup(createElement(LanguageProvider, { language, children: createElement(Label) }));
}

it.each([
  ['en', '470K tokens'],
  ['de', '470.000 Tokens'],
  ['zh-CN', '47 万 token'],
] as const)('uses the existing localized numbers for %s estimates', (language, text) => {
  expect(estimate(language, 470_000)).toBe(text);
});

it('distinguishes an unknown length from a measured number and keeps the singular', () => {
  expect(estimate('en', null)).toBe('');
  expect(estimate('en', 0)).toBe('0 tokens');
  expect(estimate('en', 1)).toBe('1 token');
  expect(estimate('zh-CN', 12_500)).toBe('1.3 万 token');
});
