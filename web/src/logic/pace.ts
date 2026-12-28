import { useCallback, useEffect, useRef, useState } from 'react';
import type { PaceOutlook } from '../api/pace';
import type { Plan, PlanWindow } from '../api/types';
import { useI18n } from '../i18n';
import { isInSight } from '../lib/inSight';
import { reserveSaysIt } from '../lib/plans';
import {
  alarmsOf, calmer, isOver, isPresent, isRowOpen, levelsOf, longText, momentOf, nextMoment, placesOf, pressuresOf, shareOf, URGENCY, urgencyOf, whenText,
  type Choice, type Levels, type PacePlace, type Pressure,
} from '../lib/pace';
import { planName, usePeriodName, usePlans, useWindowName } from './plans';
import { useShell } from './shell';

/** The alarms the user has seen, and those that were told. Each with its level. */
const SEEN = 'owo-pace-seen';
const TOLD = 'owo-pace-told';
const levels = (name: string) => JSON.parse(localStorage.getItem(name) ?? '{}') as Levels;
/** Alarms that need no message any more, because the user has read them. */
const read = (alarms: Pressure[]) => localStorage.setItem(TOLD, JSON.stringify({ ...levels(TOLD), ...levelsOf(alarms) }));

/** Milliseconds. A page that has just been opened gets its row a little later than the numbers. */
const ROW_COMES = 1_500;
/** Milliseconds. A timer of the browser cannot wait for a month. */
const LONGEST = 24 * 60 * 60 * 1_000;

/** What the user chose stays when the view is changed. */
let kept: Choice | null = null;

export const clock = () => Math.floor(Date.now() / 1000);

/** The time, and again as soon as something is used up or comes back. */
function useMoment(plans: Plan[] | undefined): number {
  const [count, look] = useState(0);
  const now = clock();
  const next = nextMoment(plans ?? [], now);
  useEffect(() => {
    if (next === null) return;
    const timer = setTimeout(() => look((times) => times + 1), Math.min((next - clock()) * 1_000, LONGEST));
    return () => clearTimeout(timer);
  }, [next, count]);
  return now;
}

/** What the words around the picture say, the same wherever it stands. */
export function usePaceWords() {
  const { t, language } = useI18n();
  const nameOf = useWindowName();
  const periodOf = usePeriodName();
  const when = useCallback((at: number) => whenText(at, clock(), language), [language]);
  /** For a sentence, such as "at 09:00" or "on Monday at 09:00". */
  const at = useCallback(
    (moment: number) => {
      const { day, time } = momentOf(moment, clock(), language);
      return day ? t('pace.on_day', { day, time }) : t('pace.at_time', { time });
    },
    [language, t],
  );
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
          if (isOver(pace, clock())) return t('pace.says_over', { used: pace.readings.at(-1)![1], reset: at(pace.resets_at!) });
          return t(pace.pressing ? 'pace.says_pressing' : 'pace.says_short', { out: at(pace.runs_out_at!), early: early(pace), cut: pace.cut ?? 0 });
        case 'empty':
          return reset ? t('pace.says_empty', { reset }) : t('pace.says_empty_open');
      }
    },
    [t, when, at, share, early],
  );
  return { nameOf, periodOf, when, at, long, share, early, says };
}

export type PaceWords = ReturnType<typeof usePaceWords>;

/** The limits of every account, and what is open. */
export function usePaces() {
  const { data } = usePlans();
  const { openSettings } = useShell();
  const now = useMoment(data);
  const places = placesOf(data ?? [], now);
  const [seen, setSeen] = useState(() => levels(SEEN));
  /** The alarms of an account nobody has answered, the most urgent first. */
  const unseen = (place: PacePlace) => alarmsOf(place).filter(({ key, level }) => (seen[key] ?? 0) < level);
  const hush = ({ key, level }: Pressure) => {
    const next = { ...Object.fromEntries(Object.entries(seen).filter(([old]) => isPresent(old, now))), [key]: level };
    localStorage.setItem(SEEN, JSON.stringify(next));
    setSeen(next);
  };

  const worst = Math.max(0, ...places.filter(({ plan }) => plan.watched).map(({ first }) => URGENCY[first.pace.mood]));
  const pressures = places.flatMap(pressuresOf);
  const [choice, choose] = useState(kept);
  const isOpen = isRowOpen(choice, worst, pressures);
  const isRead = data !== undefined;
  useEffect(() => {
    if (isRead) choose((kept = calmer(kept, worst)));
  }, [isRead, worst]);
  const toggle = () => {
    // The message waits a moment. Whoever closes the row before that has read what it would say.
    if (isOpen) read(places.flatMap(alarmsOf));
    choose((kept = { isOpen: !isOpen, worst, known: levelsOf(pressures) }));
  };
  return { plans: data, places, worst, unseen, hush, isOpen, toggle, showUse: () => openSettings('usage') };
}

export type PacesState = ReturnType<typeof usePaces>;

/** What a screen reader hears: a sentence when it gets worse, and not whenever a number changes. */
export function useSpoken(places: PacePlace[], says: (window: PlanWindow, plan: Plan) => string) {
  const [spoken, speak] = useState('');
  const before = useRef<Levels | null>(null);
  const now = Object.fromEntries(places.map(({ plan, first }) => [plan.agent, urgencyOf(first.pace)]));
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

/** An alarm on the page says itself what a message would say, but only if the user can see it. */
const isShown = (key: string) => [...document.querySelectorAll<HTMLElement>('[data-alarm]')].some((card) => card.dataset.alarm === key && isInSight(card));

/** Tells an alarm once for each period, and again when it cannot wait. */
export function PaceWarnings() {
  const { t } = useI18n();
  const { notify, openSettings } = useShell();
  const { nameOf, at, early } = usePaceWords();
  const { data: plans, reload } = usePlans();
  const now = useMoment(plans);
  // Whether an alarm was right, the program finds out when it is asked now.
  const over = (plans ?? []).flatMap(({ agent, windows }) => windows.filter(({ pace }) => isOver(pace, now)).map(({ pace }) => `${agent} ${pace.runs_out_at}`)).join();
  useEffect(() => {
    if (over) void reload();
  }, [over, reload]);
  useEffect(() => {
    if (!plans) return;
    const timer = setTimeout(() => {
      // An alarm that comes back in the same period is no news.
      const told = Object.fromEntries(Object.entries(levels(TOLD)).filter(([key]) => isPresent(key, clock())));
      for (const place of placesOf(plans, clock())) {
        for (const { window, key, level } of alarmsOf(place)) {
          if ((told[key] ?? 0) >= level) continue;
          told[key] = level;
          if (isShown(key) || reserveSaysIt(place.plan, window)) continue;
          const { pace } = window;
          const name = [planName(place.plan), nameOf(window)].filter(Boolean).join(' · ');
          notify({
            tone: 'attention',
            stays: true,
            title: isOver(pace, clock()) ? t('pace.warn_over', { name }) : t('pace.warn', { name, out: at(pace.runs_out_at!), early: early(pace) }),
            action: { label: t('pace.who'), run: () => openSettings('usage') },
          });
        }
      }
      localStorage.setItem(TOLD, JSON.stringify(told));
    }, ROW_COMES);
    return () => clearTimeout(timer);
  }, [plans, notify, openSettings, nameOf, at, early, t]);
  return null;
}
