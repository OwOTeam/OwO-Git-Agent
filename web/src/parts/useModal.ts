import { useEffect, useRef, type SyntheticEvent } from 'react';
import { guard, type Leaving } from '../lib/beside';
import { onTrayLeave } from '../lib/trayLeave';
import { listIsOpen, pageTop, showWindow } from '../lib/windows';

/**
 * What every window on top of the page does: it keeps the focus inside, closes
 * on Escape and on a click beside it, and gives the focus back. The result
 * belongs on the `<dialog>`.
 */
export function useModal(leaving: Leaving) {
  const ref = useRef<HTMLDialogElement>(null);
  const now = useRef(leaving);
  useEffect(() => {
    now.current = leaving;
  });
  useEffect(() => {
    const dialog = ref.current!;
    const before = document.activeElement;
    const guarded = guard(dialog);
    const close = showWindow(dialog);
    const forget = onTrayLeave(dialog, () => guarded.leave(now.current));
    // React's `autoFocus` runs before the dialog is open and has no effect.
    // The mark can also be around a button.
    const wanted = dialog.querySelector<HTMLElement>('[data-focus]:is(button, input, select, textarea, a, [tabindex]), [data-focus] button');
    (wanted ?? dialog.querySelector<HTMLElement>('h2[tabindex]'))?.focus();

    // The dialog itself is hit beside it, but also between its parts.
    const isBeside = ({ target, button, clientX: x, clientY: y }: MouseEvent) => {
      const { left, right, top, bottom } = dialog.getBoundingClientRect();
      return target === dialog && button === 0 && y >= pageTop() && (x < left || x > right || y < top || y > bottom);
    };
    let began = false;
    // Whoever marks text and lets go outside did not click beside it. And with
    // a menu or list open, the click only closes that.
    const onDown = (event: PointerEvent) => {
      began = isBeside(event) && !listIsOpen();
    };
    const onClick = (event: MouseEvent) => {
      if (began && isBeside(event)) guarded.leave(now.current);
      began = false;
    };
    addEventListener('pointerdown', onDown, true);
    dialog.addEventListener('click', onClick);
    return () => {
      removeEventListener('pointerdown', onDown, true);
      dialog.removeEventListener('click', onClick);
      forget();
      guarded.stop();
      close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  return {
    ref,
    onCancel: (event: SyntheticEvent<HTMLDialogElement>) => {
      event.preventDefault();
      // Another dialog in this one closes only itself.
      if (event.target === event.currentTarget) leaving.onClose();
    },
  };
}
