import { useEffect, useRef, useState, type ReactNode } from 'react';
import './guide.css';

interface Props {
  /** Inspect the opener just once, before the window takes focus. */
  from: (opener: Element | null) => boolean;
  label: string;
  children: ReactNode;
}

/** A shortcut into a long settings page. The card may only appear after a request. */
export function SettingsTarget({ from, label, children }: Props) {
  const [wanted] = useState(() => from(document.activeElement));
  const target = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const area = target.current;
    if (!area) return;
    let timer: ReturnType<typeof setTimeout>;
    const ready = new ResizeObserver(() => {
      if (!area.offsetHeight) return;
      ready.disconnect();
      area.focus({ preventScroll: true });
      area.scrollIntoView({ block: 'start' });
      area.classList.add('settings-target');
      timer = setTimeout(() => area.classList.remove('settings-target'), 1800);
    });
    ready.observe(area);
    return () => {
      ready.disconnect();
      clearTimeout(timer);
    };
  }, []);
  return wanted ? (
    <div ref={target} tabIndex={-1} role="region" aria-label={label}>{children}</div>
  ) : children;
}
