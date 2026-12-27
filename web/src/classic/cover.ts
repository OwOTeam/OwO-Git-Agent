import { useEffect } from 'react';
import { useTrayCover } from '../lib/trayLeave';

const find = (selector: string) => document.querySelector<HTMLElement>(selector);

/**
 * For something that lies over the page, such as the project list on a narrow
 * screen. It gets the focus, Escape closes it, and the button that opened it
 * gets the focus back. That button is looked up, because it can be another one
 * by then: choosing a project replaces everything beside the list.
 */
export function useCover(covers: boolean, panel: string, opener: string, onClose: () => void) {
  useTrayCover(covers, onClose);
  useEffect(() => {
    if (!covers) return;
    (find(`${panel} textarea`) ?? find(panel))?.focus({ preventScroll: true });
    const listen = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.isComposing) return;
      // In a question on top, or in what is still in use beside it, Escape
      // means something else.
      if (!find('dialog[open]') && !document.activeElement?.closest('.project__main')) onClose();
    };
    addEventListener('keydown', listen);
    return () => {
      removeEventListener('keydown', listen);
      // Still there if only the window got wider. Then nobody is interrupted.
      requestAnimationFrame(() => {
        if (!find(panel)) find(opener)?.focus();
      });
    };
    // Closing means the same each time, so only `covers` matters.
  }, [covers]);
}
