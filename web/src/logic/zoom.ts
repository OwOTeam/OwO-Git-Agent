import {
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
  type MouseEvent,
  type KeyboardEvent,
  type PointerEvent,
  type RefObject,
} from 'react';
import { fitScale, fitted, middle, pinched, settled, zoomed, type Area, type Point, type Size, type View } from '../lib/zoom';

const STEP = 1.25;
/** How far the arrow keys move the picture. */
const STRIDE = 80;
/** A hand is never quite still. Less than this is a click. */
const STILL = 5;

interface Options {
  /** Everything together: both versions share one size and place. */
  picture: Size;
  drawing: boolean;
  /** Lie over the area at its upper and lower edge. */
  head: RefObject<HTMLElement | null>;
  foot: RefObject<HTMLElement | null>;
  onBlank: () => void;
}

/** A picture that can be enlarged and moved with the mouse, fingers and keys. */
export function useZoom({ picture, drawing, head, foot, onBlank }: Options) {
  const stage = useRef<HTMLDivElement>(null);
  const [area, setArea] = useState<Area>();
  /** Null as long as the picture is meant to fit, whatever the size of the window. */
  const [chosen, setChosen] = useState<View | null>(null);
  /** Moving along with a hand must not lag behind it. */
  const [smooth, setSmooth] = useState(false);

  useLayoutEffect(() => {
    const measureArea = () => {
      const { width, height } = stage.current!.getBoundingClientRect();
      const [top, bottom] = [head, foot].map((bar) => (bar.current?.offsetHeight ?? 0) + 2 * GAP);
      setArea({
        x: GAP,
        y: top!,
        width: Math.max(1, width - 2 * GAP),
        height: Math.max(1, height - top! - bottom!),
      });
    };
    const observer = new ResizeObserver(measureArea);
    for (const element of [stage.current, head.current, foot.current]) if (element) observer.observe(element);
    measureArea();
    return () => observer.disconnect();
  }, [head, foot]);

  const whole = area && fitted(picture, area, drawing);
  const view = area && (chosen ? settled(chosen, picture, area) : whole);
  // Several events can arrive before the next drawing.
  const latest = useRef(view);
  latest.current = view;

  const change = useCallback((next: View | null, gently: boolean) => {
    if (next) latest.current = next;
    setChosen(next);
    setSmooth(gently);
  }, []);
  const zoom = (factor: number, at?: Point, gently = true) => {
    if (area && latest.current) change(zoomed(latest.current, factor, at ?? middle(area), picture, area), gently);
  };
  const move = (x: number, y: number, gently: boolean) => {
    const now = latest.current;
    if (area && now) change(settled({ ...now, x: now.x + x, y: now.y + y }, picture, area), gently);
  };
  const same = (one: number, two: number) => Math.abs(one / two - 1) < 0.001;
  const fits = !view || same(view.scale, whole!.scale);
  /** A picture that fits at its own size has no other size worth going to. */
  const natural = !area || same(fitScale(picture, area, drawing), 1);
  const toggle = (at?: Point) => {
    if (!fits) change(null, true);
    else zoom((natural ? 2 : 1) / latest.current!.scale, at);
  };

  const place = (event: { clientX: number; clientY: number }): Point => {
    const { left, top } = stage.current!.getBoundingClientRect();
    return { x: event.clientX - left, y: event.clientY - top };
  };

  const wheel = useRef<(event: WheelEvent) => void>(undefined);
  wheel.current = (event) => {
    event.preventDefault();
    const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
    // Two fingers on a touchpad arrive as a wheel with Ctrl and small steps.
    zoom(Math.exp(-event.deltaY * lines * (event.ctrlKey ? 0.01 : 0.002)), place(event), false);
  };
  useLayoutEffect(() => {
    const element = stage.current!;
    const listen = (event: WheelEvent) => wheel.current!(event);
    // React would listen without being allowed to keep the page still.
    element.addEventListener('wheel', listen, { passive: false });
    return () => element.removeEventListener('wheel', listen);
  }, []);

  const fingers = useRef(new Map<number, Point>());
  const press = useRef({ blank: false, moved: false, from: { x: 0, y: 0 } });

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const at = place(event);
    if (!fingers.current.size) press.current = { blank: event.target === event.currentTarget, moved: false, from: at };
    fingers.current.set(event.pointerId, at);
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const before = fingers.current.get(event.pointerId);
    if (!before || !area || !latest.current) return;
    const now = place(event);
    const { from } = press.current;
    if (!press.current.moved && fingers.current.size === 1 && Math.hypot(now.x - from.x, now.y - from.y) < STILL) return;
    press.current.moved = true;
    const other = [...fingers.current].find(([id]) => id !== event.pointerId)?.[1];
    if (other) change(pinched(latest.current, [before, other], [now, other], picture, area), false);
    else move(now.x - before.x, now.y - before.y, false);
    fingers.current.set(event.pointerId, now);
  };
  const onPointerEnd = (event: PointerEvent<HTMLDivElement>) => {
    fingers.current.delete(event.pointerId);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const actions: Record<string, () => void> = {
      '+': () => zoom(STEP),
      '=': () => zoom(STEP),
      '-': () => zoom(1 / STEP),
      '0': () => change(null, true),
      ArrowLeft: () => move(STRIDE, 0, true),
      ArrowRight: () => move(-STRIDE, 0, true),
      ArrowUp: () => move(0, STRIDE, true),
      ArrowDown: () => move(0, -STRIDE, true),
    };
    const action = actions[event.key];
    if (!action) return;
    event.preventDefault();
    action();
  };

  return {
    stage,
    view,
    smooth,
    fits,
    /** There is only one size to show it at. */
    only: fits && natural,
    toggle: () => toggle(),
    larger: () => zoom(STEP),
    smaller: () => zoom(1 / STEP),
    onKeyDown,
    /** For the area the picture lies in. */
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp: onPointerEnd,
      onPointerCancel: onPointerEnd,
      // Not when the finger is lifted: the click would then hit what lies below.
      onClick: () => press.current.blank && !press.current.moved && onBlank(),
      onDoubleClick: (event: MouseEvent) => !press.current.blank && !press.current.moved && toggle(place(event)),
    },
  };
}

/** Between the picture and the edge of the window. */
const GAP = 16;
