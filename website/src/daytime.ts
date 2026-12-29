import type { Sky } from './scene/daylight';
import { isCalm, the } from './texts';

declare global { interface Window { daytime: { at(): Sky; kept(): Sky | null; wear(sky: Sky): void } } }
const root = document.documentElement;

export const skyNow = () => root.dataset.sky as Sky;
export const isDark = () => root.dataset.theme === 'dark';

/** The hour chooses sky and theme, until the visitor does. `changed` hears of every other sky. */
export function daytime(changed: () => void) {
  const box = the('#skies'), clock = window.daytime;
  let held: Sky | null = null, chosen = 'auto';
  function wear(choice: string, isChosen = false) {
    if (isChosen) try { if (choice === 'auto') localStorage.removeItem('sky'); else localStorage.setItem('sky', choice); } catch { /* It then lasts until the page is closed. */ }
    chosen = choice;
    const sky = held ?? (choice === 'auto' ? clock.at() : choice as Sky);
    for (const b of box.querySelectorAll('button')) b.setAttribute('aria-checked', String(b.value === choice));
    if (sky === skyNow()) return;
    const change = () => { clock.wear(sky); changed(); };
    if (isCalm || !document.startViewTransition) change(); else document.startViewTransition(change);
  }
  box.addEventListener('click', (e) => { const b = (e.target as Element).closest('button'); if (b) { box.hidePopover(); wear(b.value, true); } });
  wear(clock.kept() ?? 'auto');
  setInterval(() => { if (chosen === 'auto') wear('auto'); }, 60_000);
  /** Another sky for a while, such as the night of the fireworks. */
  return { hold(sky: Sky | null) { held = sky; wear(chosen); } };
}
