import { useLayoutEffect, useRef, type RefObject } from 'react';

/** Between the question and the box below it. */
const GAP = 12;
/** So near to the end counts as being there. */
const END = 40;

/** What scrolls around an element. */
function areaOf(element: HTMLElement): HTMLElement {
  for (let at = element.parentElement; at; at = at.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(at).overflowY)) return at;
  }
  return document.documentElement;
}

const isAtEnd = (area: HTMLElement) => area.scrollHeight - area.scrollTop - area.clientHeight < END;

/**
 * The box for the next words lies on the end of a conversation. Whatever gets
 * the focus with the keyboard comes out from behind it: browsers take what is
 * behind it for visible. A new question of the agent comes fully into sight, but only for somebody
 * who is at the end anyway: whoever reads further up is left alone.
 */
export function useQuestionInSight(view: RefObject<HTMLElement | null>, question: string | null) {
  // Shared by all questions: the next one follows when nobody has scrolled away from the one before.
  const follows = useRef<{ area: HTMLElement; isOn: boolean; top: number } | null>(null);
  useLayoutEffect(() => {
    const area = areaOf(view.current!);
    const state = { area, isOn: isAtEnd(area), top: area.scrollTop };
    follows.current = state;
    const box = view.current!.querySelector<HTMLElement>('.task-say');
    const target = area === document.documentElement ? window : area;
    const scrolled = () => {
      // What `show` did is not the user.
      if (Math.abs(area.scrollTop - state.top) > 2) state.isOn = isAtEnd(area);
      state.top = area.scrollTop;
    };
    const focused = ({ target: one }: FocusEvent) => {
      if (!box || !(one instanceof HTMLElement) || box.contains(one) || !one.matches(':focus-visible')) return;
      const below = one.getBoundingClientRect().bottom - (box.getBoundingClientRect().top - GAP);
      if (below > 0) area.scrollTop += below;
    };
    const course = view.current!;
    course.addEventListener('focusin', focused);
    target.addEventListener('scroll', scrolled, { passive: true });
    return () => {
      course.removeEventListener('focusin', focused);
      target.removeEventListener('scroll', scrolled);
    };
  }, [view]);

  useLayoutEffect(() => {
    const state = follows.current!;
    const asks = view.current!.querySelector<HTMLElement>('[data-asks]');
    const box = view.current!.querySelector<HTMLElement>('.task-say');
    if (!question || !asks || !box || !state.isOn) return;
    const { area } = state;
    const show = () => {
      if (!state.isOn) return;
      const [one, around] = [asks.getBoundingClientRect(), area.getBoundingClientRect()];
      const top = Math.max(0, around.top) + (parseFloat(getComputedStyle(area).scrollPaddingTop) || GAP);
      const below = one.bottom - (box.getBoundingClientRect().top - GAP);
      const above = one.top - top;
      // If there is no room for all of it, the buttons at its end count.
      const by = below > 0 ? below : above < 0 ? Math.max(above, below) : 0;
      if (!by) return;
      area.scrollTop += by;
      state.top = area.scrollTop;
    };
    // The preview in it arrives in steps, and the box grows with its words.
    const watch = new ResizeObserver(show);
    watch.observe(asks);
    watch.observe(box);
    show();
    // Whoever does something in it decides about the place from then on.
    const stop = () => watch.disconnect();
    for (const deed of ['pointerdown', 'wheel', 'keydown']) asks.addEventListener(deed, stop, { passive: true });
    return () => {
      stop();
      for (const deed of ['pointerdown', 'wheel', 'keydown']) asks.removeEventListener(deed, stop);
    };
  }, [view, question]);
}
