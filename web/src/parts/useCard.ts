import { useLayoutEffect, type RefObject } from 'react';
import { pageTop, showOnTop } from '../lib/windows';

const MARGIN = 8;

/**
 * Shows a card above everything else, below what it is about, or above that
 * where there is no room. Moving the page shuts a hover preview, and moves a
 * card the user chose to keep open.
 */
export function useCard(open: boolean, area: RefObject<HTMLElement | null>, card: RefObject<HTMLElement | null>, shut: () => void, pinned = false) {
  useLayoutEffect(() => {
    const box = card.current;
    if (!open || !box) return;
    // In the top layer, so a narrow column does not cut it off.
    showOnTop(box);
    const place = () => {
      const { left, top, bottom } = area.current!.getBoundingClientRect();
      const below = bottom + MARGIN + box.offsetHeight + MARGIN <= innerHeight;
      box.style.left = `${Math.max(MARGIN, Math.min(left, innerWidth - box.offsetWidth - MARGIN))}px`;
      box.style.top = `${Math.max(pageTop() + MARGIN, below ? bottom + MARGIN : top - MARGIN - box.offsetHeight)}px`;
    };
    place();
    const close = (event: Event) => {
      const target = event.target;
      // Text that runs through scrolls, too, and nobody moved anything.
      if (target instanceof HTMLElement && target.dataset.marquee !== undefined) return;
      if (pinned && event.type !== 'pointerdown') return place();
      if (event.type === 'resize' || !(target instanceof Node) || !area.current?.contains(target)) shut();
    };
    addEventListener('pointerdown', close, true);
    addEventListener('scroll', close, true);
    addEventListener('resize', close);
    return () => {
      removeEventListener('pointerdown', close, true);
      removeEventListener('scroll', close, true);
      removeEventListener('resize', close);
    };
  }, [open, area, card, shut, pinned]);
}
