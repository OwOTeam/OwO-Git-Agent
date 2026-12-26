import { createElement, type ChangeEvent, type ComponentProps, type MouseEvent, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test, vi } from 'vitest';
import { Tick } from '../src/parts/Tick';

type Props = ComponentProps<typeof Tick>;

const tick = (props: Partial<Props>) =>
  renderToStaticMarkup(createElement(Tick, { type: 'checkbox', checked: true, onChange: () => undefined, ...props }));

test('a box that is being saved can still have the focus', () => {
  for (const props of [{ busy: true }, { busy: true, disabled: true }]) {
    const html = tick(props);
    expect(html).toContain('aria-disabled="true"');
    expect(html).toContain('aria-busy="true"');
    expect(html).not.toContain('disabled=""');
  }
  // One that cannot be used at all is no place for the focus.
  expect(tick({ disabled: true })).toContain('disabled=""');
  expect(tick({ role: 'switch', className: 'switch' })).toBe('<input type="checkbox" role="switch" class="switch" checked=""/>');
});

/** What a press does. The browser has changed the box already when anybody hears of it. */
function press(props: Partial<Props>) {
  const [onClick, onChange] = [vi.fn(), vi.fn()];
  const event = { preventDefault: vi.fn(), stopPropagation: vi.fn() };
  const Probe = () => {
    const box = Tick({ type: 'checkbox', checked: false, ...props, onClick, onChange }) as ReactElement<Props>;
    box.props.onClick?.(event as unknown as MouseEvent<HTMLInputElement>);
    box.props.onChange?.(event as unknown as ChangeEvent<HTMLInputElement>);
    return null;
  };
  renderToStaticMarkup(createElement(Probe));
  return { calls: onClick.mock.calls.length + onChange.mock.calls.length, stays: event.preventDefault.mock.calls.length > 0 };
}

test('a press while it is being saved changes nothing', () => {
  expect(press({})).toEqual({ calls: 2, stays: false });
  expect(press({ busy: true })).toEqual({ calls: 0, stays: true });
});

/** The tags of a file, with everything between their brackets. */
function tags(text: string, name: string) {
  return text.split(`<${name}`).slice(1).map((rest) => {
    let depth = 0;
    for (let at = 0; at < rest.length; at++) {
      if (rest[at] === '{') depth++;
      if (rest[at] === '}') depth--;
      if (rest[at] === '>' && depth === 0) return rest.slice(0, at);
    }
    return rest;
  });
}

test('no box takes the focus away by itself', () => {
  const files = import.meta.glob('../src/**/*.tsx', { query: '?raw', import: 'default', eager: true });
  const isBox = (tag: string) => /type="(checkbox|radio|file)"/.test(tag);
  const all = Object.entries(files).map(([path, text]) => ({ path, boxes: tags(text as string, 'input').filter(isBox) }));
  // Otherwise this would find nothing because it looks for the wrong thing.
  expect(all.flatMap(({ boxes }) => boxes).length).toBeGreaterThan(20);
  const bare = all.filter(({ boxes }) => boxes.some((tag) => /\bdisabled\b/.test(tag)));
  // Use `Tick`: `busy` while something is saved, `disabled` for what cannot be used.
  expect(bare.map(({ path }) => path)).toEqual([]);
});
