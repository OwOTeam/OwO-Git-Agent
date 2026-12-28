import type { useI18n } from '../i18n';

type Words = Pick<ReturnType<typeof useI18n>, 'language' | 'compact' | 't'>;

/** The size of the conversation before the answer, in the user's language. */
export function estimatedTalkTokens(tokens: number | null, { t, language, compact }: Words) {
  if (tokens == null) return null;
  const amount = compact(tokens);
  const number = language === 'zh-CN' ? amount.replace(/([万亿])$/, ' $1') : amount;
  return t('usage.tokens', { count: tokens, number });
}
