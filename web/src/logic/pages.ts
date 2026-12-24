import { useEffect, useState } from 'react';
import { useResource } from '../lib/useResource';
import { useAction } from './shell';

interface Page {
  next_cursor: string | null;
}

/** While something is going on, and otherwise. */
const SOON = 8000;
const LATER = 60_000;

/** Looks again soon while `lively` says that the answer will change. */
export function useLively<T>(key: string | null, load: () => Promise<T>, lively: (data: T) => boolean) {
  const [soon, setSoon] = useState(false);
  const found = useResource(key, load, soon ? SOON : LATER);
  const now = found.data !== undefined && lively(found.data);
  useEffect(() => {
    setSoon(now);
  }, [now]);
  return found;
}

/** A list that grows page by page. The first page is kept fresh. */
export function usePages<P extends Page, T>(
  key: string | null,
  load: (cursor: string | null) => Promise<P>,
  items: (page: P) => T[],
  id: (item: T) => number,
  lively: (page: P) => boolean = () => false,
) {
  const { busy, run } = useAction();
  const first = useLively(key, () => load(null), lively);
  const [later, setLater] = useState<{ key: string | null; pages: P[] }>({ key: null, pages: [] });
  const pages = first.data ? [first.data, ...(later.key === key ? later.pages : [])] : [];
  const cursor = pages.at(-1)?.next_cursor ?? null;
  // New entries push old ones to the next page, where they are known already.
  const all = [...new Map(pages.flatMap(items).map((item) => [id(item), item])).values()];
  return {
    first,
    all,
    hasMore: cursor !== null,
    loadingMore: busy === 'more',
    more: () =>
      run('more', async () => {
        const next = await load(cursor);
        setLater({ key, pages: [...pages.slice(1), next] });
      }),
    reload: async () => {
      setLater({ key: null, pages: [] });
      await first.reload();
    },
  };
}
