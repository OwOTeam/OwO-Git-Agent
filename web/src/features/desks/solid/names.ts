import { isMoving } from '../../../lib/appearance';
import type { Size } from '../../../lib/floor/camera';
import { placePlates } from '../../../lib/floor/places';
import type { Box, Plate, Seen } from '../../../lib/floor/plates';
import { isUnfolded } from './fold';

const nameOf = (element: HTMLElement) => element.dataset.desk ?? element.dataset.sign ?? '';
const EDGE = 6;

export interface Pace {
  rate: number;
  canFold: boolean;
  isTurning: boolean;
}

/**
 * Puts the names, which are ordinary buttons of the page, to where their desks
 * are in the picture. One without room is only a mark (`data-small`) until
 * somebody points at it. Their sizes are only measured when they change.
 */
export function makeNames(layer: HTMLElement, onChange: () => void) {
  const elements = new Map<string, HTMLElement>();
  /** As they are when nobody points at them, with room enough. */
  const sizes = new Map<string, Size>();
  /** Those that somebody points at now. */
  const unfolded = new Map<string, Size>();
  /** How far the number of a desk stands out of its name, to the left and above. */
  const hangs = new Map<string, [number, number]>();
  let mark: Size = { width: 26, height: 26 };
  let taken: Box[] = [];
  let choices = new Map<string, number>();
  const offsets = new Map<string, [number, number]>();
  let known = '';
  let measured = 0;

  const outer = (element: HTMLElement): Size => {
    const number = element.querySelector<HTMLElement>('.desk-number');
    const hang: [number, number] = number ? [Math.max(0, -number.offsetLeft), Math.max(0, -number.offsetTop)] : [0, 0];
    hangs.set(nameOf(element), hang);
    return { width: element.offsetWidth + hang[0], height: element.offsetHeight + hang[1] };
  };
  const measure = () => {
    const around = layer.getBoundingClientRect();
    elements.clear();
    for (const element of layer.querySelectorAll<HTMLElement>('[data-desk], [data-sign]')) elements.set(nameOf(element), element);
    for (const id of sizes.keys()) if (!elements.has(id)) sizes.delete(id);
    unfolded.clear();
    const resting: HTMLElement[] = [];
    for (const [id, element] of elements) {
      if (!isUnfolded(element)) resting.push(element);
      else {
        unfolded.set(id, outer(element));
        if (!sizes.has(id)) sizes.set(id, unfolded.get(id)!);
      }
    }
    // All of them are names for a moment, and one is a mark. Nothing of it gets to the screen.
    const small = resting.filter((element) => element.hasAttribute('data-small'));
    for (const element of small) element.removeAttribute('data-small');
    for (const element of resting) sizes.set(nameOf(element), outer(element));
    const [one] = resting;
    if (one) {
      one.setAttribute('data-small', '');
      mark = { width: one.offsetWidth, height: one.offsetHeight };
      one.removeAttribute('data-small');
    }
    for (const element of small) element.setAttribute('data-small', '');
    taken = [...layer.querySelectorAll('[data-over]')].map((element) => {
      const { left, top, right, bottom } = element.getBoundingClientRect();
      return { left: left - around.left, top: top - around.top, right: right - around.left, bottom: bottom - around.top };
    });
    // A name that becomes a mark has another size, too, but that is no news.
    const now = JSON.stringify([[...sizes], [...unfolded], [...hangs], mark, taken, around.width, around.height]);
    if (now === known) return;
    known = now;
    measured++;
    onChange();
  };
  const watch = new ResizeObserver(measure);
  const watched = new Set<Element>();
  /** Names come and go with the desks. */
  const follow = () => {
    const all = new Set<Element>([layer, ...layer.querySelectorAll('[data-desk], [data-sign], [data-over]')]);
    for (const element of watched) if (!all.has(element) && watched.delete(element)) watch.unobserve(element);
    for (const element of all) if (!watched.has(element) && watched.add(element)) watch.observe(element);
  };
  const isInMark = ({ target }: MutationRecord) => (target instanceof Element ? target : target.parentElement)?.closest('[data-small]');
  const changes = new MutationObserver((records) => {
    const hasNew = records.some(({ type }) => type === 'childList');
    if (hasNew) follow();
    // The size of a mark says nothing about what is written in it.
    if (hasNew || records.some(isInMark)) measure();
  });
  changes.observe(layer, { childList: true, characterData: true, subtree: true });
  follow();
  measure();

  /** Nothing appears from one picture to the next. */
  const show = (element: HTMLElement) => {
    if (isMoving()) element.animate([{ opacity: 0.2 }, { opacity: 1 }], { duration: 160, easing: 'ease-out' });
  };
  const shapes = new Map<string, string>();

  return {
    /** Another number whenever a size has changed. */
    get measured() {
      return measured;
    },
    get mark() {
      return mark;
    },
    sizeOf: (id: string): Size | null => sizes.get(id) ?? null,
    elementOf: (id: string): HTMLElement | null => elements.get(id) ?? null,
    /** In steps, so that the camera does not move for a pixel. */
    highest: () => Math.ceil(Math.max(28, ...[...sizes.values()].map(({ height }) => height)) / 12) * 12,
    /**
     * `rate` 1 puts them there at once. Says whether any is still on its way.
     * While sizes are being measured, none can become a mark or a name: that
     * would be another size, and the browser would report a loop.
     */
    place: (plates: Plate[], seen: Seen[], room: Size, { rate, canFold, isTurning }: Pace): boolean => {
      const placed = placePlates(plates, { seen, room, taken, mark, isTurning }, choices);
      const hasToWait = !canFold && [...placed].some(([id, { isSmall }]) => elements.get(id)?.hasAttribute('data-small') !== isSmall);
      // What nobody has seen yet is not what the next picture goes on from.
      if (!hasToWait) choices = new Map([...placed].map(([id, { choice }]) => [id, choice]));
      let isBusy = hasToWait;
      for (const [id, element] of elements) {
        const plate = plates.find((one) => one.id === id);
        const spot = placed.get(id);
        element.toggleAttribute('data-away', !spot);
        if (!plate || !spot) {
          offsets.delete(id);
          shapes.delete(id);
          continue;
        }
        if (!canFold && element.hasAttribute('data-small') !== spot.isSmall) continue;
        const full = unfolded.get(id);
        const rest = spot.isSmall ? mark : (sizes.get(id) ?? plate);
        let { left, top } = spot;
        if (full) {
          // It unfolds around what was there, where the mouse is, and stays in the picture with all of what it says.
          left -= (full.width - rest.width) / 2;
          left = Math.max(EDGE, Math.min(left, room.width - full.width - EDGE));
          top = Math.max(EDGE, Math.min(top, room.height - full.height - EDGE));
        }
        element.toggleAttribute('data-small', spot.isSmall);
        const shape = full && full.width > rest.width + 1 ? 'open' : spot.isSmall ? 'mark' : 'name';
        const isNew = shapes.has(id) && shapes.get(id) !== shape;
        if (isNew) show(element);
        shapes.set(id, shape);
        // It moves with its desk at once, and only slides to another place beside it.
        const [x, y] = plate.wishes[0]!;
        const goal = [left - x, top - y] as const;
        const old = offsets.get(id) ?? goal;
        const near = (at: 0 | 1) => (rate === 1 || isNew || Math.abs(goal[at] - old[at]) < 0.5 ? goal[at] : old[at] + (goal[at] - old[at]) * rate);
        const now: [number, number] = [near(0), near(1)];
        if (now[0] !== goal[0] || now[1] !== goal[1]) isBusy = true;
        offsets.set(id, now);
        const [right, down] = spot.isSmall ? [0, 0] : (hangs.get(id) ?? [0, 0]);
        element.style.transform = `translate(${(x + now[0] + right).toFixed(1)}px, ${(y + now[1] + down).toFixed(1)}px)`;
        element.dataset.placed = '';
      }
      return isBusy;
    },
    release: () => {
      watch.disconnect();
      changes.disconnect();
    },
  };
}

export type Names = ReturnType<typeof makeNames>;
