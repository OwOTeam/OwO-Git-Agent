import { api } from '../api/client';
import type { QueueEntry, QueueView } from '../api/queue';
import { useI18n } from '../i18n';
import { announceQueue, useQueueChanged } from '../lib/changed';
import { sameContent, useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

const PATH = '/queue';
/** While somebody looks at it. */
const OFTEN = 2_000;
/** Beside other things, such as the list of projects. */
const RARELY = 5_000;
export const MOST_PLACES = 8;

export const runs = ({ state }: QueueEntry) => state === 'running' || state === 'gave_way';
export const hasStarted = (entry: QueueEntry) => runs(entry) || (entry.state === 'ending' && entry.ran !== null);

/** How many run and wait. That is all the list of projects needs to know. */
export function countQueue({ paused, entries }: QueueView) {
  const running = entries.filter(hasStarted).length;
  return { paused, running, waiting: entries.length - running };
}

const sameCounts = (old: QueueView, fresh: QueueView) => sameContent(countQueue(old), countQueue(fresh));

function useQueueData(interval: number, same: (old: QueueView, fresh: QueueView) => boolean) {
  const view = useResource(PATH, () => api.get<QueueView>(PATH), interval, same);
  useQueueChanged(view.reload);
  return view;
}

/** One line of text about the queue, or `null` if there is nothing to say. */
export function useQueueMark(): string | null {
  const { t } = useI18n();
  const { data } = useQueueData(RARELY, sameCounts);
  if (!data) return null;
  const { paused, running, waiting } = countQueue(data);
  if (paused) return waiting ? t('queue.mark_paused_waiting', { count: waiting }) : t('queue.mark_paused');
  const parts = [running && t('queue.mark_running', { count: running }), waiting && t('queue.mark_waiting', { count: waiting })];
  return parts.filter(Boolean).join(t('queue.mark_and')) || null;
}

/** The line, and all that can be done with it. */
export function useQueue() {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const view = useQueueData(OFTEN, sameContent);
  const change = (name: string, action: () => Promise<unknown>) =>
    run(name, async () => {
      try {
        await action();
      } finally {
        // It may have ended in the meantime. Then the list has to say so.
        await view.reload();
        announceQueue();
      }
    });
  const set = (name: string, part: Partial<Pick<QueueView, 'paused' | 'places'>>) =>
    change(name, async () => {
      // Another window can have changed the other one of the two.
      const { paused, places } = await api.get<QueueView>(PATH);
      await api.put(PATH, { paused, places, ...part });
    });
  return {
    view,
    busy,
    pause: (paused: boolean) => set('pause', { paused }),
    allow: (places: number) => set('places', { places }),
    jump: ({ id }: QueueEntry) => change(`jump ${id}`, () => api.post(`${PATH}/${id}/jump`)),
    cancel: async (entry: QueueEntry) => {
      const { id, command } = entry;
      if (hasStarted(entry)) {
        const agreed = await confirm({
          title: t('queue.stop_title'),
          lines: [t('queue.stop_text')],
          items: [command],
          confirm: t('queue.stop'),
          danger: true,
        });
        if (!agreed) return;
      }
      const done = await change(`cancel ${id}`, () => api.post(`${PATH}/${id}/cancel`));
      if (done) notify({ tone: 'ok', title: t(hasStarted(entry) ? 'queue.stopping' : 'queue.cancelled') });
    },
  };
}

/** What the check of a task waits for. `null` once it runs. */
export function useWaitingCheck(folder: string): QueueEntry | null {
  const { data } = useQueueData(OFTEN, sameContent);
  const mine = data?.entries.find((entry) => entry.who === 'check' && entry.folder === folder);
  return mine && !hasStarted(mine) ? mine : null;
}

/** Says how far something is, and what it waits for. */
export function useQueueCourse() {
  const { t } = useI18n();
  const span = (seconds: number) => {
    const minutes = Math.round(seconds / 60);
    if (minutes < 1) return t('queue.moment');
    if (minutes < 60) return t('queue.minutes', { count: minutes });
    return t('queue.hours', { hours: Math.floor(minutes / 60), minutes: minutes % 60 });
  };
  const soon = (seconds: number) => Math.round(seconds / 60) < 1;
  const both = (one: string, other: string) => `${one}${t('queue.comma')}${other}`;
  const still = (seconds: number) => {
    if (seconds <= 0) return t('queue.is_late');
    return soon(seconds) ? t('queue.is_soon') : t('queue.is_left', { time: span(seconds) });
  };
  return ({ state, ran, expected, ahead, starts_in }: QueueEntry): string => {
    if (state === 'ending') return t('queue.is_ending');
    if (state === 'lacks_space') return t('queue.is_stuck');
    if (state === 'gave_way') return both(t('queue.has_run', { time: span(ran ?? 0) }), t('queue.is_passed'));
    if (state === 'running') {
      const past = ran ?? 0;
      const been = t('queue.has_run', { time: span(past) });
      return expected === null ? been : both(been, still(expected - past));
    }
    const before = ahead ? t('queue.ahead', { count: ahead }) : t('queue.is_next');
    if (starts_in === null) return before;
    return both(before, soon(starts_in) ? t('queue.starts_soon') : t('queue.starts_in', { time: span(starts_in) }));
  };
}
