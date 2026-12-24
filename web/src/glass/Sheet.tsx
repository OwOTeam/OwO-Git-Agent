import { X } from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { useI18n } from '../i18n';
import { land } from './focus';
import { IconBtn } from './kit';
import { measureOnce } from './motion';

interface Props<T extends string> {
  /** Which panel is down, or `null`. */
  open: T | null;
  titles: Record<T, string>;
  /** Between the title and the part that scrolls. */
  bar?: ReactNode;
  onClose: () => void;
  /** Gets the focus if the button that opened the panel is gone. */
  fallback: RefObject<HTMLElement | null>;
  children: ReactNode;
}

/** Comes down from the top and goes back up. Only one at a time. */
export function Sheet<T extends string>({ open, titles, bar, onClose, fallback, children }: Props<T>) {
  const { t } = useI18n();
  const heading = useRef<HTMLHeadingElement>(null);
  const opener = useRef<Element | null>(null);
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
    heading.current?.focus({ preventScroll: true });
    measureOnce();
    return () => {
      requestAnimationFrame(() => land([opener.current, fallback.current], true));
    };
  }, [open, fallback]);

  useEffect(() => {
    if (!open) return;
    const listen = (event: KeyboardEvent) => {
      // Escape in a question on top answers only that question.
      if (event.key === 'Escape' && !document.querySelector('dialog[open]')) onClose();
    };
    addEventListener('keydown', listen);
    return () => removeEventListener('keydown', listen);
  }, [open, onClose]);

  return (
    <>
      <div className="veil" hidden={!open} onClick={onClose} />
      <section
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
          <IconBtn icon={X} label={t('common.close')} onClick={onClose} />
        </div>
        {content?.bar}
        <div className="sheet-b scroll stack">{content?.children}</div>
      </section>
    </>
  );
}
