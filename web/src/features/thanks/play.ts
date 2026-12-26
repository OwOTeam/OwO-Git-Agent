import { isMoving } from '../../lib/appearance';
import { HUG, LEAVE, PLAY, scoreOf, STAY, type Places, type Spot } from '../../lib/thanks';

/** The drawing is in the measures of the logo. */
const WIDE = 128;
/** Never higher up than this, below the edge of the window. */
const HIGHEST = 84;

/** The star on the button in this place. */
export function starIn(place: HTMLElement): Spot {
  const { left, top, width, height } = (place.querySelector('svg') ?? place).getBoundingClientRect();
  return { x: left + width / 2, y: top + height / 2, size: Math.min(width, height) };
}

/** Everything has to stand still when this is measured. */
function placesOn(stage: HTMLElement, from: Spot): Places {
  const owl = stage.querySelector('svg')!.getBoundingClientRect();
  const { top, height } = stage.getBoundingClientRect();
  const unit = owl.width / WIDE;
  return { from, unit, hug: { x: owl.left + HUG.x * unit, y: owl.top + HUG.y * unit }, top: top + Math.max(HIGHEST, height * 0.2) };
}

/**
 * Plays it once and calls `onEnd`. Without motion, the last picture is there at
 * once, and stays as long as it would have otherwise. Returns what stops it.
 */
export function play(stage: HTMLElement, from: Spot, onEnd: () => void): () => void {
  if (isMoving()) {
    for (const { part, frames } of scoreOf(placesOn(stage, from))) {
      for (const element of stage.querySelectorAll(`[data-part="${part}"]`)) element.animate(frames, { duration: PLAY, fill: 'backwards' });
    }
  }
  // It moves nothing and only measures the time, by the same clock as the others.
  const life = stage.animate(null, { duration: PLAY + STAY });
  life.onfinish = () => {
    if (!isMoving()) return onEnd();
    const away = stage.animate([{ transform: 'none', opacity: 1 }, { transform: 'translateY(160px)', opacity: 0 }], { duration: LEAVE, easing: 'cubic-bezier(.4, 0, 1, 1)', fill: 'forwards' });
    away.onfinish = onEnd;
  };
  return () => {
    for (const one of stage.getAnimations({ subtree: true })) one.cancel();
  };
}
