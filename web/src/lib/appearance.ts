import { useSyncExternalStore } from 'react';
import type { Motion, Theme } from '../api/types';

// `public/theme-init.js` uses the same keys before the first paint.
const THEME = 'owo-theme';
const MOTION = 'owo-motion';
// Only here: an older version would not read settings with a new field (ADR-0059).
const LAMPS = 'owo-lamps';
const TINT = 'owo-tint';

const root = document.documentElement;
const dark = matchMedia('(prefers-color-scheme: dark)');
const still = matchMedia('(prefers-reduced-motion: reduce)');
const solid = matchMedia('(prefers-reduced-transparency: reduce)');

let theme: Theme = 'system';
let motion: Motion = 'system';
let slow = false;
/** Where the slider for glass stands without a choice, in percent. The same number is `--tinted` in `tokens.css`. */
const USUAL_TINT = 30;
const tintOf = (kept: string | null) => (kept !== null && /^\d{1,3}$/.test(kept) ? Math.min(100, Number(kept)) : USUAL_TINT);
let tint = tintOf(localStorage.getItem(TINT));
let stillLamps = localStorage.getItem(LAMPS) === 'still';
const listeners = new Set<() => void>();

/**
 * Writes the result to `data-theme`, `data-motion` and `data-glass`. Styles
 * and scripts read only these three.
 */
function show() {
  root.dataset.theme = theme === 'system' ? (dark.matches ? 'dark' : 'light') : theme;
  root.dataset.motion = motion === 'off' || (motion === 'system' && still.matches) ? 'off' : 'on';
  const flat = motion === 'off' || solid.matches || (slow && motion !== 'on');
  root.dataset.glass = flat ? 'off' : 'on';
  root.style.setProperty('--tinted', String(tint / 100));
  for (const listener of listeners) listener();
}

// The desktop can switch between day and night while the window is open.
for (const query of [dark, still, solid]) query.addEventListener('change', show);

// Other windows of this program follow.
addEventListener('storage', (event) => {
  if (event.key === THEME) theme = (event.newValue ?? 'system') as Theme;
  else if (event.key === MOTION) motion = (event.newValue ?? 'system') as Motion;
  else if (event.key === TINT) tint = tintOf(event.newValue);
  else if (event.key === LAMPS) stillLamps = event.newValue === 'still';
  else return;
  show();
});

export function applyAppearance(next: { theme: Theme; motion: Motion }) {
  ({ theme, motion } = next);
  localStorage.setItem(THEME, theme);
  localStorage.setItem(MOTION, motion);
  show();
}

/** See-through surfaces cost too much on this computer. */
export function giveUpGlass() {
  slow = true;
  show();
}

export const isMoving = () => root.dataset.motion === 'on';

/** Tells when the program or the system changes any of it. */
export function onAppearance(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** For what is drawn anew when motion is switched on or off meanwhile. */
export const useMotionIsOn = () => useSyncExternalStore(onAppearance, isMoving);

/** What the user chose for the lamps in the list of projects, whatever the motion of the rest. */
export const lampsMayMove = () => !stillLamps;

export function letLampsMove(on: boolean) {
  stillLamps = !on;
  if (on) localStorage.removeItem(LAMPS);
  else localStorage.setItem(LAMPS, 'still');
  show();
}

/** How much colour the glass has, in percent: 0 is as clear as it can be with words that stay easy to read. */
export const glassTint = () => tint;

export const glassIsOn = () => root.dataset.glass === 'on';

/** Why there is none, or `null`. */
export const glassIsOff = () => (glassIsOn() ? null : motion === 'off' ? 'motion' : solid.matches ? 'system' : 'slow');

export function tintGlass(percent: number) {
  tint = percent;
  localStorage.setItem(TINT, String(percent));
  show();
}
