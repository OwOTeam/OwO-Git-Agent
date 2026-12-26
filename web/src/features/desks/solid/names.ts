import type { Size } from '../../../lib/floor/camera';
import { placePlates, type Box, type Plate, type Seen } from '../../../lib/floor/plates';

const nameOf = (element: HTMLElement) => element.dataset.desk ?? element.dataset.sign ?? '';

/**
 * Puts the names, which are ordinary buttons of the page, to where their desks
 * are in the picture. Their sizes are only measured when they change.
 */
export function makeNames(layer: HTMLElement, onChange: () => void) {
  const sizes = new Map<string, Size>();
  const elements = new Map<string, HTMLElement>();
  let choices = new Map<string, number>();
  const offsets = new Map<string, [number, number]>();
  let taken: Box[] = [];
  let measured = 0;

  // One that shows its second line only for now keeps its place: it would slip away under the mouse.
  const isUnfolded = (element: HTMLElement) => element.matches(':hover, :focus-within, [data-open]');
  const measure = () => {
    const around = layer.getBoundingClientRect();
    elements.clear();
    for (const element of layer.querySelectorAll<HTMLElement>('[data-desk], [data-sign]')) {
      const id = nameOf(element);
      elements.set(id, element);
      if (!sizes.has(id) || !isUnfolded(element)) sizes.set(id, { width: element.offsetWidth, height: element.offsetHeight });
    }
    for (const id of sizes.keys()) if (!elements.has(id)) sizes.delete(id);
    taken = [...layer.querySelectorAll('[data-over]')].map((element) => {
      const { left, top, right, bottom } = element.getBoundingClientRect();
      return { left: left - around.left, top: top - around.top, right: right - around.left, bottom: bottom - around.top };
    });
    measured++;
    onChange();
  };
  const watch = new ResizeObserver(measure);
  const follow = () => {
    watch.disconnect();
    watch.observe(layer);
    for (const element of layer.querySelectorAll('[data-desk], [data-sign], [data-over]')) watch.observe(element);
  };
  // Names come and go with the desks.
  const people = new MutationObserver(() => {
    follow();
    measure();
  });
  people.observe(layer, { childList: true });
  follow();
  measure();

  return {
    /** Another number whenever a size has changed. */
    get measured() {
      return measured;
    },
    sizeOf: (id: string): Size | null => sizes.get(id) ?? null,
    /** In steps, so that the camera does not move for a pixel. */
    highest: () => Math.ceil(Math.max(28, ...[...sizes.values()].map(({ height }) => height)) / 12) * 12,
    /** `rate` 1 puts them there at once. Says whether any is still on its way. */
    place: (plates: Plate[], seen: Seen[], room: Size, rate: number): boolean => {
      const placed = placePlates(plates, seen, room, taken, choices);
      choices = new Map([...placed].map(([id, { choice }]) => [id, choice]));
      let isBusy = false;
      for (const [id, element] of elements) {
        const plate = plates.find((one) => one.id === id);
        const spot = placed.get(id);
        element.toggleAttribute('data-away', !spot);
        if (!plate || !spot) {
          offsets.delete(id);
          continue;
        }
        // It moves with its desk at once, and only slides to another place beside it.
        const [x, y] = plate.wishes[0]!;
        const goal = [spot.left - x, spot.top - y] as const;
        const old = offsets.get(id) ?? goal;
        const near = (at: 0 | 1) => (rate === 1 || Math.abs(goal[at] - old[at]) < 0.5 ? goal[at] : old[at] + (goal[at] - old[at]) * rate);
        const now: [number, number] = [near(0), near(1)];
        if (now[0] !== goal[0] || now[1] !== goal[1]) isBusy = true;
        offsets.set(id, now);
        element.style.transform = `translate(${(x + now[0]).toFixed(1)}px, ${(y + now[1]).toFixed(1)}px)`;
        element.dataset.placed = '';
      }
      return isBusy;
    },
    release: () => {
      watch.disconnect();
      people.disconnect();
    },
  };
}

export type Names = ReturnType<typeof makeNames>;
