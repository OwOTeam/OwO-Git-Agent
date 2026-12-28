import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { useCard } from './useCard';

/** Milliseconds. Passing over it opens nothing, and there is time to reach the card. */
const OPEN = 150;
const CLOSE = 250;

/**
 * More about a link. It appears when the mouse rests on it or the keyboard
 * comes to it. A finger cannot rest, so its first tap opens the card and the
 * link is followed from there. Without extra content this is just a tip:
 * a tap still activates the button, which shows the same words inline.
 */
export function HoverCard({ link, label, children }: { link: ReactNode; label: string; children?: ReactNode }) {
  const tip = children === undefined;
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

  const shut = useCallback(() => setOpen(false), []);
  useCard(open, area, card, shut);

  const onKeys = (event: KeyboardEvent) => {
    if (!open || event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    leaving.current = true;
    area.current?.querySelector<HTMLElement>('a, button')?.focus();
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
      onFocus={(event) => !leaving.current && event.target.matches(':focus-visible') && change(true, tip ? OPEN : 0)}
      onBlur={(event) => !event.currentTarget.contains(event.relatedTarget) && change(false)}
      onClickCapture={(event) => {
        if (tip) return change(false);
        const { pointerType } = event.nativeEvent as globalThis.PointerEvent;
        if (pointerType !== 'touch' || open) return;
        event.preventDefault();
        change(true);
      }}
    >
      {link}
      {open && (
        <div ref={card} popover="manual" role={tip ? 'tooltip' : 'group'} aria-label={tip ? undefined : label} className="hover-card">
          {tip ? label : children}
        </div>
      )}
    </span>
  );
}
