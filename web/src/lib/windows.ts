import { useSyncExternalStore } from 'react';

/** Windows that block what is behind them, the uppermost last. */
let open: HTMLDialogElement[] = [];
const listeners = new Set<() => void>();
const change = (next: HTMLDialogElement[]) => {
  open = next;
  for (const listener of listeners) listener();
};

/** Shows a dialog above everything else. The answer closes it again. */
export function showWindow(dialog: HTMLDialogElement): () => void {
  if (!dialog.open) dialog.showModal();
  change([...open.filter((one) => one !== dialog), dialog]);
  return () => {
    dialog.close();
    change(open.filter((one) => one !== dialog));
  };
}

const listen = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** The window the user works in, or null if none is open. */
export const useTopWindow = () => useSyncExternalStore(listen, () => open.at(-1) ?? null);
