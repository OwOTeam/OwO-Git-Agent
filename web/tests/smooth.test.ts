import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { createElement, type ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { after, IDLE, type Deed, type Hand } from '../src/lib/byHand';
import { isTooLong, wayOf } from '../src/lib/unfold';
import { Gliding } from '../src/parts/Gliding';
import { Details, Unfold } from '../src/parts/Unfold';

/** It asks the page for its colours at once, and here is none. */
vi.mock('../src/lib/appearance', () => ({ isMoving: () => false }));

describe('only a click lets things glide', () => {
  const START = 10_000;
  /** What is known after all of that, one thing every ten milliseconds. */
  const did = (...deeds: Partial<Deed>[]): Hand =>
    deeds.reduce((hand, deed, at) => after(hand, { type: 'click', isTrusted: true, ...deed }, START + at * 10), IDLE);
  const isClick = (...deeds: Partial<Deed>[]) => did(...deeds).clicked === START + (deeds.length - 1) * 10;
  const key = (name: string, more: Partial<Deed> = {}): Partial<Deed> => ({ type: 'keydown', key: name, ...more });

  it('with the mouse, a finger, Enter or the space bar', () => {
    expect(isClick({})).toBe(true);
    expect(isClick({ type: 'pointerdown' }, {})).toBe(true);
    expect(isClick(key('Enter'))).toBe(true);
    expect(isClick(key(' '))).toBe(true);
  });

  it('not before anything has happened', () => {
    expect(IDLE.clicked).toBe(-Infinity);
  });

  it('not what is typed, and not the results of a search', () => {
    for (const name of ['a', 'Backspace', ' ', 'Enter']) expect(did({}, key(name, { isText: true })).clicked, name).toBe(-Infinity);
    expect(did({ type: 'change', isText: true }).clicked).toBe(-Infinity);
  });

  it('not what an arrow or a held key moves', () => {
    for (const name of ['ArrowDown', 'ArrowUp', 'Home', 'Tab', 'Escape']) expect(did({}, key(name)).clicked, name).toBe(-Infinity);
    for (const name of ['Enter', ' ']) expect(did({}, key(name, { repeat: true })).clicked, name).toBe(-Infinity);
  });

  it('not a shortcut, even if it presses a button', () => {
    const shortcut = key('Enter', { isShortcut: true });
    expect(did({}, shortcut).clicked).toBe(-Infinity);
    expect(did(shortcut, { isTrusted: false }).clicked).toBe(-Infinity);
  });

  it('not what is dragged', () => {
    expect(did({}, { type: 'pointerdown' }).clicked).toBe(-Infinity);
  });

  it('a value chosen from a list with the mouse, but not with the keys', () => {
    expect(isClick({ type: 'pointerdown' }, { type: 'change' })).toBe(true);
    expect(did(key('ArrowDown'), { type: 'change' }).clicked).toBe(-Infinity);
  });
});

describe('the way of a part that opens or shuts', () => {
  const shut = { height: 0, opacity: 0 };

  it('goes from nothing to its whole height, and back', () => {
    expect(wayOf(shut, true, 200, false)).toEqual({ frames: [{ height: '0px', opacity: 0 }, { height: '200px', opacity: 1 }], share: 1 });
    expect(wayOf({ height: 200, opacity: 1 }, false, 200, false)).toEqual({
      frames: [{ height: '200px', opacity: 1 }, { height: '0px', opacity: 0 }],
      share: 1,
    });
  });

  it('turns round where it is after a second click, and takes less time', () => {
    const { frames, share } = wayOf({ height: 80, opacity: 0.4 }, false, 200, false);
    expect(frames[0]).toEqual({ height: '80px', opacity: 0.4 });
    expect(share).toBeCloseTo(0.4);
    // But never so little that it looks like a jump.
    expect(wayOf({ height: 4, opacity: 0.02 }, false, 200, false).share).toBe(0.35);
  });

  it('only fades if it is longer than the window or has very many rows', () => {
    expect(isTooLong(900, 100, 860)).toBe(true);
    expect(isTooLong(300, 5_000, 860)).toBe(true);
    expect(isTooLong(860, 100, 860)).toBe(false);
    const { frames } = wayOf(shut, true, 9_000, true);
    expect(frames).toEqual([{ opacity: 0 }, { opacity: 1 }]);
  });

  it('is never divided by nothing', () => {
    expect(wayOf(shut, true, 0, false).share).toBe(1);
  });
});

describe('the parts', () => {
  const html = (node: ReactNode) => renderToStaticMarkup(node);

  it('what is folded is not in the page at all', () => {
    for (const nothing of [false, null, undefined]) expect(html(createElement(Unfold, { children: nothing }))).toBe('');
    const open = html(createElement(Unfold, { className: 'stack', children: 'words' }));
    expect(open).toBe('<div class="unfold"><div class="stack">words</div></div>');
  });

  it('`<details>` stays what it is for the browser', () => {
    const part = (open?: boolean) => html(createElement(Details, { open, className: 'more' }, createElement('summary', null, 'More'), 'words'));
    expect(part()).toBe('<details class="folds more"><summary>More</summary><div class="unfold"><div>words</div></div></details>');
    expect(part(true)).toContain('open=""');
  });

  it('a list that glides is a plain list', () => {
    const list = html(createElement(Gliding, { as: 'ol', flock: 'rows', className: 'rows', 'aria-label': 'Rows' }, createElement('li', null, 'one')));
    expect(list).toBe('<ol class="rows" aria-label="Rows"><li>one</li></ol>');
  });
});

it('nobody writes `<details>` without the shared part', () => {
  const root = join(import.meta.dirname, '../src');
  const files = readdirSync(root, { recursive: true, encoding: 'utf8' }).filter((file) => file.endsWith('.tsx') && !file.endsWith('Unfold.tsx'));
  expect(files.length).toBeGreaterThan(100);
  expect(files.filter((file) => /<details\b/.test(readFileSync(join(root, file), 'utf8')))).toEqual([]);
});
