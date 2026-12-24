import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { desktop, toHex } from '../lib/desktop';

/**
 * The strip along the top of the desktop window: its title, and the place to
 * move it. The buttons on it are drawn by the shell, so that they also work
 * while a question covers the page. Each interface gives it a look of its own.
 */
export function WindowBar() {
  const [title, setTitle] = useState(document.title);
  const bar = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const watch = new MutationObserver(() => setTitle(document.title));
    watch.observe(document.head, { childList: true, characterData: true, subtree: true });
    return () => watch.disconnect();
  }, []);
  useLayoutEffect(() => {
    const paint = () => {
      const { backgroundColor, color } = getComputedStyle(bar.current!);
      desktop?.setColours({ background: toHex(backgroundColor), symbols: toHex(color) });
    };
    paint();
    // The styles of an interface may arrive after the first drawing.
    const timer = setTimeout(paint, 300);
    const watch = new MutationObserver(paint);
    watch.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    return () => {
      clearTimeout(timer);
      watch.disconnect();
    };
  }, []);
  return createPortal(
    <div className="winbar" ref={bar}>
      <img src="/icon.svg" alt="" width={18} height={18} />
      <span className="winbar__title">{title}</span>
    </div>,
    document.body,
  );
}
