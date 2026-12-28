import { useLayoutEffect, useState, type RefObject } from 'react';
import { useMotionIsOn } from '../lib/appearance';
import { hasGraphics } from '../lib/graphics';
import { ROOM, viewOf, type DeskView, type GaveUp } from '../lib/solid';

const KEY = 'owo-desks-view';

const lastChoice = () => (['solid', 'flat'] as const).find((one) => one === localStorage.getItem(KEY)) ?? null;

/**
 * Solid or flat, and why. The solid view is shown first. What the user chose
 * is remembered, and it counts more than movement that is off or slow.
 */
export function useDeskView(page: RefObject<HTMLElement | null>) {
  const [chosen, setChosen] = useState<DeskView | null>(lastChoice);
  const [gaveUp, giveUp] = useState<GaveUp | null>(null);
  const [hasRoom, setRoom] = useState(false);
  const moving = useMotionIsOn();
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
