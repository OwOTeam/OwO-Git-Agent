import { isMoving } from './appearance';
import { shapeOf, type Place } from './glassShape';
import { showOnTop } from './windows';

/** An interface whose menus are made of glass sets `--p-liquid`. The other one only fades them in. */
export const isLiquid = () => getComputedStyle(document.documentElement).getPropertyValue('--p-liquid').trim() === '1';

/** Room around a menu for its shadow, which the last picture must not cut. */
const AROUND = 90;

const css = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** The same piece of glass, from the shape of the button to that of the menu or back. */
function shape(menu: HTMLElement, from: Place, back: boolean) {
  const frames = [{ clipPath: shapeOf(menu.getBoundingClientRect(), from) }, { clipPath: `inset(${-AROUND}px round ${css('--p-radius-float')})` }];
  const words = [{ opacity: 0 }, { opacity: 1 }];
  if (back) {
    frames.reverse();
    words.reverse();
  }
  for (const part of menu.children) part.animate(words, { duration: back ? 90 : 220, delay: back ? 0 : 60, easing: 'ease', fill: 'both' });
  return menu.animate(frames, back ? { duration: 180, easing: css('--in'), fill: 'both' } : { duration: 380, easing: css('--spring'), fill: 'backwards' });
}

/** Lets a menu that has just been shown come out of the button. */
export function grow(menu: HTMLElement, from: Place) {
  if (isMoving() && isLiquid()) shape(menu, from, false);
}

/**
 * Lets it go back while it is taken out of the page. What moves is a picture:
 * nobody can click it, and it is not read aloud.
 */
export function shrink(menu: HTMLElement, from: Place) {
  if (!isMoving() || !isLiquid() || !menu.isConnected || !menu.matches(':popover-open')) return;
  const picture = menu.cloneNode(true) as HTMLElement;
  picture.inert = true;
  picture.ariaHidden = 'true';
  picture.dataset.leaving = '';
  for (const part of [picture, ...picture.querySelectorAll('[id], [role]')]) {
    part.removeAttribute('id');
    part.removeAttribute('role');
  }
  const place = menu.getBoundingClientRect();
  picture.style.inset = `${place.top}px auto auto ${place.left}px`;
  picture.style.width = `${place.width}px`;
  menu.parentElement!.append(picture);
  showOnTop(picture);
  const gone = () => picture.remove();
  shape(picture, from, true).finished.then(gone, gone);
}
