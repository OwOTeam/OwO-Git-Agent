import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from 'react';
import { measure } from './content';

/** A picture to be drawn at any size. An address is one that never expires. */
export interface Shot {
  source: Blob | string;
  width: number;
  height: number;
}

export interface LargePicture {
  kind: 'picture';
  name: string;
  before: Shot | null;
  after: Shot | null;
  /** Which of the two was clicked. */
  side: 'before' | 'after';
  /** Diagrams and pages are paper; pictures may be see-through. */
  paper: boolean;
}

/** A film goes on where it was, and comes back to where it got to. */
export interface LargeFilm {
  kind: 'film';
  name: string;
  source: Blob;
  at: number;
  playing: boolean;
  onLeave: (at: number, playing: boolean) => void;
}

export type Large = LargePicture | LargeFilm;

const Context = createContext<{ shown: Large | null; open: (large: Large) => void; close: () => void } | null>(null);

/** Something shown over the whole window, on its own. */
export function useLargeView() {
  const value = useContext(Context);
  if (!value) throw new Error('LargeViewProvider is missing');
  return value;
}

export function LargeViewProvider({ children }: { children: ReactNode }) {
  const [shown, open] = useState<Large | null>(null);
  const close = useCallback(() => open(null), []);
  const value = useMemo(() => ({ shown, open, close }), [shown, close]);
  return <Context value={value}>{children}</Context>;
}

/** Opens a picture out of a text. It may turn out to be damaged; then nothing happens. */
export function useLargePicture() {
  const { open } = useLargeView();
  return useCallback(
    async (name: string, source: Blob | string) => {
      const size = await measure(source).catch(() => null);
      if (size) open({ kind: 'picture', name, before: null, after: { source, ...size }, side: 'after', paper: false });
    },
    [open],
  );
}
