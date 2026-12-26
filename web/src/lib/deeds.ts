/**
 * Counts what the user has done with the program, so that it asks for a star
 * only once it has been of use. The number stays in this window.
 */
const KEY = 'owo-star-question';
/** So many things done, before it asks. */
export const ENOUGH = 50;
/** So many more, after the question was closed without an answer. */
export const LATER = 500;

interface Deeds {
  done: number;
  /** `null`: never again. */
  asksAt: number | null;
}

const listeners = new Set<() => void>();

function read(): Deeds {
  try {
    const { done, asksAt } = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Deeds>;
    return { done: Number(done) || 0, asksAt: asksAt === null ? null : Number(asksAt) || ENOUGH };
  } catch {
    return { done: 0, asksAt: ENOUGH };
  }
}

function write(deeds: Deeds) {
  try {
    localStorage.setItem(KEY, JSON.stringify(deeds));
  } catch {
    // A full memory must not make a deed look as if it had failed.
  }
}

export function countDeed() {
  const deeds = read();
  // There is nothing left to count for.
  if (deeds.asksAt === null) return;
  write({ ...deeds, done: deeds.done + 1 });
  for (const listener of listeners) listener();
}

export function onDeed(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export function isTimeToAsk(): boolean {
  const { done, asksAt } = read();
  return asksAt !== null && done >= asksAt;
}

/** An answer that was given stays. */
export function askLater(more = LATER) {
  const deeds = read();
  if (deeds.asksAt !== null) write({ ...deeds, asksAt: deeds.done + more });
}

export function neverAsk() {
  write({ ...read(), asksAt: null });
}
