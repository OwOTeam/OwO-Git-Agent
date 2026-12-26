/**
 * What this window knows about the guide. It is not in the settings of the
 * program: an older version, to which a failed update goes back, does not start
 * with a setting that it does not know.
 */
const KEY = 'owo-guide';

export interface Watched {
  /** The chapter where the basic part was left, by its name: others may come before it later. */
  stopped: string | null;
  /** Chapters that were watched to their end. */
  seen: string[];
  /** Whoever used the program before has heard that there is something new. */
  told: boolean;
}

export function readWatched(): Watched {
  try {
    const { stopped, seen, told } = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Watched>;
    return {
      stopped: typeof stopped === 'string' ? stopped : null,
      seen: Array.isArray(seen) ? seen.filter((one) => typeof one === 'string') : [],
      told: told === true,
    };
  } catch {
    return { stopped: null, seen: [], told: false };
  }
}

export function remember(change: Partial<Watched>) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...readWatched(), ...change }));
  } catch {
    // A full memory only means that it begins at the start again.
  }
}

export function rememberSeen(chapter: string) {
  const { seen } = readWatched();
  if (!seen.includes(chapter)) remember({ seen: [...seen, chapter] });
}
