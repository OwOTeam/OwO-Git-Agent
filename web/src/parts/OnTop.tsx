import { Children, useLayoutEffect, useRef, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { contentTop, onBarsChanged, openPanel, showOnTop, useTopWindow } from '../lib/windows';
import { Gliding } from './Gliding';

/** Between the messages and whatever is above them. */
const GAP = 8;

/**
 * Messages, above every window. While one is open, the browser blocks
 * everything outside of it, so this moves into it. As a popover, it is still
 * placed and cut off by the screen, and not by the window.
 */
export function OnTop({ children }: { children: ReactNode }) {
  const top = useTopWindow();
  const box = <Box>{children}</Box>;
  return top ? createPortal(box, top) : box;
}

/**
 * Always at the top on the right, below the bars. The owner wants to know
 * where to look, so it stays there while something is shown, whatever changes
 * around it. Only the button that closes a window comes first.
 */
function Box({ children }: { children: ReactNode }) {
  const element = useRef<HTMLElement>(null);
  const shown = Children.count(children) > 0;
  useLayoutEffect(() => {
    showOnTop(element.current);
  }, []);
  // Before it is painted, and again if the screen has another size. Also while
  // it is empty: it must not lie on the strip that moves the window.
  useLayoutEffect(() => {
    const box = element.current;
    if (!box) return;
    const place = () => {
      box.style.top = `${topOf(box)}px`;
    };
    place();
    // A window that grows, or one more message, can bring the two together.
    const watch = new ResizeObserver(() => covers(box, box.offsetTop) && place());
    const around = box.closest('dialog') ?? openPanel();
    watch.observe(box);
    if (around) watch.observe(around);
    addEventListener('resize', place);
    // The first message can come before the bars, or before their tabs need a second line.
    const forget = onBarsChanged(() => box.offsetTop < contentTop() && place());
    return () => {
      forget();
      watch.disconnect();
      removeEventListener('resize', place);
    };
  }, [shown]);
  return (
    // No `div`: windows arrange those that are directly in them.
    <Gliding as="section" always box={element} popover="manual" className="on-top">
      {children}
    </Gliding>
  );
}

function topOf(box: HTMLElement): number {
  const top = contentTop() + GAP;
  const close = covers(box, top);
  return close ? close.bottom + GAP : top;
}

/** The button that closes the window, if the messages would lie on it from `top` on. */
function covers(box: HTMLElement, top: number) {
  const around = box.closest('dialog') ?? openPanel();
  const button = around?.querySelector<HTMLElement>('[data-close]');
  if (!button) return null;
  const close = restingPlace(button);
  const meets = close.right > box.offsetLeft && close.bottom + GAP > top && close.top < top + box.offsetHeight + GAP;
  return meets ? close : null;
}

/** Where something is when its window has come to rest. While it flies in, the browser would name another place. */
function restingPlace(element: HTMLElement) {
  let [left, top] = [0, 0];
  for (let part: Element | null = element; part instanceof HTMLElement; part = part.offsetParent) {
    left += part.offsetLeft + (part === element ? 0 : part.clientLeft);
    top += part.offsetTop + (part === element ? 0 : part.clientTop);
  }
  return { top, right: left + element.offsetWidth, bottom: top + element.offsetHeight };
}
