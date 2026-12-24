import { useCallback, useEffect, useRef, useState } from 'react';
import { toApiError, type ApiError } from '../api/client';

export interface Resource<T> {
  data: T | undefined;
  error: ApiError | undefined;
  loading: boolean;
  reload: () => Promise<void>;
}

/**
 * Loads data and keeps it fresh: every `interval` milliseconds while the
 * window is visible, and when it becomes visible again. An answer that arrives
 * after `key` changed is ignored. A `null` key loads nothing.
 */
export function useResource<T>(key: string | null, load: () => Promise<T>, interval = 0): Resource<T> {
  const [state, setState] = useState<{ key: string | null; data?: T; error?: ApiError }>({ key: null });
  const current = useRef({ key, load });
  current.current = { key, load };

  const reload = useCallback(async () => {
    const { key: started, load: run } = current.current;
    if (started === null) return;
    try {
      const data = await run();
      if (current.current.key === started) setState({ key: started, data });
    } catch (error) {
      if (current.current.key === started) {
        // Old data stays visible next to the error.
        setState((old) => ({ key: started, data: old.key === started ? old.data : undefined, error: toApiError(error) }));
      }
    }
  }, []);

  useEffect(() => {
    void reload();
    if (!interval) return;
    const refresh = () => {
      if (document.visibilityState === 'visible') void reload();
    };
    const timer = setInterval(refresh, interval);
    document.addEventListener('visibilitychange', refresh);
    window.addEventListener('focus', refresh);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', refresh);
      window.removeEventListener('focus', refresh);
    };
  }, [key, interval, reload]);

  const fits = state.key === key;
  return {
    data: fits ? state.data : undefined,
    error: fits ? state.error : undefined,
    loading: key !== null && (!fits || (!state.data && !state.error)),
    reload,
  };
}
