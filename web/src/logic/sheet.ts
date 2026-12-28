import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from 'react';
import { seenOf, wayTo } from '../lib/intoView';

/** Below this nobody can read it, and above it nothing more is to be seen. */
const SCALES = [0.5, 0.67, 0.8, 1, 1.25, 1.5];
/** A hand is never quite still. Less than this is a click. */
const STILL = 5;

/**
 * Something large that is moved with the mouse, like a sheet of paper, and shown
 * smaller or larger. It opens with the first of these boxes that is on it, and
 * again whenever there is another picture on it.
 */
export function useSheet(picture: string, first: () => string[]) {
  const area = useRef<HTMLDivElement>(null);
  const sheet = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(1);
  const held = useRef<{ x: number; y: number; left: number; top: number } | null>(null);
  const step = (by: number) => {
    const next = by > 0 ? SCALES.find((one) => one > scale) : SCALES.findLast((one) => one < scale);
    return next === undefined ? null : () => setScale(next);
  };
  const latest = useRef(step);
  latest.current = step;

  // Only once for each picture, before anybody sees it. What changes later must
  // not take away from the user what they are looking at. The page around it does
  // not move. Where the last picture was moved to means nothing for this one.
  useLayoutEffect(() => {
    area.current!.scrollTo({ left: 0, top: 0, behavior: 'instant' });
    const boxes = new Map([...sheet.current!.querySelectorAll<HTMLElement>('[data-box]')].map((box) => [box.dataset.box, box]));
    const box = first().map((name) => boxes.get(name)).find(Boolean);
    if (!box) return;
    const place = box.getBoundingClientRect();
    // The area can reach further down than the window.
    const seen = seenOf(area.current!.getBoundingClientRect(), innerHeight, 2 * place.height);
    const neighbours = picture === 'tree' ? [...boxes.values()].map((node) => node.getBoundingClientRect()) : [];
    area.current!.scrollBy({ ...wayTo(seen, place, neighbours), behavior: 'instant' });
  }, [picture]);

  useEffect(() => {
    const element = area.current!;
    // Two fingers on a touchpad arrive as a wheel with Ctrl. Without it, the sheet scrolls.
    const turn = (event: WheelEvent) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      latest.current(-event.deltaY)?.();
    };
    element.addEventListener('wheel', turn, { passive: false });
    return () => element.removeEventListener('wheel', turn);
  }, []);

  const release = () => {
    held.current = null;
    area.current?.removeAttribute('data-held');
  };
  return {
    area,
    sheet,
    scale,
    smaller: step(-1),
    larger: step(1),
    /** As large as possible without scrolling sideways, and never larger than it is. */
    fit: () => {
      const element = sheet.current!;
      // It always fills the area, so what is on it has to be measured without that.
      element.style.minWidth = '0';
      const whole = element.getBoundingClientRect().width / scale;
      element.style.minWidth = '';
      setScale(Math.max(SCALES[0]!, Math.min(1, area.current!.clientWidth / whole)));
      area.current!.scrollTo({ left: 0, top: 0 });
    },
    handlers: {
      onPointerDown: (event: PointerEvent<HTMLDivElement>) => {
        // Fingers scroll by themselves, and on a box the words can be chosen.
        const isFree = event.pointerType === 'mouse' && event.button === 0 && !(event.target as Element).closest('button, [data-box], .talk-node');
        const { scrollLeft: left, scrollTop: top } = event.currentTarget;
        if (isFree) held.current = { x: event.clientX, y: event.clientY, left, top };
      },
      onPointerMove: (event: PointerEvent<HTMLDivElement>) => {
        const from = held.current;
        if (!from) return;
        const element = event.currentTarget;
        const [x, y] = [event.clientX - from.x, event.clientY - from.y];
        if (!element.dataset.held) {
          if (Math.hypot(x, y) < STILL) return;
          element.dataset.held = '';
          element.setPointerCapture(event.pointerId);
        }
        element.scrollTo({ left: from.left - x, top: from.top - y, behavior: 'instant' });
      },
      onPointerUp: release,
      onPointerCancel: release,
    },
  };
}
