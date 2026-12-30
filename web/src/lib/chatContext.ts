import type { useI18n } from '../i18n';

const MAX_LIMIT = 4_294_967_295;

/** A limit is a whole, positive count, in the range understood by the service. */
export function readContextLimit(text: string): number | null {
  const typed = text.trim();
  if (!/^\d+$/.test(typed)) return null;
  const limit = Number(typed);
  return limit > 0 && limit <= MAX_LIMIT ? limit : null;
}

export function contextTone(total: number, limit: number | null) {
  if (!limit) return null;
  const scaled = total * 100;
  if (scaled >= limit * 95) return 'problem';
  return scaled >= limit * 80 ? 'warning' : null;
}

type Words = Pick<ReturnType<typeof useI18n>, 'language' | 'compact' | 'percent'>;

export function contextAmount(value: number, { compact, language }: Pick<Words, 'compact' | 'language'>) {
  const amount = compact(value);
  return language === 'zh-CN' ? amount.replace(/([万亿])$/, ' $1') : amount;
}

export function contextLine(total: number, limit: number | null, words: Words, details = false) {
  const used = contextAmount(total, words);
  if (!limit) return used;
  return [details ? `${used} / ${contextAmount(limit, words)}` : used, words.percent(total, limit)].join(' · ');
}
