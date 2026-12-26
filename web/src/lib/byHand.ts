import { isMoving } from './appearance';

/**
 * Things only glide when somebody has just clicked: then something changes in
 * front of their eyes. What they type, what a held key moves, and what arrives
 * by itself is there at once, because a transition would only make it slower.
 */

/** Whatever answers a click later than this, in milliseconds, is news of its own. */
const WHILE = 2_000;
/** A key changes the value of a list or a switch in the same moment. */
const SAME = 100;

export interface Hand {
  /** When somebody clicked, or -Infinity if they did something else since then. */
  clicked: number;
  keyed: number;
}

export const IDLE: Hand = { clicked: -Infinity, keyed: -Infinity };

export interface Deed {
  type: string;
  isTrusted: boolean;
  key?: string;
  repeat?: boolean;
  /** Ctrl, Alt or Cmd: a shortcut. */
  isShortcut?: boolean;
  /** It goes to a field in which text is written. */
  isText?: boolean;
}

/** What is known after somebody did something. */
export function after(hand: Hand, deed: Deed, now: number): Hand {
  switch (deed.type) {
    // A shortcut can press a button for the user. That is no click.
    case 'click':
      return deed.isTrusted ? { ...hand, clicked: now } : hand;
    // Perhaps something is dragged from here on. If not, a click follows.
    case 'pointerdown':
      return { ...hand, clicked: -Infinity };
    case 'keydown': {
      const presses = (deed.key === 'Enter' || deed.key === ' ') && !deed.repeat && !deed.isShortcut && !deed.isText;
      return { clicked: presses ? now : -Infinity, keyed: now };
    }
    // Chosen from the list of a field with the mouse. The arrow keys do the same without a list.
    case 'change':
      return deed.isText || now - hand.keyed < SAME ? hand : { ...hand, clicked: now };
    default:
      return hand;
  }
}

let hand = IDLE;

const isText = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  (target.isContentEditable || target.matches('textarea, input:not([type=checkbox], [type=radio], [type=range], [type=color], [type=button], [type=submit])'));

/** Notices what somebody does, before anything else answers it. */
export function watchHands(): () => void {
  const note = (event: Event) => {
    const { key, repeat, ctrlKey, altKey, metaKey } = event as KeyboardEvent;
    const deed = { type: event.type, isTrusted: event.isTrusted, key, repeat, isShortcut: ctrlKey || altKey || metaKey, isText: isText(event.target) };
    hand = after(hand, deed, performance.now());
  };
  const kinds = ['click', 'pointerdown', 'keydown', 'change'];
  for (const kind of kinds) addEventListener(kind, note, true);
  return () => {
    for (const kind of kinds) removeEventListener(kind, note, true);
  };
}

/** What changes now is the answer to a click, and motion is switched on. */
export const mayGlide = () => isMoving() && performance.now() - hand.clicked < WHILE;

/** The last thing somebody did was a click, however long the answer took. */
export const isAwaited = () => isMoving() && hand.clicked > -Infinity;

const css = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** The durations belong to each interface, see its `tokens.css`. */
export const timing = (name: '--p-unfold' | '--p-glide' | '--p-time'): { duration: number; easing: string } => ({
  duration: Number.parseFloat(css(name)) || 0,
  easing: css('--p-ease') || 'ease',
});
