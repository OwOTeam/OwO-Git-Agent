import { isMoving } from './appearance';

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
