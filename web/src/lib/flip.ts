import { isMoving } from './appearance';
import { timing } from './byHand';

/**
 * Moves elements from where they were to where they are. Elements are the same
 * if they have the same `data-key`. For Go readers: nothing here knows what is
 * shown; it only compares two sets of rectangles.
 */
export interface Places {
  boxes: Map<string, DOMRect>;
  /** Copies of the elements, for those that will be gone. */
  copies: Map<string, HTMLElement>;
}

const TIME = 900;
const EASE = 'cubic-bezier(.3, 0, .1, 1)';

export function places(root: HTMLElement): Places {
  const all = [...root.querySelectorAll<HTMLElement>('[data-key]')];
  const name = (element: HTMLElement) => element.dataset.key!;
  return {
    boxes: new Map(all.map((element) => [name(element), element.getBoundingClientRect()])),
    copies: new Map(all.map((element) => [name(element), element.cloneNode(true) as HTMLElement])),
  };
}

const from = (old: DOMRect, now: DOMRect) => `translate(${old.left - now.left}px, ${old.top - now.top}px)`;

/** Returns a function that ends everything at once. */
export function play(root: HTMLElement, before: Places): () => void {
  if (!isMoving()) return () => {};
  const running: Animation[] = [];
  const ghosts: HTMLElement[] = [];
  const animate = (element: HTMLElement, frames: Keyframe[], more: KeyframeAnimationOptions = {}) => {
    const animation = element.animate(frames, { duration: TIME, easing: EASE, fill: 'backwards', ...more });
    running.push(animation);
    return animation;
  };
  const here = new Set<string>();
  for (const element of root.querySelectorAll<HTMLElement>('[data-key]')) {
    here.add(element.dataset.key!);
    const now = element.getBoundingClientRect();
    // A copy of a commit starts at the commit.
    const old = before.boxes.get(element.dataset.key!) ?? before.boxes.get(element.dataset.origin ?? '');
    if (old) animate(element, [{ transform: from(old, now) }, { transform: 'none' }]);
    // New things come when the others are out of the way.
    else animate(element, [{ opacity: 0, transform: 'scale(.6)' }, { opacity: 1, transform: 'none' }], { delay: TIME / 2, duration: TIME / 2 });
  }
  for (const line of root.querySelectorAll<HTMLElement>('[data-fade]')) {
    animate(line, [{ opacity: 0 }, { opacity: 1 }], { delay: TIME / 2, duration: TIME / 2 });
  }
  const frame = root.getBoundingClientRect();
  const target = root.querySelector<HTMLElement>('[data-target]')?.getBoundingClientRect();
  for (const [key, ghost] of before.copies) {
    if (here.has(key)) continue;
    const old = before.boxes.get(key)!;
    ghost.removeAttribute('data-key');
    ghost.setAttribute('aria-hidden', 'true');
    ghost.classList.add('flip-ghost');
    ghost.style.left = `${old.left - frame.left}px`;
    ghost.style.top = `${old.top - frame.top}px`;
    ghost.style.width = `${old.width}px`;
    root.append(ghost);
    ghosts.push(ghost);
    // Files that were committed end in the new commit. The rest fades away.
    const into = target && ghost.dataset.goes === 'commit' ? from(target, old) : 'scale(.6)';
    const end = animate(ghost, [{ opacity: 1, transform: 'none' }, { opacity: 0, transform: `${into} scale(.3)` }], { fill: 'both' });
    end.finished.then(
      () => ghost.remove(),
      () => ghost.remove(),
    );
  }
  return () => {
    for (const animation of running) animation.cancel();
    for (const ghost of ghosts) ghost.remove();
  };
}

/*
 * The same for lists that people work with. They are quicker, nothing grows or
 * shrinks, and what is below the list moves along with its height.
 */

/** Longer lists are changed at once: to look for every row would take longer than the movement. */
const MOST_ROWS = 400;
/** If more than this goes away, it is another list. */
const MOST_GHOSTS = 12;

export interface Rows {
  /** By the row itself, which React keeps as long as its key is the same. */
  boxes: Map<HTMLElement, DOMRect>;
  /** Of the list. */
  top: number;
  height: number;
}

const rowsOf = (list: HTMLElement) => [...list.children].filter((row): row is HTMLElement => row instanceof HTMLElement && !row.classList.contains('gone-row'));

export function rowsNow(list: HTMLElement): Rows | null {
  const rows = rowsOf(list);
  if (rows.length > MOST_ROWS) return null;
  return { boxes: new Map(rows.map((row) => [row, row.getBoundingClientRect()])), top: list.getBoundingClientRect().top, height: list.offsetHeight };
}

/** Rows that went from one list to another in the same moment, by the name of the lists and `data-key`. */
const flocks = new Map<string, Map<string, DOMRect>>();

/** For lists whose rows can go to another one, such as from "Changes" to "Staged". */
export function leave(flock: string, { boxes }: Rows) {
  const all = flocks.get(flock) ?? new Map<string, DOMRect>();
  for (const [row, box] of boxes) if (row.dataset.key) all.set(row.dataset.key, box);
  flocks.set(flock, all);
  // React changes the whole page in one go. After that, the places are old.
  queueMicrotask(() => flocks.delete(flock));
}

export const isExpected = (flock: string) => flocks.has(flock);

const isSeen = (box: DOMRect) => box.bottom > 0 && box.top < innerHeight && box.height > 0;

export interface Glide {
  isOn: () => boolean;
  /** Ends everything at once. */
  end: () => void;
}

export const REST: Glide = { isOn: () => false, end: () => {} };

/** Whether the list has other rows than before, or the same in another order. */
export function hasOthers(list: HTMLElement, { boxes }: Rows): boolean {
  const [old, now] = [[...boxes.keys()], rowsOf(list)];
  return old.length !== now.length || now.some((row, at) => row !== old[at]);
}

/** The same rows, but one of them has another height, so that those below it have moved. */
export function hasMoved(list: HTMLElement, { boxes, top }: Rows): boolean {
  const start = list.getBoundingClientRect().top;
  return [...boxes].some(([row, box]) => Math.abs(row.getBoundingClientRect().top - start - (box.top - top)) > 1);
}

/** Lets the rows slide to their new places. */
export function glide(list: HTMLElement, before: Rows | null, flock?: string): Glide {
  const rows = rowsOf(list);
  if (rows.length > MOST_ROWS) return REST;
  const how = timing('--p-glide');
  const running: Animation[] = [];
  const ghosts: HTMLElement[] = [];
  const animate = (element: HTMLElement, frames: Keyframe[], more: KeyframeAnimationOptions = {}) => {
    const animation = element.animate(frames, { ...how, ...more });
    running.push(animation);
    return animation;
  };
  const height = list.offsetHeight;
  // A list that scrolls by itself keeps its size, and one longer than the window moves nothing that is in sight.
  const pushes = before && height !== before.height && Math.max(height, before.height) <= innerHeight && getComputedStyle(list).overflowY === 'visible';
  if (pushes) {
    list.dataset.gliding = '';
    animate(list, [{ height: `${before.height}px` }, { height: `${height}px` }]).onfinish = () => delete list.dataset.gliding;
  }
  // Measured only now: a list above can still have its old height, and the way of the rows has to begin from there.
  const known = flock ? flocks.get(flock) : undefined;
  const now = rows.map((row) => ({ row, box: row.getBoundingClientRect(), old: before?.boxes.get(row) ?? known?.get(row.dataset.key ?? '') }));
  for (const { row, box, old } of now) {
    if (!isSeen(box) && !(old && isSeen(old))) continue;
    if (!old) {
      if (before) animate(row, [{ opacity: 0 }, { opacity: 1 }]);
    } else if (old.left !== box.left || old.top !== box.top) animate(row, [{ transform: from(old, box) }, { transform: 'none' }]);
  }
  // What comes to its place covers it. Two texts on top of each other cannot be read.
  const fresh = now.filter(({ old }) => !old).map(({ box }) => box);
  const isCovered = (old: DOMRect) => fresh.some((box) => box.top < old.bottom - 1 && box.bottom > old.top + 1 && box.left < old.right && box.right > old.left);
  const gone = [...(before?.boxes ?? [])].filter(([row, box]) => !row.isConnected && !row.inert && isSeen(box) && !isCovered(box) && !isElsewhere(row));
  if (gone.length <= MOST_GHOSTS) {
    for (const [row, old] of gone) {
      const ghost = ghostOf(row);
      list.append(ghost);
      ghosts.push(ghost);
      const { left, top } = ghost.getBoundingClientRect();
      ghost.style.left = `${old.left - left}px`;
      ghost.style.top = `${old.top - top}px`;
      ghost.style.width = `${old.width}px`;
      animate(ghost, [{ opacity: 1 }, { opacity: 0 }], { fill: 'forwards' }).onfinish = () => ghost.remove();
    }
  }
  return {
    isOn: () => running.some((animation) => animation.playState === 'running'),
    end: () => {
      for (const animation of running) animation.cancel();
      for (const ghost of ghosts) ghost.remove();
      delete list.dataset.gliding;
    },
  };
}

/** It did not go away, it is in another list now. */
const isElsewhere = ({ dataset: { key } }: HTMLElement) => key !== undefined && document.querySelector(`[data-key="${CSS.escape(key)}"]`) !== null;

/** Only a picture of a row that has just been taken out of the page. Nobody can find, reach or press it. */
export function ghostOf(row: HTMLElement): HTMLElement {
  const ghost = row.cloneNode(true) as HTMLElement;
  for (const part of [ghost, ...ghost.querySelectorAll<HTMLElement>('[id], [data-key], [data-row]')]) {
    part.removeAttribute('id');
    part.removeAttribute('data-key');
    part.removeAttribute('data-row');
  }
  ghost.classList.add('gone-row');
  ghost.inert = true;
  ghost.setAttribute('aria-hidden', 'true');
  return ghost;
}
