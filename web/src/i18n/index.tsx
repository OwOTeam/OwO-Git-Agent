import { createContext, useContext, useEffect, useMemo, type ReactNode } from 'react';
import type { ApiError } from '../api/client';
import type { Language } from '../api/types';
import de from './de.json';
import en from './en.json';
import zh from './zh-CN.json';

const TEXTS: Record<Language, Record<string, string>> = { en, 'zh-CN': zh, de };

export const LANGUAGES: { id: Language; name: string }[] = [
  { id: 'en', name: 'English' },
  { id: 'zh-CN', name: '简体中文' },
  { id: 'de', name: 'Deutsch' },
];

export type Values = Record<string, string | number>;
export type Translate = (key: string, values?: Values) => string;

export function browserLanguage(preferred: readonly string[] = navigator.languages): Language {
  for (const tag of preferred) {
    if (tag.startsWith('zh')) return 'zh-CN';
    if (tag.startsWith('de')) return 'de';
    if (tag.startsWith('en')) return 'en';
  }
  return 'en';
}

/**
 * Falls back to English and then to the key itself, so that a gap is visible.
 * With `count`, `key_one` is used where the language has a singular.
 */
export function translate(language: Language, key: string, values: Values = {}): string {
  const find = (name: string) => TEXTS[language][name] ?? TEXTS.en[name];
  const one =
    typeof values.count === 'number' && new Intl.PluralRules(language).select(values.count) === 'one';
  const text = (one ? find(`${key}_one`) : undefined) ?? find(key) ?? key;
  return text.replace(/\{\{(\w+)\}\}/g, (match, name: string) => String(values[name] ?? match));
}

interface Localization {
  language: Language;
  t: Translate;
  /** Headline and hint for an error. */
  explain: (error: ApiError) => string;
  ago: (time: string | number) => string;
  dateTime: (time: string | number) => string;
  /** A day written as `2026-12-21`, the same day everywhere. */
  day: (day: string) => string;
  /** With the day of the week. */
  fullDay: (day: string) => string;
  /** `Dec` and `Mon` of such a day. */
  month: (day: string) => string;
  /** `December 2026`, from `2026-12`. */
  yearMonth: (month: string) => string;
  weekday: (day: string) => string;
  number: (value: number) => string;
  /** `12.4 kB` */
  size: (bytes: number) => string;
  /** `1 hr 12 min` or `40 sec`: no more than the two units that matter. */
  span: (seconds: number) => string;
  /** `12 %`, or `<0.1 %` for what is hardly anything. */
  percent: (part: number, all: number) => string;
  /** `1.2M`, where the exact number says no more. */
  compact: (value: number) => string;
  /** An amount in billionths of a dollar, or of another currency. */
  money: (amount: number, currency?: string) => string;
  /** A price in dollars, with all of its digits. */
  dollars: (value: number) => string;
}

const Context = createContext<Localization | null>(null);

export function LanguageProvider({ language, children }: { language: Language; children: ReactNode }) {
  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);
  const value = useMemo<Localization>(() => {
    const t: Translate = (key, values) => translate(language, key, values);
    const absolute = new Intl.DateTimeFormat(language, { dateStyle: 'medium', timeStyle: 'short' });
    const inUtc = (options: Intl.DateTimeFormatOptions) => {
      const format = new Intl.DateTimeFormat(language, { ...options, timeZone: 'UTC' });
      return (day: string) => format.format(new Date(day));
    };
    const plain = new Intl.NumberFormat(language);
    const short = new Intl.NumberFormat(language, { notation: 'compact', maximumFractionDigits: 1 });
    const inDollars = (value: number, digits: Intl.NumberFormatOptions, currency = 'USD') =>
      new Intl.NumberFormat(language, {
        style: 'currency',
        currency,
        currencyDisplay: 'narrowSymbol',
        ...digits,
      }).format(value);
    const relative = new Intl.RelativeTimeFormat(language, { numeric: 'auto' });
    return {
      language,
      t,
      explain: (error) => {
        if (error.code === 'tree_locked' && error.detail?.includes('git worktree unlock ')) {
          return t('task.locked_elsewhere');
        }
        const key = `error.${error.code}`;
        const text = t(key, { detail: error.detail });
        return text === key ? t('error.unexpected') : text;
      },
      ago: (time) => {
        const seconds = (new Date(time).getTime() - Date.now()) / 1000;
        const steps: [Intl.RelativeTimeFormatUnit, number][] = [
          ['year', 31_536_000],
          ['month', 2_592_000],
          ['day', 86_400],
          ['hour', 3_600],
          ['minute', 60],
        ];
        for (const [unit, size] of steps) {
          if (Math.abs(seconds) >= size) return relative.format(Math.trunc(seconds / size), unit);
        }
        return t('common.now');
      },
      dateTime: (time) => absolute.format(new Date(time)),
      day: inUtc({ dateStyle: 'medium' }),
      fullDay: inUtc({ dateStyle: 'full' }),
      month: inUtc({ month: 'short' }),
      yearMonth: inUtc({ year: 'numeric', month: 'long' }),
      weekday: inUtc({ weekday: 'short' }),
      number: (value) => plain.format(value),
      compact: (value) => short.format(value),
      percent: (part, all) => {
        const share = all ? part / all : 0;
        const format = (value: number) =>
          new Intl.NumberFormat(language, { style: 'percent', maximumFractionDigits: value < 0.1 ? 1 : 0 }).format(value);
        return share > 0 && share < 0.001 ? `<${format(0.001)}` : format(share);
      },
      dollars: (value) =>
        inDollars(value, { maximumFractionDigits: 3, minimumFractionDigits: Number.isInteger(value) ? 0 : 2 }),
      money: (amount, currency) => {
        const value = amount / 1e9;
        // A single question costs a fraction of a cent. That is not nothing.
        const small = value > 0 && value < 0.1;
        return inDollars(value, small ? { maximumSignificantDigits: 2 } : { maximumFractionDigits: 2 }, currency);
      },
      span: (seconds) => {
        const units = [
          ['hour', Math.floor(seconds / 3600)],
          ['minute', Math.floor(seconds / 60) % 60],
          ['second', Math.floor(seconds) % 60],
        ] as const;
        const first = Math.max(0, units.findIndex(([, value]) => value > 0));
        const shown = seconds < 1 ? units.slice(2) : units.slice(first, first + 2).filter(([, value]) => value > 0);
        const write = ([unit, value]: (typeof units)[number]) =>
          new Intl.NumberFormat(language, { style: 'unit', unit, unitDisplay: 'short' }).format(value);
        return shown.map(write).join(' ');
      },
      size: (bytes) => {
        const steps = ['byte', 'kilobyte', 'megabyte', 'gigabyte'];
        const step = Math.min(Math.floor(Math.log10(Math.max(bytes, 1)) / 3), steps.length - 1);
        const options = { style: 'unit', unit: steps[step], unitDisplay: 'short', maximumFractionDigits: step ? 1 : 0 } as const;
        return new Intl.NumberFormat(language, options).format(bytes / 1000 ** step);
      },
    };
  }, [language]);
  return <Context value={value}>{children}</Context>;
}

export function useI18n(): Localization {
  const value = useContext(Context);
  if (!value) throw new Error('LanguageProvider is missing');
  return value;
}
