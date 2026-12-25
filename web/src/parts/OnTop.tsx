import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { showOnTop, useTopWindow } from '../lib/windows';
import { useFreePlace } from './useFreePlace';

/**
 * Shown above every window. While one is open, the browser blocks everything
 * outside of it, so this moves into it. As a popover, it is still placed and
 * cut off by the screen, and not by the window. It moves aside for buttons.
 */
export function OnTop({ className, children }: { className: string; children: ReactNode }) {
  const top = useTopWindow();
  const box = <Box className={className}>{children}</Box>;
  return top ? createPortal(box, top) : box;
}

function Box({ className, children }: { className: string; children: ReactNode }) {
  const element = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    showOnTop(element.current);
  }, []);
  useFreePlace(element);
  return (
    // No `div`: windows arrange those that are directly in them.
    <section ref={element} popover="manual" className={`on-top ${className}`}>
      {children}
    </section>
  );
}
