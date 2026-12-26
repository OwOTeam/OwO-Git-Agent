import { isMoving } from '../../../lib/appearance';
import { isStuttering, pictureEvery, REST, withGap } from '../../../lib/solid';

export interface Situation {
  /** Something is on its way. */
  isBusy: boolean;
  /** The office is being turned. */
  isTurning: boolean;
  /** Somebody does something that goes on and on. */
  hasLoops: boolean;
}

interface Work {
  now: () => Situation;
  /** Both in seconds: the time, and since the last picture. */
  draw: (time: number, gap: number) => void;
  onSlow: () => void;
}

/** Decides when a picture is drawn. As long as nothing changes, there is none, and nothing runs. */
export function makeClockwork(view: HTMLElement, { now, draw, onSlow }: Work) {
  let frame = 0;
  let last = 0;
  let isDirty = true;
  let isInSight = true;
  let touched = performance.now();
  let gaps: number[] = [];
  let hasEnded = false;

  const isSeen = () => isInSight && document.visibilityState === 'visible';
  const isRested = () => performance.now() - touched > REST;

  function tick(time: number) {
    frame = 0;
    const { isBusy, hasLoops } = now();
    const every = pictureEvery({ isSeen: isSeen(), isBusy, hasLoops: hasLoops && isMoving(), idle: performance.now() - touched });
    if (!isSeen() || (every === null && !isDirty)) {
      last = 0;
      return;
    }
    frame = requestAnimationFrame(tick);
    // The clock of the screen is not exact: a little early is as good as in time.
    if (!isDirty && last && time - last < every! - 4) return;
    const gap = last ? time - last : 16;
    const hadPicture = last > 0;
    last = time;
    isDirty = false;
    // After a long pause, everything goes on where it was.
    draw(time / 1000, Math.min(gap, 100) / 1000);
    if (!now().isTurning || !hadPicture) return;
    gaps = withGap(gaps, gap);
    if (!isStuttering(gaps)) return;
    gaps = [];
    onSlow();
  }
  const wake = () => {
    isDirty = true;
    if (!frame && !hasEnded && isSeen()) frame = requestAnimationFrame(tick);
  };

  const ending = new AbortController();
  const { signal } = ending;
  document.addEventListener('visibilitychange', wake, { signal });
  for (const kind of ['pointermove', 'pointerdown', 'keydown', 'wheel'] as const) {
    addEventListener(kind, () => {
      const wasRested = isRested();
      touched = performance.now();
      if (wasRested) wake();
    }, { signal, passive: true });
  }
  const sight = new IntersectionObserver(([entry]) => {
    isInSight = entry!.isIntersecting;
    wake();
  });
  sight.observe(view);
  return {
    wake,
    /** The user has not touched anything for a while. */
    isRested,
    release: () => {
      hasEnded = true;
      cancelAnimationFrame(frame);
      ending.abort();
      sight.disconnect();
    },
  };
}
