import { useCallback, useEffect, useRef, useState } from 'react';
import { toApiError, type ApiError } from '../api/client';
import { UnderWay } from './underWay';

export interface Resource<T> {
  data: T | undefined;
  error: ApiError | undefined;
  loading: boolean;
  reload: () => Promise<void>;
}

/** For plain data that is small enough to be compared as a whole. */
export const sameContent = (old: unknown, fresh: unknown) => JSON.stringify(old) === JSON.stringify(fresh);

/**
 * Loads data and keeps it fresh: every `interval` milliseconds while the
 * window is visible, and when it becomes visible again. Only resources shown
 * in the tray have a slower interval while hidden. An answer that arrives
 * after `key` changed is ignored. A `null` key loads nothing. As long as an
 * answer has not come back, the clock does not ask again; `reload` does.
 *
 * With `same`, an answer that says nothing new is dropped. Everything made of
 * the old one stays as it is, instead of being drawn again every few seconds.
 */
export function useResource<T>(
  key: string | null,
  load: () => Promise<T>,
  interval = 0,
  same?: (old: T, fresh: T) => boolean,
  hiddenInterval = 0,
): Resource<T> {
  const [state, setState] = useState<{ key: string | null; data?: T; error?: ApiError }>({ key: null });
  const current = useRef({ key, load, same });
  current.current = { key, load, same };
  const underWay = useRef(new UnderWay());

  const reload = useCallback(async () => {
    const { key: started, load: run } = current.current;
    if (started === null) return;
    const done = underWay.current.begin(started);
    try {
      const data = await run();
      if (current.current.key !== started) return;
      setState((old) => {
        const known = old.key === started && old.data !== undefined && current.current.same?.(old.data, data);
        if (!known) return { key: started, data };
        return old.error ? { key: started, data: old.data } : old;
      });
    } catch (error) {
      if (current.current.key === started) {
        // Old data stays visible next to the error.
        setState((old) => ({ key: started, data: old.key === started ? old.data : undefined, error: toApiError(error) }));
      }
    } finally {
      done();
    }
  }, []);

  useEffect(() => {
    void reload();
    if (!interval) return;
    const tick = () => {
      if ((document.visibilityState === 'visible' || hiddenInterval > 0) && !underWay.current.has(current.current.key)) void reload();
    };
    const refresh = () => {
      if (document.visibilityState === 'visible') tick();
    };
    const every = () => document.visibilityState === 'hidden' && hiddenInterval ? hiddenInterval : interval;
    let timer = setInterval(tick, every());
    const changed = () => {
      if (hiddenInterval) {
        clearInterval(timer);
        timer = setInterval(tick, every());
      }
      refresh();
    };
    document.addEventListener('visibilitychange', changed);
    window.addEventListener('focus', refresh);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', changed);
      window.removeEventListener('focus', refresh);
    };
  }, [key, interval, hiddenInterval, reload]);

  const fits = state.key === key;
  return {
    data: fits ? state.data : undefined,
    error: fits ? state.error : undefined,
    loading: key !== null && (!fits || (!state.data && !state.error)),
    reload,
  };
}
