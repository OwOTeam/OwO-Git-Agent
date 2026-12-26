import { createElement, createContext, useContext, useMemo, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Provider, Signing } from '../api/types';
import { useI18n } from '../i18n';
import { isMoving } from '../lib/appearance';
import type { Place } from '../lib/film';
import { wasHere } from '../lib/lastVersion';
import { useResource } from '../lib/useResource';
import { readWatched, remember } from '../lib/watched';
import { BASIC, chaptersOf, type ChapterId, type Shown } from './chapters';
import { useShell } from './shell';

/** `welcome`, `film` and `more` fill the whole window, the next two are windows of their own, and `tour` lights up the real one. */
export type GuidePage = 'welcome' | 'film' | 'more' | 'projects' | 'ready' | 'tour';
/** Those that say how far one is. */
export const PAGES: readonly GuidePage[] = ['projects', 'ready'];

/** Where one comes to afterwards: on with the guide, back to the settings, or to what was open before. */
export type Way = 'guide' | 'settings' | 'page';

/** What plays. */
export interface Showing {
  chapters: Shown[];
  /** `basic`: all of the basic ones. `chosen`: on the page that offers more. `one`: in the settings. */
  kind: 'basic' | 'chosen' | 'one';
  start: Place;
  auto: boolean;
  /** Another one is another film, also with the same chapters. */
  run: number;
}

interface Guide {
  page: GuidePage | null;
  way: Way;
  showing: Showing | null;
  /** Where the basic part was left. `null` also in its first chapter, because that is the beginning. */
  stopped: ChapterId | null;
  go: (page: GuidePage) => void;
  /** The basic chapters, from their beginning or from where they were left. */
  watch: (how?: { goesOn?: boolean; byHand?: boolean; way?: Way }) => void;
  watchChosen: (ids: readonly ChapterId[]) => void;
  watchOne: (id: ChapterId) => void;
  /** The film has come to its end. */
  end: () => void;
  /** Somebody does not want to see more of it. Without a project, adding one comes next. */
  skip: (hasProjects: boolean) => void;
  /** Whoever has seen the basic part wants to begin. */
  begin: () => void;
  /** Shows where everything is in the real window. */
  showAround: (way?: Way) => void;
  leaveTour: () => void;
  /** Skipping counts as done: nobody wants to be asked twice. */
  finish: () => void;
  /** The program was open in this window before, and so it may have shown the older guide. */
  knowsOlder: boolean;
}

const Context = createContext<Guide | null>(null);

export function useGuide(): Guide {
  const value = useContext(Context);
  if (!value) throw new Error('GuideProvider is missing');
  return value;
}

const stoppedAt = (): ChapterId | null => {
  const at = BASIC.findIndex(({ id }) => id === readWatched().stopped);
  return at > 0 ? BASIC[at]!.id : null;
};

interface State {
  page: GuidePage | null;
  way: Way;
  showing: Showing | null;
}
const CLOSED: State = { page: null, way: 'guide', showing: null };

/** The guide opens by itself once, and from the settings whenever wanted. */
export function GuideProvider({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  const { settings, saveSettings, openSettings, notify } = useShell();
  const [state, set] = useState<State>(() => ({ ...CLOSED, page: settings.guide_done ? null : 'welcome' }));
  // Read before the version of today is written down.
  const [knowsOlder] = useState(wasHere);
  const value = useMemo<Guide>(() => {
    const { page, way, showing } = state;
    const go = (page: GuidePage) => set((old) => ({ ...old, page }));
    const finish = () => {
      set(CLOSED);
      // Whoever has seen it needs no message about it.
      remember({ told: true });
      if (!settings.guide_done) void saveSettings({ guide_done: true });
    };
    const leave = () => {
      finish();
      if (way === 'settings') openSettings('general');
    };
    const play = (film: Omit<Showing, 'run'>, way: Way) => {
      openSettings(null);
      set((old) => ({ page: 'film', way, showing: { ...film, run: (old.showing?.run ?? 0) + 1 } }));
    };
    const START = { chapter: 0, step: 0 };
    return {
      page,
      way,
      showing,
      stopped: stoppedAt(),
      go,
      finish,
      knowsOlder,
      watch: ({ goesOn = false, byHand = false, way: next = way } = {}) => {
        const chapter = goesOn ? Math.max(0, BASIC.findIndex(({ id }) => id === stoppedAt())) : 0;
        if (!goesOn) remember({ stopped: null });
        play({ chapters: [...BASIC], kind: 'basic', start: { chapter, step: 0 }, auto: !byHand && isMoving() }, next);
      },
      watchChosen: (ids) => play({ chapters: chaptersOf(ids), kind: 'chosen', start: START, auto: isMoving() }, way),
      watchOne: (id) => play({ chapters: chaptersOf([id]), kind: 'one', start: START, auto: isMoving() }, 'settings'),
      end: () => {
        if (showing?.kind === 'basic') remember({ stopped: null });
        if (showing?.kind === 'one') leave();
        else go('more');
      },
      skip: (hasProjects) => {
        if (page === 'film' && showing?.kind === 'chosen') return go('more');
        if (way === 'guide' && !hasProjects) return go('projects');
        leave();
        // The settings and the page about projects say it themselves.
        const stopped = page === 'film' && way !== 'settings' ? stoppedAt() : null;
        if (stopped) notify({ tone: 'info', title: t('film.stopped', { chapter: t(`film.${stopped}`) }) });
      },
      begin: () => (way === 'guide' ? go('projects') : leave()),
      showAround: (next = way) => {
        openSettings(null);
        set({ page: 'tour', way: next, showing: null });
      },
      leaveTour: () => (way === 'guide' ? go('ready') : leave()),
    };
  }, [state, knowsOlder, settings.guide_done, saveSettings, openSettings, notify, t]);
  return createElement(Context, { value }, children);
}

/**
 * Whoever has used the program before is told once that the guide is a new one.
 * A newcomer who saw it in the window of the program and opens a browser later
 * has nothing new to hear of.
 */
export function useNewGuide() {
  const { settings } = useShell();
  const { watch, knowsOlder } = useGuide();
  const tell = () => remember({ told: true });
  const look = () => {
    tell();
    watch({ way: 'page' });
  };
  return { isNew: knowsOlder && settings.guide_done && !readWatched().told, tell, look };
}

export type CheckState = 'ready' | 'open' | 'unknown';

/** What is set up already. Everything here can wait. */
export function useReadiness() {
  const signing = useResource('guide-signing', () => api.get<Signing>('/signing'));
  const providers = useResource('guide-providers', () => api.get<Provider[]>('/providers'));
  const { settings } = useShell();
  const state = (loaded: unknown, ready: unknown): CheckState => (!loaded ? 'unknown' : ready ? 'ready' : 'open');
  return {
    name: state(signing.data, signing.data?.name && signing.data.email),
    person: signing.data && `${signing.data.name ?? ''} ${signing.data.email ? `<${signing.data.email}>` : ''}`.trim(),
    signing: state(signing.data, signing.data?.key && signing.data.sign_commits),
    ai: state(providers.data, settings.default_provider),
  };
}
