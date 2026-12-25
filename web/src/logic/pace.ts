import { useCallback, useEffect, useRef, useState } from 'react';
import type { PaceOutlook } from '../api/pace';
import type { Plan, PlanWindow } from '../api/types';
import { useI18n } from '../i18n';
import { alarmOf, isPresent, longText, placesOf, shareOf, URGENCY, whenText, type PacePlace } from '../lib/pace';
import { planName, usePlans, useWindowName } from './plans';
import { useShell } from './shell';

/** The alarms the user has seen, and those that were told. Each with its level. */
const SEEN = 'owo-pace-seen';
const TOLD = 'owo-pace-told';
type Levels = Record<string, number>;
const levels = (name: string) => JSON.parse(localStorage.getItem(name) ?? '{}') as Levels;

/** How many rows are on the page. They say themselves what a message would say. */
let rows = 0;
/** Milliseconds. A page that has just been opened gets its row a little later than the numbers. */
const ROW_COMES = 1_500;

interface Choice {
  isOpen: boolean;
  worst: number;
}
/** What the user chose stays when the view is changed, until it gets worse. */
let kept: Choice | null = null;

export const clock = () => Math.floor(Date.now() / 1000);

/** What the words around the picture say, the same wherever it stands. */
export function usePaceWords() {
  const { t, language } = useI18n();
  const nameOf = useWindowName();
  const when = useCallback((at: number) => whenText(at, clock(), language), [language]);
  const long = useCallback((seconds: number) => longText(seconds, language), [language]);
  const share = useCallback(
    (pace: PaceOutlook) => {
      const found = shareOf(pace);
      if (!found) return '';
      return 'about' in found ? t('pace.about', found) : t('pace.range', found);
    },
    [t],
  );
  const early = useCallback((pace: PaceOutlook) => long((pace.resets_at ?? 0) - (pace.runs_out_at ?? 0)), [long]);
  /** One sentence. What matters most in it stands between two pairs of stars. */
  const says = useCallback(
    (pace: PaceOutlook) => {
      const reset = pace.resets_at === null ? '' : when(pace.resets_at);
      switch (pace.mood) {
        case 'unclear':
          return t(`pace.why_${pace.why ?? 'few'}`, { time: pace.readings.length ? when(pace.readings.at(-1)![0]) : '' });
        case 'enough':
        case 'tight':
          return t(`pace.says_${pace.mood}`, { reset, share: share(pace) });
        case 'short':
          return t(pace.pressing ? 'pace.says_pressing' : 'pace.says_short', { out: when(pace.runs_out_at!), early: early(pace), cut: pace.cut ?? 0 });
        case 'empty':
          return t('pace.says_empty', { reset });
      }
    },
    [t, when, share, early],
  );
  return { nameOf, when, long, share, early, says };
}

export type PaceWords = ReturnType<typeof usePaceWords>;

/** The limits of every account, and what is open. */
export function usePaces() {
  const { data } = usePlans();
  const { openSettings } = useShell();
  const now = clock();
  const places = placesOf(data ?? [], now);
  const [seen, setSeen] = useState(() => levels(SEEN));
  const isLoud = (place: PacePlace) => {
    const alarm = alarmOf(place);
    return alarm !== null && (seen[alarm.key] ?? 0) < alarm.level;
  };
  const hush = (place: PacePlace) => {
    const alarm = alarmOf(place);
    if (!alarm) return;
    const next = { ...Object.fromEntries(Object.entries(seen).filter(([key]) => isPresent(key, now))), [alarm.key]: alarm.level };
    localStorage.setItem(SEEN, JSON.stringify(next));
    setSeen(next);
  };

  // It opens by itself when it gets worse. Whatever the user chose holds until then.
  const worst = Math.max(0, ...places.filter(({ plan }) => plan.watched).map(({ first }) => URGENCY[first.pace.mood]));
  const [choice, choose] = useState(kept);
  const isOpen = choice && choice.worst >= worst ? choice.isOpen : worst > 0;

  useEffect(() => {
    rows++;
    return () => void rows--;
  }, []);
  return { plans: data, places, worst, isLoud, hush, isOpen, toggle: () => choose((kept = { isOpen: !isOpen, worst })), showUse: () => openSettings('usage') };
}

export type PacesState = ReturnType<typeof usePaces>;

/** What a screen reader hears: a sentence when it gets worse, and not whenever a number changes. */
export function useSpoken(places: PacePlace[], says: (window: PlanWindow, plan: Plan) => string) {
  const [spoken, speak] = useState('');
  const before = useRef<Levels | null>(null);
  const now = Object.fromEntries(places.map(({ plan, first }) => [plan.agent, URGENCY[first.pace.mood] + (first.pace.pressing ? 0.5 : 0)]));
  const key = JSON.stringify(now);
  useEffect(() => {
    const old = before.current;
    before.current = JSON.parse(key) as Levels;
    const worse = places.filter(({ plan }) => old && plan.watched && now[plan.agent]! > (old[plan.agent] ?? 0));
    if (worse.length) speak(worse.map(({ plan, first }) => says(first, plan)).join(' '));
    // Only the level counts: the words change with every reading.
  }, [key]);
  return spoken;
}

/** Tells an alarm once for each period, and again when it cannot wait. */
export function PaceWarnings() {
  const { t } = useI18n();
  const { notify, openSettings } = useShell();
  const { nameOf, when, early } = usePaceWords();
  const { data: plans } = usePlans();
  useEffect(() => {
    if (!plans) return;
    const timer = setTimeout(() => {
      // An alarm that comes back in the same period is no news.
      const told = Object.fromEntries(Object.entries(levels(TOLD)).filter(([key]) => isPresent(key, clock())));
      for (const place of placesOf(plans, clock())) {
        const alarm = alarmOf(place);
        if (!alarm || (told[alarm.key] ?? 0) >= alarm.level) continue;
        told[alarm.key] = alarm.level;
        if (rows > 0 && document.hasFocus()) continue;
        const { plan, first } = place;
        const name = [planName(plan), nameOf(first)].filter(Boolean).join(' · ');
        notify({
          tone: 'attention',
          stays: true,
          title: t('pace.warn', { name, out: when(first.pace.runs_out_at!), early: early(first.pace) }),
          action: { label: t('pace.who'), run: () => openSettings('usage') },
        });
      }
      localStorage.setItem(TOLD, JSON.stringify(told));
    }, ROW_COMES);
    return () => clearTimeout(timer);
  }, [plans, notify, openSettings, nameOf, when, early, t]);
  return null;
}
