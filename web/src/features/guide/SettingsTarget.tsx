import { useState, type ReactNode } from 'react';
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
  return wanted ? (
    <div ref={revealSetting} tabIndex={-1} role="region" aria-label={label}>{children}</div>
  ) : children;
}

/** A ref for both the card and an individual row that may arrive later. */
export function revealSetting(area: HTMLElement | null) {
  if (!area) return;
  let timer: ReturnType<typeof setTimeout>;
  const ready = new ResizeObserver(() => {
    if (!area.offsetHeight) return;
    ready.disconnect();
    area.focus({ preventScroll: true });
    area.scrollIntoView({ block: area.matches('li') ? 'center' : 'start' });
    area.classList.add('settings-target');
    timer = setTimeout(() => area.classList.remove('settings-target'), 1800);
  });
  ready.observe(area);
  return () => {
    ready.disconnect();
    clearTimeout(timer);
    area.classList.remove('settings-target');
  };
}
