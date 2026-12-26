import { useSyncExternalStore } from 'react';
import type { Motion, Theme } from '../api/types';

// `public/theme-init.js` uses the same keys before the first paint.
const THEME = 'owo-theme';
const MOTION = 'owo-motion';
// Only here: an older version would not read settings with a new field (ADR-0059).
const LAMPS = 'owo-lamps';

const root = document.documentElement;
const dark = matchMedia('(prefers-color-scheme: dark)');
const still = matchMedia('(prefers-reduced-motion: reduce)');
const solid = matchMedia('(prefers-reduced-transparency: reduce)');

let theme: Theme = 'system';
let motion: Motion = 'system';
let slow = false;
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
  for (const listener of listeners) listener();
}

// The desktop can switch between day and night while the window is open.
for (const query of [dark, still, solid]) query.addEventListener('change', show);

// Other windows of this program follow.
addEventListener('storage', (event) => {
  if (event.key === THEME) theme = (event.newValue ?? 'system') as Theme;
  else if (event.key === MOTION) motion = (event.newValue ?? 'system') as Motion;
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

export function onAppearance(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** The same for what is drawn anew when motion is switched on or off meanwhile. */
export const useMotionIsOn = () => useSyncExternalStore(onAppearance, isMoving);

/** Tells when movement is turned on or off, by the program or by the system. */
export function onMotion(run: () => void) {
  const watch = new MutationObserver(run);
  watch.observe(root, { attributeFilter: ['data-motion'] });
  return () => watch.disconnect();
}

/** What the user chose for the lamps in the list of projects, whatever the motion of the rest. */
export const lampsMayMove = () => !stillLamps;

export function letLampsMove(on: boolean) {
  stillLamps = !on;
  if (on) localStorage.removeItem(LAMPS);
  else localStorage.setItem(LAMPS, 'still');
  show();
}
