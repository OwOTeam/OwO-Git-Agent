import { useLayoutEffect, useState, useSyncExternalStore, type RefObject } from 'react';
import { isMoving, onMotion } from '../lib/appearance';
import { isSoftware, ROOM, viewOf, type DeskView, type GaveUp } from '../lib/solid';

const KEY = 'owo-desks-view';

/** Without a graphics card, the processor would draw, and everything else would become slow. */
function findGraphics(): boolean {
  const gl = document.createElement('canvas').getContext('webgl2', { failIfMajorPerformanceCaveat: true });
  if (!gl) return false;
  const named = gl.getExtension('WEBGL_debug_renderer_info');
  const renderer = String(gl.getParameter(named ? named.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
  // A browser allows only a few of them at a time.
  gl.getExtension('WEBGL_lose_context')?.loseContext();
  return !isSoftware(renderer);
}

let known: boolean | null = null;
/** It stays the same for as long as the page is open. */
const hasGraphics = () => (known ??= findGraphics());

const lastChoice = () => (['solid', 'flat'] as const).find((one) => one === localStorage.getItem(KEY)) ?? null;

/**
 * Solid or flat, and why. The solid view is shown first. What the user chose
 * is remembered, and it counts more than movement that is off or slow.
 */
export function useDeskView(page: RefObject<HTMLElement | null>) {
  const [chosen, setChosen] = useState<DeskView | null>(lastChoice);
  const [gaveUp, giveUp] = useState<GaveUp | null>(null);
  const [hasRoom, setRoom] = useState(false);
  const moving = useSyncExternalStore(onMotion, isMoving);
  useLayoutEffect(() => {
    const element = page.current!;
    const look = () => setRoom(element.clientWidth >= ROOM);
    look();
    const watch = new ResizeObserver(look);
    watch.observe(element);
    return () => watch.disconnect();
  }, [page]);
  return {
    ...viewOf({ chosen, hasRoom, hasGraphics, isMoving: moving, gaveUp }),
    isMoving: moving,
    choose: (next: DeskView) => {
      localStorage.setItem(KEY, next);
      setChosen(next);
      // Whoever asks for it again gets another try.
      if (next === 'solid') giveUp(null);
    },
    giveUp,
  };
}

export type DeskViewState = ReturnType<typeof useDeskView>;
