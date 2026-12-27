import { RefreshCw } from 'lucide-react';
import { createElement, type MouseEvent } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test, vi } from 'vitest';
import { Button, IconButton } from '../src/classic/components/ui';
import { Btn, IconBtn } from '../src/glass/kit';
import { usePress } from '../src/parts/usePress';

/** It asks the page for its colours at once, and here is none. */
vi.mock('../src/lib/appearance', () => ({ isMoving: () => false }));

const icon = RefreshCw;
const buttons = {
  classic: (props: object) => createElement(Button, props, 'Fetch'),
  'classic, only a picture': (props: object) => createElement(IconButton, { icon, label: 'Fetch', ...props }),
  glass: (props: object) => createElement(Btn, props, 'Fetch'),
  'glass, only a picture': (props: object) => createElement(IconBtn, { icon, label: 'Fetch', ...props }),
};

for (const [name, button] of Object.entries(buttons)) {
  test(`a button that is busy can still have the focus: ${name}`, () => {
    // `disabled` would take it away, also if the caller asks for both.
    for (const props of [{ busy: true }, { busy: true, disabled: true }]) {
      const html = renderToStaticMarkup(button(props));
      expect(html).toContain('aria-disabled="true"');
      expect(html).toContain('aria-busy="true"');
      expect(html).not.toContain('disabled=""');
    }
    expect(renderToStaticMarkup(button({ disabled: true }))).toContain('disabled=""');
    expect(renderToStaticMarkup(button({}))).not.toMatch(/disabled|busy/);
  });
}

/** What a press does to the page and to whoever waits for it. */
function press(props: { type?: 'submit'; busy?: boolean; disabled?: boolean }) {
  const onClick = vi.fn();
  const event = { preventDefault: vi.fn(), stopPropagation: vi.fn() };
  const Probe = () => {
    usePress({ ...props, onClick }).onClick?.(event as unknown as MouseEvent<HTMLButtonElement>);
    return null;
  };
  renderToStaticMarkup(createElement(Probe));
  return { calls: onClick.mock.calls.length, sends: event.preventDefault.mock.calls.length === 0 };
}

test('a press while it is busy does nothing, and sends no form', () => {
  expect(press({ type: 'submit' })).toEqual({ calls: 1, sends: true });
  expect(press({ type: 'submit', busy: true })).toEqual({ calls: 0, sends: false });
});

test('only a button that sends the form sends it, whatever it has become since the press', () => {
  expect(press({})).toEqual({ calls: 1, sends: false });
});
