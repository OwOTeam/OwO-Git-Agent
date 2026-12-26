/**
 * Milliseconds. This often two lamps take turns, and one breathes in or out
 * (`features/lamps/lamps.css`). Nothing blinks faster than once in a second.
 */
export const BEAT = 1_500;

/**
 * One beat for all lamps, as `data-beat` at the page. An endless animation for
 * each lamp would draw 60 pictures in a second all day long, and each would
 * have a beat of its own. A page that nobody can see stands still. Without the
 * beat, the lamps are simply on. Returns what ends it.
 */
export function keepBeat(): () => void {
  const root = document.documentElement;
  let timer: ReturnType<typeof setInterval> | undefined;
  const step = () => {
    root.dataset.beat = root.dataset.beat === 'a' ? 'b' : 'a';
  };
  const look = () => {
    clearInterval(timer);
    if (document.visibilityState === 'visible') timer = setInterval(step, BEAT);
  };
  step();
  look();
  document.addEventListener('visibilitychange', look);
  return () => {
    clearInterval(timer);
    document.removeEventListener('visibilitychange', look);
    delete root.dataset.beat;
  };
}
