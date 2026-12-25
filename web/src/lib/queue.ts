import type { QueueEntry, QueueView } from '../api/queue';

export const runs = ({ state }: QueueEntry) => state === 'running' || state === 'gave_way';
export const hasStarted = (entry: QueueEntry) => runs(entry) || (entry.state === 'ending' && entry.ran !== null);

/** How many run and wait. That is all the list of projects needs to know. */
export function countQueue({ paused, entries }: QueueView) {
  const running = entries.filter(hasStarted).length;
  return { paused, running, waiting: entries.length - running };
}
