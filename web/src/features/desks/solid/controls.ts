import { hitAt, type Target } from '../../../lib/floor/plates';

export interface Hands {
  /** In radians: around the office, and up. */
  turn: (around: number, above: number) => void;
  zoom: (by: number) => void;
  reset: () => void;
  /** What can be hit in the picture now. */
  targets: () => Target[];
  /** `pointer` is `mouse`, `touch` or `pen`. */
  onHit: (id: string | null, pointer: string) => void;
}

const KEY = 0.16;
const STEP = 1.18;
/** A hand is never quite still. */
const CLICK = 5;

/**
 * Mouse, fingers and keys on the picture. The page scrolls as always: with the
 * wheel unless Ctrl is held or the picture was clicked, and with one finger up
 * or down. To the side, there is nothing to scroll, so one finger turns.
 */
export function listenTo(view: HTMLElement, { turn, zoom, reset, targets, onHit }: Hands): () => void {
  const pointers = new Map<string, { x: number; y: number }>();
  let moved = 0;
  let spread = 0;
  let pointer = 'mouse';
  const ending = new AbortController();
  const { signal } = ending;
  const hit = (event: MouseEvent) => {
    const { left, top } = view.getBoundingClientRect();
    return hitAt(targets(), event.clientX - left, event.clientY - top);
  };
  const keyOf = ({ pointerId }: PointerEvent) => `${pointerId}`;

  view.addEventListener('pointerdown', (event) => {
    if (event.button !== 0) return;
    if (pointers.size === 0) moved = 0;
    pointers.set(keyOf(event), { x: event.clientX, y: event.clientY });
    pointer = event.pointerType;
    // A finger may still be about to scroll the page.
    if (event.pointerType !== 'touch') view.setPointerCapture(event.pointerId);
  }, { signal });
  view.addEventListener('pointermove', (event) => {
    const last = pointers.get(keyOf(event));
    if (!last) {
      view.toggleAttribute('data-hit', event.pointerType === 'mouse' && hit(event) !== null);
      return;
    }
    const now = { x: event.clientX, y: event.clientY };
    pointers.set(keyOf(event), now);
    const [x, y] = [now.x - last.x, now.y - last.y];
    moved += Math.abs(x) + Math.abs(y);
    if (pointers.size === 2) {
      const [a, b] = [...pointers.values()] as [typeof now, typeof now];
      const wide = Math.hypot(a.x - b.x, a.y - b.y);
      if (spread) zoom(wide / spread);
      spread = wide;
      turn(-x * 0.003, y * 0.0022);
    } else if (moved > CLICK) turn(-x * 0.0055, event.pointerType === 'touch' ? 0 : y * 0.004);
  }, { signal });
  const end = (event: PointerEvent) => {
    spread = 0;
    pointers.delete(keyOf(event));
  };
  view.addEventListener('pointerup', end, { signal });
  view.addEventListener('pointercancel', end, { signal });
  // After the finger, the browser moves the focus, and a name would fold that the first tap has shown.
  view.addEventListener('mousedown', (event) => pointer === 'touch' && event.preventDefault(), { signal });
  view.addEventListener('click', (event) => {
    if (moved <= CLICK) onHit(hit(event), pointer);
  }, { signal });
  view.addEventListener('pointerleave', () => view.removeAttribute('data-hit'), { signal });

  view.addEventListener('wheel', (event) => {
    if (!event.ctrlKey && document.activeElement !== view) return;
    event.preventDefault();
    zoom(Math.exp(-event.deltaY * 0.0016));
  }, { signal, passive: false });
  // Two fingers belong to the picture, and the browser must not zoom the page with them.
  for (const kind of ['touchstart', 'touchmove'] as const) {
    view.addEventListener(kind, (event) => {
      if (event.touches.length > 1 && event.cancelable) event.preventDefault();
    }, { signal, passive: false });
  }

  view.addEventListener('keydown', (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const deeds: Record<string, () => void> = {
      ArrowLeft: () => turn(-KEY, 0),
      ArrowRight: () => turn(KEY, 0),
      ArrowUp: () => turn(0, KEY / 2),
      ArrowDown: () => turn(0, -KEY / 2),
      '+': () => zoom(STEP),
      '=': () => zoom(STEP),
      '-': () => zoom(1 / STEP),
      '0': reset,
    };
    const deed = deeds[event.key];
    if (!deed) return;
    event.preventDefault();
    deed();
  }, { signal });
  return () => ending.abort();
}
