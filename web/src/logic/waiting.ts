import { useSyncExternalStore } from 'react';

let next = 0;
const open = new Set<number>();
const listeners = new Set<() => void>();
const tell = () => {
  for (const listener of listeners) listener();
};
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};
const latest = () => (open.size ? Math.max(...open) : 0);

/** Next sequence number for an action or a confirmation dialog. */
export const markStep = () => ++next;

/**
 * Marks that a confirmation dialog is open, so buttons started before it do not
 * spin behind it. Actions started inside the dialog still spin normally.
 */
export function holdSpinner() {
  const step = ++next;
  open.add(step);
  tell();
  return () => {
    if (open.delete(step)) tell();
  };
}

/** Whether a confirmation dialog opened after `started` is currently open. */
export const isWaitingAfter = (started: number | null, opened = latest()) =>
  started !== null && opened > started;

/** True while a confirmation dialog opened after `started` is still open. */
export function useWaitingAfter(started: number | null) {
  const opened = useSyncExternalStore(subscribe, latest);
  return isWaitingAfter(started, opened);
}
