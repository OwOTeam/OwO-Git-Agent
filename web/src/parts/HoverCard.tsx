import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { pageTop, showOnTop } from '../lib/windows';

const MARGIN = 8;
/** Milliseconds. Passing over it opens nothing, and there is time to reach the card. */
const OPEN = 150;
const CLOSE = 250;

/**
 * More about a link. It appears when the mouse rests on it or the keyboard
 * comes to it. A finger cannot rest, so its first tap opens the card and the
 * link is followed from there.
 */
export function HoverCard({ link, label, children }: { link: ReactNode; label: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const area = useRef<HTMLSpanElement>(null);
  const card = useRef<HTMLDivElement>(null);
  const timer = useRef(0);
  /** Set while Escape gives the focus back, which must not open it again. */
  const leaving = useRef(false);

  const change = (value: boolean, after = 0) => {
    clearTimeout(timer.current);
    if (after) timer.current = window.setTimeout(() => setOpen(value), after);
    else setOpen(value);
  };
  useEffect(() => () => clearTimeout(timer.current), []);

  useLayoutEffect(() => {
    const box = card.current;
    if (!open || !box) return;
    // In the top layer, so a narrow column does not cut it off.
    showOnTop(box);
    const { left, top, bottom } = area.current!.getBoundingClientRect();
    const below = bottom + MARGIN + box.offsetHeight + MARGIN <= innerHeight;
    box.style.left = `${Math.max(MARGIN, Math.min(left, innerWidth - box.offsetWidth - MARGIN))}px`;
    box.style.top = `${Math.max(pageTop() + MARGIN, below ? bottom + MARGIN : top - MARGIN - box.offsetHeight)}px`;
    const close = (event: Event) => {
      const target = event.target;
      // Text that runs through scrolls, too, and nobody moved anything.
      if (target instanceof HTMLElement && target.dataset.marquee !== undefined) return;
      if (event.type === 'resize' || !(target instanceof Node) || !area.current?.contains(target)) setOpen(false);
    };
    addEventListener('pointerdown', close, true);
    addEventListener('scroll', close, true);
    addEventListener('resize', close);
    return () => {
      removeEventListener('pointerdown', close, true);
      removeEventListener('scroll', close, true);
      removeEventListener('resize', close);
    };
  }, [open]);

  const onKeys = (event: KeyboardEvent) => {
    if (!open || event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    leaving.current = true;
    area.current?.querySelector('a')?.focus();
    leaving.current = false;
    change(false);
  };
  return (
    <span
      className="hover-card__area"
      ref={area}
      onKeyDown={onKeys}
      onPointerEnter={(event) => event.pointerType === 'mouse' && change(true, open ? 0 : OPEN)}
      onPointerLeave={(event) => {
        const typing = area.current?.querySelector(':focus-visible');
        if (event.pointerType === 'mouse' && !typing) change(false, CLOSE);
      }}
      onFocus={(event) => !leaving.current && event.target.matches(':focus-visible') && change(true)}
      onBlur={(event) => !event.currentTarget.contains(event.relatedTarget) && change(false)}
      onClickCapture={(event) => {
        const { pointerType } = event.nativeEvent as globalThis.PointerEvent;
        if (pointerType !== 'touch' || open) return;
        event.preventDefault();
        change(true);
      }}
    >
      {link}
      {open && (
        <div ref={card} popover="manual" role="group" aria-label={label} className="hover-card">
          {children}
        </div>
      )}
    </span>
  );
}
