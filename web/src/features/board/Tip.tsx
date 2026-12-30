import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { CodeText } from '../code';
import { useCard } from '../../parts/useCard';
import './talks.css';

/** Milliseconds. Passing over it opens nothing, and there is time to reach the words. */
const OPEN = 300;
const CLOSE = 250;

/** Rows that are one button as a whole. A line of things has a button of its own instead. */
const COVERED = '.actor, .talk-node';

/** The button of the row that a label belongs to. Looking for its id in the whole page would take long for hundreds of rows. */
const buttonOf = (label: Element | null) =>
  label?.closest(`${COVERED}, .actor-thing__line`)?.querySelector<HTMLElement>('button[aria-describedby]')
  ?? label?.closest<HTMLElement>('button')
  ?? null;

/**
 * Explains a label in a row that has one button. The words appear when the
 * mouse rests on the label or the keyboard comes to that button. A screen
 * reader reads them with the button, which has `aria-describedby` with this id.
 */
export function Tip({ id, text, children }: { id?: string; text: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const [ownFocus, setOwnFocus] = useState(false);
  const area = useRef<HTMLSpanElement>(null);
  const words = useRef<HTMLSpanElement>(null);
  const timer = useRef(0);
  const change = useCallback((value: boolean, after = 0) => {
    clearTimeout(timer.current);
    if (after) timer.current = window.setTimeout(() => setOpen(value), after);
    else setOpen(value);
  }, []);
  const shut = useCallback(() => change(false), [change]);
  useEffect(() => () => clearTimeout(timer.current), []);
  useCard(open, area, words, shut);

  useEffect(() => {
    const button = buttonOf(area.current);
    setOwnFocus(!button);
    if (!button) return;
    const come = ({ relatedTarget: from }: FocusEvent) => {
      // A window that closes gives the focus back. Nobody has asked for the words then.
      const isNext = from instanceof Element && from.closest('dialog') === button.closest('dialog');
      // Until then, the list has scrolled to its place.
      if (isNext && button.matches(':focus-visible')) change(true, OPEN);
    };
    button.addEventListener('focus', come);
    button.addEventListener('blur', shut);
    return () => {
      button.removeEventListener('focus', come);
      button.removeEventListener('blur', shut);
    };
  }, [change, shut]);

  useEffect(() => {
    if (!open) return;
    const onKeys = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      // Under the mouse only, the key is meant for something else as well.
      const host = buttonOf(area.current) ?? area.current;
      if (document.activeElement === host) {
        event.preventDefault();
        event.stopPropagation();
      }
      shut();
    };
    document.addEventListener('keydown', onKeys, true);
    return () => document.removeEventListener('keydown', onKeys, true);
  }, [open, shut]);

  return (
    <span
      className="tip"
      id={id}
      ref={area}
      tabIndex={ownFocus ? 0 : undefined}
      onFocus={(event) => ownFocus && event.target === event.currentTarget && event.currentTarget.matches(':focus-visible') && change(true, OPEN)}
      onBlur={() => ownFocus && shut()}
      onPointerEnter={(event) => event.pointerType === 'mouse' && change(true, open ? 0 : OPEN)}
      onPointerLeave={(event) => event.pointerType === 'mouse' && change(false, CLOSE)}
      onClick={(event) => {
        if (words.current?.contains(event.target as Node) || !area.current?.closest(COVERED)) return;
        // It lies on the button that covers the whole row, and must not be a hole in it.
        // Whatever opens gives the focus back to that button when it closes.
        const button = buttonOf(area.current);
        button?.focus();
        shut();
        button?.click();
      }}
    >
      {children}
      {open && (
        // It stands in the page already, for everybody who cannot see it.
        <span ref={words} popover="manual" aria-hidden className="hover-card tip__words">
          <CodeText text={text} />
        </span>
      )}
    </span>
  );
}
