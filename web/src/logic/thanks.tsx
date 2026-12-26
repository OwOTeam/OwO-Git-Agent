import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Keepsake } from '../api/star';
import type { Spot } from '../lib/thanks';
import { sameContent, useResource } from '../lib/useResource';
import { useAction } from './shell';

/** Another window can have changed it. It also looks when this one comes back to the front. */
const EVERY = 600_000;

/** The owl that says thank you for a star. */
export interface Playing {
  id: number;
  /** Where the star was given. It jumps up from there. */
  from: Spot;
  /** Which star it is. Null if nobody knows. */
  number: number | null;
}

interface Thankful {
  playing: Playing | null;
  thank: (from: Spot, number: number | null) => void;
  end: () => void;
  keepsake: Keepsake | undefined;
  reload: () => Promise<void>;
}

const Context = createContext<Thankful | null>(null);

export function useThanks(): Thankful {
  const value = useContext(Context);
  if (!value) throw new Error('ThanksProvider is missing');
  return value;
}

/** Both the settings and the office ask what stays of a star, and one can lie above the other. */
export function ThanksProvider({ children }: { children: ReactNode }) {
  const [playing, play] = useState<Playing | null>(null);
  const { data: keepsake, reload } = useResource('keepsake', () => api.get<Keepsake>('/keepsake'), EVERY, sameContent);
  const thank = useCallback((from: Spot, number: number | null) => play((last) => ({ id: (last?.id ?? 0) + 1, from, number })), []);
  const end = useCallback(() => play(null), []);
  const value = useMemo(() => ({ playing, thank, end, keepsake, reload }), [playing, thank, end, keepsake, reload]);
  return <Context value={value}>{children}</Context>;
}

/** The star on the wall of the office and the owl above its door. */
export function useKeepsake() {
  const { keepsake, reload } = useThanks();
  const { run } = useAction();
  const hasStar = keepsake?.has_star === true;
  return {
    hasStar,
    isShown: hasStar && !keepsake.put_away,
    show: (on: boolean) =>
      run('keepsake', async () => {
        await api.put('/keepsake', { put_away: !on });
        await reload();
      }),
  };
}
