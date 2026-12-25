interface Turn {
  size: number;
  signal: AbortSignal;
  run: () => void;
}

/**
 * Spreads work that only the window itself can do. What is small is done at
 * once, so that nothing flickers. When `atOnce` is used up, the rest waits for
 * the next picture of the page, so that somebody can go on using it.
 */
export function turns(atOnce: number) {
  const waiting: Turn[] = [];
  let left = atOnce;
  let planned = false;

  const plan = () => {
    if (planned || left === atOnce) return;
    planned = true;
    // After the picture, not before it: showing what was made takes longest.
    requestAnimationFrame(() => setTimeout(go));
  };
  const go = () => {
    planned = false;
    left = atOnce;
    while (left > 0 && waiting.length) {
      const { size, signal, run } = waiting.shift()!;
      if (signal.aborted) continue;
      left -= size;
      run();
    }
    plan();
  };

  return (size: number, signal: AbortSignal, run: () => void) => {
    if (left > 0 && !waiting.length) {
      left -= size;
      run();
    } else waiting.push({ size, signal, run });
    plan();
  };
}
