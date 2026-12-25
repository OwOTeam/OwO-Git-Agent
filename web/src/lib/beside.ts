import { isMoving } from './appearance';

type Field = HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;

/** Looking for something is no work that could be lost. `data-kept` marks what saves itself. */
const FREE = '[type=search], [role=combobox], [data-kept]';
const CHOICE = '[type=checkbox], [type=radio], [type=range], select';

const contentOf = (field: Field) =>
  field instanceof HTMLInputElement && ['checkbox', 'radio'].includes(field.type) ? String(field.checked) : field.value;

export interface Leaving {
  onClose: () => void;
  /** Needs an answer: it warns, it came up by itself, or it is at work. */
  stays?: boolean;
  /** There is a button that saves. Without one, choices are in effect at once. */
  saves?: boolean;
}

/**
 * Decides what a click beside a window does. It closes the window, unless
 * something in it would be lost. Then the window only moves a little, so that
 * one sees that the click has arrived.
 */
export function guard(area: HTMLElement) {
  const before = new Map<Field, string>();
  // What was there before the user did anything. Fields can appear later.
  const note = () => {
    for (const field of area.querySelectorAll<Field>('input, textarea, select')) {
      if (!before.has(field) && !field.matches(FREE)) before.set(field, contentOf(field));
    }
  };
  const signs = ['pointerdown', 'keydown', 'focusin', 'beforeinput'];
  for (const sign of signs) area.addEventListener(sign, note, true);
  const changed = (saves: boolean) =>
    [...before].some(
      ([field, old]) => field.checkVisibility() && (saves || !field.matches(CHOICE)) && contentOf(field) !== old,
    );
  return {
    leave({ onClose, stays = false, saves = false }: Leaving) {
      const busy = area.querySelector('button[aria-busy=true]') !== null;
      if (!stays && !busy && !changed(saves)) onClose();
      else if (isMoving()) area.animate({ scale: [1, 1.015, 1] }, { duration: 200, easing: 'ease-in-out' });
    },
    stop() {
      for (const sign of signs) area.removeEventListener(sign, note, true);
    },
  };
}
