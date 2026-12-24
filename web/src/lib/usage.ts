import type { Price, Tokens, Usage, UsageSum } from '../api/types';

export const PERIODS = [7, 30, 90, 365] as const;
export type Period = (typeof PERIODS)[number];

const DAY = 24 * 60 * 60 * 1000;
/** More bars than this get too thin to point at. */
const MOST_BARS = 53;

export interface UsageBar {
  from: string;
  to: string;
  cost: number;
  tokens: number;
}

/** Every day of the period, also those without a request. A long one gets several days per bar. */
export function usageBars({ from, to, days }: Pick<Usage, 'from' | 'to' | 'days'>): UsageBar[] {
  const [first, last] = [Date.parse(from), Date.parse(to)];
  const count = Math.round((last - first) / DAY) + 1;
  const size = Math.ceil(count / MOST_BARS);
  const day = (time: number) => new Date(time).toISOString().slice(0, 10);
  const bars = Array.from({ length: Math.ceil(count / size) }, (_, at) => ({
    from: day(first + at * size * DAY),
    to: day(Math.min(last, first + ((at + 1) * size - 1) * DAY)),
    cost: 0,
    tokens: 0,
  }));
  for (const item of days) {
    const bar = bars[Math.floor((Date.parse(item.day) - first) / DAY / size)];
    if (!bar) continue;
    bar.cost += item.cost;
    bar.tokens += item.input + item.output;
  }
  return bars;
}

/** Everything that went to the model and came back. */
export const allTokens = ({ input, cached, cache_write, output }: Tokens) => input + cached + cache_write + output;

/** What can be said about the cost of several requests. */
export function costKind(sum: UsageSum, local = false): 'local' | 'unknown' | 'part' | 'known' {
  if (local) return 'local';
  if (sum.unpriced === 0) return 'known';
  return sum.unpriced === sum.requests ? 'unknown' : 'part';
}

/** Providers write prices in dollars for a million tokens, the service in billionths of a dollar for one. */
const PER_MILLION = 1000;
export const perMillion = (price: number) => price / PER_MILLION;

/** Reads a price as it was typed. `null` if it is none. */
export function readPrice(text: string): number | null {
  const typed = text
    .trim()
    .replace(/^\$|\$$/g, '')
    .trim();
  // A comma is the decimal sign of German.
  if (!/^\d+([.,]\d+)?$/.test(typed)) return null;
  return Math.round(Number(typed.replace(',', '.')) * PER_MILLION);
}

/** A price from the three fields. Without one for cached input, that costs the same as other input. */
export function priceOf(input: string, cached: string, output: string): Price | null {
  const [one, two] = [readPrice(input), readPrice(output)];
  const less = cached.trim() ? readPrice(cached) : one;
  if (one === null || two === null || less === null) return null;
  return { input: one, cached: less, cache_write: one, output: two };
}

/** Lists of providers also contain models for pictures, speech and search. */
const OTHER_WORK = /embed|tts|whisper|dall-e|image|audio|realtime|transcri|moderation|sora|rerank|speech|video/i;
export const canChat = (model: string) => !OTHER_WORK.test(model);
