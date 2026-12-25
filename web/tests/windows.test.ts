import { expect, it } from 'vitest';
import { showOnTop } from '../src/lib/windows';

/** Fails as in a browser once it is out of the page. */
const popover = (isConnected: boolean) => {
  const element = {
    isConnected,
    shown: 0,
    showPopover() {
      if (!isConnected) throw new DOMException('Invalid on disconnected popover elements.', 'InvalidStateError');
      this.shown++;
    },
  };
  return element as typeof element & HTMLElement;
};

it('shows nothing in a window that has just been closed, and does not fail', () => {
  const [there, gone] = [popover(true), popover(false)];
  showOnTop(there);
  showOnTop(gone);
  showOnTop(null);
  expect([there.shown, gone.shown]).toEqual([1, 0]);
});

it('is the only way to show something on top', () => {
  const files = import.meta.glob('../src/**/*.{ts,tsx}', { query: '?raw', import: 'default', eager: true });
  const users = Object.entries(files).filter(([, text]) => (text as string).includes('.showPopover('));
  expect(users.map(([path]) => path)).toEqual(['../src/lib/windows.ts']);
});
