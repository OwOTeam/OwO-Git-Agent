import { useEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { guard } from '../lib/beside';
import { onTrayLeave } from '../lib/trayLeave';
import { listIsOpen } from '../lib/windows';
import { CloseButton } from '../parts/CloseButton';
import { land } from './focus';
import { measureOnce } from './motion';

interface Props<T extends string> {
  /** Which panel is down, or `null`. */
  open: T | null;
  titles: Record<T, string>;
  /** Between the title and the part that scrolls. */
  bar?: ReactNode;
  /** Has a button that saves. Without one, choices are in effect at once. */
  saves: boolean;
  onClose: () => void;
  /** Gets the focus if the button that opened the panel is gone. */
  fallback: RefObject<HTMLElement | null>;
  children: ReactNode;
}

/** Comes down from the top and goes back up. Only one at a time. */
export function Sheet<T extends string>({ open, titles, bar, saves, onClose, fallback, children }: Props<T>) {
  const heading = useRef<HTMLHeadingElement>(null);
  const opener = useRef<Element | null>(null);
  const sheet = useRef<HTMLElement>(null);
  const leaving = useRef({ onClose, saves });
  leaving.current = { onClose, saves };
  const guarded = useRef<ReturnType<typeof guard> | null>(null);
  /** The press on the veil was meant for the panel, not for a list that was open. */
  const meant = useRef(false);
  // While it moves away, the panel still shows what it showed.
  const [last, setLast] = useState<{ title: string; bar: ReactNode; children: ReactNode } | null>(null);
  const now = open ? { title: titles[open], bar, children } : null;
  const content = now ?? last;
  useEffect(() => {
    if (now) setLast(now);
    // Only the switch from open to closed matters.
  }, [open]);

  useEffect(() => {
    if (!open) return;
    opener.current = document.activeElement;
    const watched = (guarded.current = guard(sheet.current!));
    const forget = onTrayLeave(sheet.current!, () => watched.leave(leaving.current));
    heading.current?.focus({ preventScroll: true });
    measureOnce();
    return () => {
      forget();
      watched.stop();
      requestAnimationFrame(() => land([opener.current, fallback.current], true));
    };
  }, [open, fallback]);

  useEffect(() => {
    if (!open) return;
    const listen = (event: KeyboardEvent) => {
      // Escape in a question or a list on top closes only that.
      if (event.key === 'Escape' && !document.querySelector('dialog[open]') && !listIsOpen()) onClose();
    };
    addEventListener('keydown', listen);
    return () => removeEventListener('keydown', listen);
  }, [open, onClose]);

  return (
    <>
      <div
        className="veil"
        hidden={!open}
        onPointerDownCapture={() => {
          meant.current = !listIsOpen();
        }}
        onClick={() => {
          if (meant.current) guarded.current?.leave({ onClose, saves });
        }}
      />
      <section
        ref={sheet}
        className="sheet glass thick raised"
        role="dialog"
        aria-modal="true"
        aria-labelledby="sheet-title"
        hidden={!open}
        inert={!open}
      >
        <div className="sheet-h">
          <h2 id="sheet-title" ref={heading} tabIndex={-1}>
            {content?.title}
          </h2>
          <CloseButton onClick={onClose} />
        </div>
        {content?.bar}
        {content?.children}
      </section>
    </>
  );
}

/** A panel can put its fixed footer after the scrolling body. */
export function SheetBody({ children }: { children: ReactNode }) {
  return <div className="sheet-b scroll stack">{children}</div>;
}
