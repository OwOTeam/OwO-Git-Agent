import { useEffect, useRef, useState, type PointerEvent } from 'react';

/** Below this nobody can read it, and above it nothing more is to be seen. */
const SCALES = [0.5, 0.67, 0.8, 1, 1.25, 1.5];
/** A hand is never quite still. Less than this is a click. */
const STILL = 5;

/** Something large that is moved with the mouse, like a sheet of paper, and shown smaller or larger. */
export function useSheet() {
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
