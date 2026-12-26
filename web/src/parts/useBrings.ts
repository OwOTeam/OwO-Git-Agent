import { useLayoutEffect, useRef, type RefObject } from 'react';
import { around, fadeNew, fadeNext, type Around } from '../lib/arrive';

/**
 * For a switch: what it brings into the page fades in. `value` is what it shows
 * now. The result belongs on the element around its buttons, or on the whole
 * area, as `onClickCapture`.
 */
export function useBrings(value: unknown) {
  const before = useRef<Around | null>(null);
  useLayoutEffect(() => {
    if (before.current) fadeNew(before.current);
    before.current = null;
  }, [value]);
  return ({ currentTarget }: { currentTarget: Element }) => void (before.current = around(currentTarget));
}

/** For the sign that something is loading: what comes in its place fades in. The result belongs on the sign. */
export function useReplaced<Sign extends HTMLElement>(): RefObject<Sign | null> {
  const ref = useRef<Sign>(null);
  useLayoutEffect(() => {
    const sign = ref.current;
    return () => void (sign && fadeNext(sign));
  }, []);
  return ref;
}
