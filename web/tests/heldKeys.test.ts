import { afterEach, expect, it, vi } from 'vitest';
import { pressOnce } from '../src/lib/heldKeys';

/** Knows its own name, and that is all that is asked. */
class Place {
  constructor(private readonly name: string) {}
  matches(places: string) {
    return places.split(', ').includes(this.name);
  }
}

afterEach(() => vi.unstubAllGlobals());

/** Whether the browser and the page get to know of the key. */
function passes(name: string, key: string, repeat: boolean) {
  let listen = (_: unknown) => {};
  vi.stubGlobal('Element', Place);
  vi.stubGlobal('document', { addEventListener: (_: string, listener: typeof listen) => (listen = listener), removeEventListener: () => {} });
  pressOnce();
  const event = { key, repeat, target: new Place(name), preventDefault: vi.fn(), stopPropagation: vi.fn() };
  listen(event);
  expect(event.stopPropagation).toHaveBeenCalledTimes(event.preventDefault.mock.calls.length);
  return event.preventDefault.mock.calls.length === 0;
}

it('a key that is held presses once', () => {
  for (const place of ['button', 'a[href]', 'summary', '[role=button]', 'input']) {
    expect(passes(place, 'Enter', false), place).toBe(true);
    expect(passes(place, 'Enter', true), place).toBe(false);
  }
  for (const place of ['button', 'summary', '[role=button]']) expect(passes(place, ' ', true), place).toBe(false);
});

it('a key that is held still writes, moves and scrolls', () => {
  for (const key of ['Enter', ' ', 'a', 'Backspace']) expect(passes('textarea', key, true), key).toBe(true);
  for (const key of [' ', 'a', 'Backspace']) expect(passes('input', key, true), key).toBe(true);
  for (const key of [' ', 'ArrowDown']) expect(passes('body', key, true), key).toBe(true);
  expect(passes('button', 'ArrowDown', true)).toBe(true);
});
