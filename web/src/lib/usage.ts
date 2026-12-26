import type { ModelUsage, Price, Tokens, UsageSum } from '../api/types';

export const PERIODS = [7, 30, 90, 365] as const;
export type Period = (typeof PERIODS)[number];

/** Everything that went to the model and came back. */
export const allTokens = ({ input, cached, cache_write, output }: Tokens) => input + cached + cache_write + output;

/** What can be said about the cost of several requests. */
export function costKind(sum: Pick<UsageSum, 'requests' | 'cost' | 'unpriced'>, local = false): 'local' | 'unknown' | 'part' | 'known' {
  if (local) return 'local';
  if (sum.unpriced === 0) return 'known';
  // "At least nothing" says nothing.
  return sum.unpriced === sum.requests || !sum.cost ? 'unknown' : 'part';
}

/** The subscriptions pay for all of it, so there is no number to show. */
export const isAllPlan = (models: readonly ModelUsage[]) => models.length > 0 && models.every(({ paid }) => paid === 'plan');

/** `2.4 s`, `1 min 20 s` or `3 h 5 min`: the two largest units, as the language writes them. */
export function timeText(milliseconds: number, language: string): string {
  const unit = (value: number, name: string, digits = 0) =>
    new Intl.NumberFormat(language, { style: 'unit', unit: name, unitDisplay: 'short', maximumFractionDigits: digits }).format(value);
  const seconds = milliseconds / 1000;
  if (seconds < 59.5) return unit(seconds, 'second', seconds < 9.95 ? 1 : 0);
  const whole = Math.round(seconds);
  const [large, small, size] = whole < 3600 ? (['minute', 'second', 60] as const) : (['hour', 'minute', 3600] as const);
  const rest = Math.floor((whole % size) / (size / 60));
  return [unit(Math.floor(whole / size), large), rest > 0 && unit(rest, small)].filter(Boolean).join(' ');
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

/** Ollama runs these on its own servers. The service decides by the same rule (`is_passed_on`). */
export const isPassedOn = (model: string) => /[:-]cloud$/i.test(model.trim());

/** Who pays: a plan the user has signed in with, a key that is billed by use, or nobody, because it runs on the user's own machines. */
export const paidBy = ({ plan, local }: { plan: boolean; local: boolean }) => (plan ? 'plan' : local ? 'own' : 'key');

/** Where a provider runs, with a certain model. The own network is not a cloud, but not this computer either. */
export const runsWhere = ({ local, this_computer }: { local: boolean; this_computer: boolean }, model = '') =>
  !local || isPassedOn(model) ? 'models.cloud' : this_computer ? 'models.local' : 'models.network';
