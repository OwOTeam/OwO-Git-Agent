import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Desk } from '../api/desks';
import type { ProjectLamp } from '../api/follow';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { isMoving, lampsMayMove, letLampsMove, onAppearance } from '../lib/appearance';
import { keepBeat } from '../lib/beat';
import { byUrgency, LampStore, signOf, type Lit } from '../lib/lamps';
import { sameContent, useResource } from '../lib/useResource';
import { AGENT_NAMES } from './agents';
import { useDeskWords } from './deskWords';

/** Often enough for a lamp that stays on for a quarter of a minute after the last step. */
const EVERY = 5_000;
/** So many projects are named where the list itself cannot be seen. */
const MOST_NAMED = 8;
const NO_DESKS: Desk[] = [];

const clock = () => Math.floor(Date.now() / 1000);

interface Lamps {
  store: LampStore;
  nameOf: (project: string) => string | undefined;
}

const Context = createContext<Lamps | null>(null);

function useStore(): Lamps {
  const value = useContext(Context);
  if (!value) throw new Error('LampsProvider is missing');
  return value;
}

const lampsMove = () => isMoving() && lampsMayMove();

/** Whether the lamps take turns. Otherwise they are on all the time, and a word stands beside them. */
export const useLampsMove = () => useSyncExternalStore(onAppearance, lampsMove);

/** The switch for the lamps alone. It says nothing where nothing moves at all. */
export function useLampSwitch() {
  return {
    on: useSyncExternalStore(onAppearance, lampsMayMove),
    isUseless: !useSyncExternalStore(onAppearance, isMoving),
    change: letLampsMove,
  };
}

/** Watches in which projects agents are at work, as long as the page can be seen. */
export function LampsProvider({ projects, children }: { projects: Project[]; children: ReactNode }) {
  const { t } = useI18n();
  const [store] = useState(() => new LampStore());
  const [said, say] = useState('');
  const known = useRef(projects);
  known.current = projects;
  const nameOf = useCallback((id: string) => known.current.find((project) => project.id === id)?.name, []);

  useResource(
    'lamps',
    async () => {
      try {
        const news = store.hear(await api.get<ProjectLamp[]>('/agents/lamps'), clock());
        const words = news.flatMap(({ project, what }) => {
          const name = nameOf(project);
          return name ? t(`lamps.says_${what}`, { project: name }) : [];
        });
        if (words.length) say(words.join(' · '));
      } catch (error) {
        store.miss(clock());
        throw error;
      }
      // Whoever shows a lamp reads the store.
      return null;
    },
    EVERY,
    sameContent,
  );

  const isAnyLit = useSyncExternalStore(store.subscribe, () => store.all().some(({ light }) => light === 'works'));
  const moves = useLampsMove();
  useEffect(() => (isAnyLit && moves ? keepBeat() : undefined), [isAnyLit, moves]);

  const value = useMemo(() => ({ store, nameOf }), [store, nameOf]);
  return (
    <Context value={value}>
      {/* When somebody begins, needs the user or ends, and nothing of what is in between. Below the page, it would make the page longer. */}
      <p className="visually-hidden sr" aria-live="polite" data-lamp-news>
        {said}
      </p>
      {children}
    </Context>
  );
}

/** The lamp of one project. Only this one is drawn again when it changes. */
export function useLamp(project: string): Lit | undefined {
  const { store } = useStore();
  return useSyncExternalStore(store.subscribe, () => store.of(project));
}

/** One sign for these projects, or for all of them, and who is meant. */
export function useLampSign(projects?: Project[]) {
  const { t } = useI18n();
  const { store, nameOf } = useStore();
  const all = useSyncExternalStore(store.subscribe, store.all);
  // One that was just taken off the list has no name any more.
  const lamps = byUrgency(all).filter(({ project }) => (projects ? projects.some(({ id }) => id === project) : nameOf(project)));
  const sign = signOf(lamps);
  if (!sign) return null;
  const lines = lamps.slice(0, MOST_NAMED).map(({ project, light }) => t('lamps.line', { project: nameOf(project) ?? '', state: t(`lamps.${light}`) }));
  const rest = lamps.length - lines.length;
  return { ...sign, lines: rest > 0 ? [...lines, t('lamps.more', { count: rest })] : lines };
}

/** Who works, at what and for how long. The minutes are those of the moment in which it is asked for. */
export function useLampWords() {
  const { t } = useI18n();
  const desks = useDeskWords(NO_DESKS);
  return (lamp: Lit): string => {
    const agent = AGENT_NAMES[lamp.agent];
    if (lamp.until !== null) return t('lamps.over', { agent });
    const now = clock();
    const first =
      lamp.light !== 'limit'
        ? t('lamps.does', { agent, doing: desks.doing(lamp.doing, now), time: desks.minutes(now - lamp.since) })
        : lamp.back_at
          ? t('lamps.out_until', { agent, time: desks.time(lamp.back_at) })
          : t('lamps.out', { agent });
    return lamp.others ? [first, t(`lamps.others_${lamp.light}`, { count: lamp.others })].join(t('lamps.and')) : first;
  };
}
