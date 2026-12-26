import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { say } from '../src/lib/say';
import { showWindow } from '../src/lib/windows';

/** Just enough of a page: it knows what lies in what. */
class Part {
  parent: Part | null = null;
  textContent = '';
  open = false;
  constructor(readonly isPage = false) {}
  get isConnected(): boolean {
    return this.isPage || (this.parent?.isConnected ?? false);
  }
  append(part: Part) {
    part.parent = this;
  }
  remove() {
    this.parent = null;
  }
  setAttribute() {}
  showModal() {
    this.open = true;
  }
  close() {
    this.open = false;
  }
}

let page: Part;
let made: Part[];
beforeEach(() => {
  vi.useFakeTimers();
  page = new Part(true);
  made = [];
  vi.stubGlobal('document', { body: page, createElement: () => (made.push(new Part()), made.at(-1)) });
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** Opens a window, and returns how it leaves the list. */
function opened() {
  const dialog = new Part();
  page.append(dialog);
  return { dialog, forget: showWindow(dialog as unknown as HTMLDialogElement) };
}

test('the sentence comes a moment after its place, and goes away again', () => {
  const hush = say('Thank you');
  expect(made[0]).toMatchObject({ parent: page, textContent: '' });
  vi.runAllTimers();
  expect(made[0]!.textContent).toBe('Thank you');
  hush();
  expect(made[0]!.isConnected).toBe(false);
});

test('a window that is open gets the sentence', () => {
  const { dialog, forget } = opened();
  say('Thank you');
  expect(made[0]!.parent).toBe(dialog);
  forget();
});

test('a window that is just closing does not take the sentence along', () => {
  const below = opened();
  const above = opened();
  // It has left the page, but the list does not know that yet.
  above.dialog.remove();
  say('Thank you');
  expect(made[0]!.parent).toBe(below.dialog);

  // And one that closes before the first word.
  below.dialog.remove();
  above.forget();
  below.forget();
  vi.runAllTimers();
  expect(made[0]).toMatchObject({ parent: page, textContent: 'Thank you' });
});
