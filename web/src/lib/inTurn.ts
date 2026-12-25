let last: Promise<unknown> = Promise.resolve();

/** Settings are read, changed and written one after the other. Two quick changes would undo one another. */
export function inTurn<T>(work: () => Promise<T>): Promise<T> {
  const now = last.then(work);
  last = now.catch(() => undefined);
  return now;
}

/**
 * The page shows a change at once, and the service knows it a little later.
 * Whoever needs the service to know waits for this.
 */
export const allSaved = (): Promise<unknown> => last;
