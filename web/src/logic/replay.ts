import { useEffect, useRef, useState } from 'react';
import { isMoving } from '../lib/appearance';

/** The whole time is shown within so many seconds. */
const LONG = 35;
/** Without motion, the picture changes in steps. */
const STEP = 500;

export interface Span {
  from: number;
  to: number;
}

/**
 * Which moment is shown. `at` is `null` for now, and otherwise a time in the
 * past. Everything on the page is worked out from it, so playing on and
 * dragging back show the same (ADR-0054).
 */
export function useReplay(range: Span) {
  const [at, setAt] = useState<number | null>(null);
  const [isPlaying, setPlaying] = useState(false);
  const span = useRef(range);
  span.current = range;
  useEffect(() => {
    if (!isPlaying) return;
    let last = performance.now();
    let frame = 0;
    const step = (time: number) => {
      frame = requestAnimationFrame(step);
      const passed = time - last;
      if (!isMoving() && passed < STEP) return;
      last = time;
      const { from, to } = span.current;
      // A window in the background gets no frames. It goes on where it was.
      const next = (Math.min(passed, STEP) / 1000) * ((to - from) / LONG);
      setAt((old) => (old === null ? null : old + next));
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [isPlaying]);
  const isOver = at !== null && at >= range.to;
  useEffect(() => {
    if (!isOver) return;
    setPlaying(false);
    setAt(null);
  }, [isOver]);
  return {
    at: isOver ? null : at,
    isPlaying: isPlaying && !isOver,
    /** So many seconds of the past go by within one of now. */
    pace: (range.to - range.from) / LONG,
    seek: (time: number) => {
      setPlaying(false);
      setAt(time >= range.to ? null : time);
    },
    toggle: () => {
      if (at === null) setAt(range.from);
      setPlaying(!isPlaying);
    },
    toNow: () => {
      setPlaying(false);
      setAt(null);
    },
  };
}

export type Replay = ReturnType<typeof useReplay>;
