import { useEffect, useRef, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { useTopWindow } from '../lib/windows';

/**
 * Shown above every window. While one is open, the browser blocks everything
 * outside of it, so this moves into it. As a popover, it is still placed and
 * cut off by the screen, and not by the window.
 */
export function OnTop({ className, children }: { className: string; children: ReactNode }) {
  const top = useTopWindow();
  const box = <Box className={className}>{children}</Box>;
  return top ? createPortal(box, top) : box;
}

function Box({ className, children }: { className: string; children: ReactNode }) {
  const element = useRef<HTMLElement>(null);
  useEffect(() => {
    element.current?.showPopover();
  }, []);
  return (
    // No `div`: windows arrange those that are directly in them.
    <section ref={element} popover="manual" className={`on-top ${className}`}>
      {children}
    </section>
  );
}
