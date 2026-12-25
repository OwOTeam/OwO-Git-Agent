import type { Flaw } from './flaw';

interface Options<Answer, Made> {
  start: () => Worker;
  /** How long one job may take, in milliseconds. */
  limit: number;
  /** What to keep of an answer. */
  make: (answer: Answer) => Made;
  /** How many results are kept, or how much they may weigh together, and what to do with one that goes. */
  most: number;
  weigh?: (made: Made) => number;
  drop?: (made: Made) => void;
}

interface Item<Job, Made> {
  key: string;
  job: Job;
  signal: AbortSignal;
  resolve: (result: Made | Flaw) => void;
}

/** Until the worker has loaded. Its time for a job begins afterwards. */
const LOADING = 20_000;

/**
 * Has things drawn in the background, one after the other, and keeps the
 * results. What comes from a repository may be made to run for ever: then the
 * worker is stopped with it, and the next job gets a new one.
 */
export function drawer<Job, Answer extends object, Made extends object>(options: Options<Answer, Made>) {
  const results = new Map<string, Made | Flaw>();
  let held = 0;
  const weigh = (result: Made | Flaw) => ('reason' in result ? 1 : (options.weigh?.(result as Made) ?? 1));
  const waiting: Item<Job, Made>[] = [];
  let now: Item<Job, Made> | undefined;
  let worker: Worker | undefined;
  let ready = false;
  /** How often it did not even load, one time after another. */
  let missed = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const stop = () => {
    clearTimeout(timer);
    worker?.terminate();
    worker = undefined;
    ready = false;
  };

  const finish = (result: Made | Flaw) => {
    clearTimeout(timer);
    const done = now;
    now = undefined;
    if (!done) return;
    // What did not arrive may do so the next time.
    if (!('reason' in result && result.reason === 'missing')) {
      results.set(done.key, result);
      held += weigh(result);
    }
    for (const [key, old] of results) {
      if (held <= options.most) break;
      results.delete(key);
      held -= weigh(old);
      if (!('reason' in old)) options.drop?.(old);
    }
    done.resolve(result);
    next();
  };

  const giveUp = (reason: Flaw['reason']) => {
    stop();
    finish({ reason });
  };

  const begin = () => {
    const started = options.start();
    worker = started;
    timer = setTimeout(notLoaded, LOADING);
    started.addEventListener('message', ({ data }: MessageEvent<Answer | Flaw | 'ready'>) => {
      if (started !== worker) return;
      if (data === 'ready') {
        clearTimeout(timer);
        ready = true;
        missed = 0;
        send();
      } else finish('reason' in data ? (data as Flaw) : options.make(data as Answer));
    });
    started.addEventListener('error', () => {
      if (started !== worker) return;
      // Once it runs, only something far too big stops it.
      if (ready) giveUp('large');
      else notLoaded();
    });
  };

  /** Chrome breaks off whatever is loading when the network changes. */
  const notLoaded = () => {
    stop();
    if (++missed > 3) {
      missed = 0;
      finish({ reason: 'missing' });
    } else setTimeout(() => now && !worker && begin(), 400 * missed);
  };

  const send = () => {
    if (!now) return;
    timer = setTimeout(() => giveUp('slow'), options.limit);
    worker!.postMessage(now.job);
  };

  const next = () => {
    // The same thing may be wanted thousands of times.
    while (!now) {
      const item = waiting.shift();
      if (!item) return;
      const known = results.get(item.key);
      if (item.signal.aborted) continue;
      if (known) item.resolve(known);
      else now = item;
    }
    if (!worker) begin();
    else if (ready) send();
  };

  const keyOf = (job: Job) => JSON.stringify(job);
  return {
    /** The result, if it is there already. */
    known(job: Job) {
      const key = keyOf(job);
      const found = results.get(key);
      if (!found) return undefined;
      // The ones used last stay longest.
      results.delete(key);
      results.set(key, found);
      return found;
    },
    /** Never answers if nobody wants it any more before its turn. */
    draw(job: Job, signal: AbortSignal) {
      return new Promise<Made | Flaw>((resolve) => {
        waiting.push({ key: keyOf(job), job, signal, resolve });
        if (!now) next();
      });
    },
    forget(job: Job) {
      const found = results.get(keyOf(job));
      if (found && results.delete(keyOf(job))) held -= weigh(found);
    },
  };
}
