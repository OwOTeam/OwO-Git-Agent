import { useCallback, useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { useCard } from './useCard';

/** Milliseconds. Passing over it opens nothing, and there is time to reach the card. */
const OPEN = 150;
const CLOSE = 250;

interface Trigger {
  onClick: () => void;
  'aria-expanded': boolean;
  'aria-controls'?: string;
  'aria-haspopup': 'dialog';
}

type Props = { label: string; children?: ReactNode } & (
  | { link: ReactNode; trigger?: never }
  | { link?: never; trigger: (props: Trigger) => ReactNode }
);

/**
 * More about a link. It appears when the mouse rests on it or the keyboard
 * comes to it. A finger cannot rest, so its first tap opens the card and the
 * link is followed from there. Without extra content this is just a tip:
 * a tap still activates the button, which shows the same words inline.
 * A trigger with its own controls opens a card that can also be kept open by clicking.
 */
export function HoverCard({ link, label, trigger, children }: Props) {
  const tip = !trigger && children === undefined;
  const [open, setOpen] = useState(false);
  const [pinned, setPinned] = useState(false);
  const id = useId();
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

  const shut = useCallback(() => {
    clearTimeout(timer.current);
    setOpen(false);
    setPinned(false);
  }, []);
  useCard(open, area, card, shut, pinned);

  const onKeys = (event: KeyboardEvent) => {
    if (!open || event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    leaving.current = true;
    area.current?.querySelector<HTMLElement>('a, button')?.focus();
    leaving.current = false;
    shut();
  };
  return (
    <span
      className="hover-card__area"
      ref={area}
      onKeyDown={onKeys}
      onPointerEnter={(event) => event.pointerType === 'mouse' && change(true, open ? 0 : OPEN)}
      onPointerLeave={(event) => {
        const typing = area.current?.querySelector(':focus-visible');
        if (event.pointerType === 'mouse' && !pinned && !typing) change(false, CLOSE);
      }}
      onFocus={(event) => {
        if (leaving.current || !event.target.matches(':focus-visible')) return;
        if (!trigger || open) change(true, tip ? OPEN : 0);
      }}
      onBlur={(event) => !pinned && !event.currentTarget.contains(event.relatedTarget) && change(false)}
      onClickCapture={(event) => {
        if (trigger) return;
        if (tip) return change(false);
        const { pointerType } = event.nativeEvent as globalThis.PointerEvent;
        if (pointerType !== 'touch' || open) return;
        event.preventDefault();
        change(true);
      }}
    >
      {trigger ? trigger({
        onClick: () => {
          if (pinned) return shut();
          setPinned(true);
          change(true);
        },
        'aria-haspopup': 'dialog',
        'aria-expanded': open,
        'aria-controls': open ? id : undefined,
      }) : link}
      {open && (
        <div ref={card} id={trigger ? id : undefined} popover="manual" role={trigger ? 'dialog' : tip ? 'tooltip' : 'group'} aria-label={tip ? undefined : label} className="hover-card">
          {tip ? label : children}
        </div>
      )}
    </span>
  );
}
