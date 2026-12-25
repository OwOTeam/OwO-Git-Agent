import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, expect, test, vi } from 'vitest';
import { toClipboard } from '../src/lib/clipboard';

afterEach(() => vi.unstubAllGlobals());

/** A window whose user has gone to another program. */
function away() {
  const window = new EventTarget();
  const state = { inFront: false, copied: '' };
  const refuse = () => Promise.reject(new DOMException('Document is not focused.', 'NotAllowedError'));
  const writeText = vi.fn(async (text: string) => {
    if (!state.inFront) return refuse();
    state.copied = text;
  });
  vi.stubGlobal('navigator', { clipboard: { writeText } });
  vi.stubGlobal('document', { hasFocus: () => state.inFront });
  vi.stubGlobal('addEventListener', window.addEventListener.bind(window));
  const comeBack = () => {
    state.inFront = true;
    window.dispatchEvent(new Event('focus'));
  };
  return { state, writeText, comeBack };
}

test('copies as soon as the user is back', async () => {
  const { state, writeText, comeBack } = away();
  const copying = toClipboard('key');
  await vi.waitFor(() => expect(writeText).toHaveBeenCalledTimes(1));
  expect(state.copied).toBe('');
  comeBack();
  await copying;
  expect(state.copied).toBe('key');
});

test('other failures are reported', async () => {
  const { state, writeText } = away();
  state.inFront = true;
  writeText.mockRejectedValueOnce(new DOMException('Not allowed here.', 'NotAllowedError'));
  await expect(toClipboard('key')).rejects.toThrow('Not allowed here.');
});

test('nothing writes to the clipboard in another way', () => {
  const source = join(import.meta.dirname, '../src');
  const files = readdirSync(source, { recursive: true, encoding: 'utf8' }).filter((name) => /\.tsx?$/.test(name));
  const own = files.filter((name) => readFileSync(join(source, name), 'utf8').includes('clipboard.writeText('));
  expect(own).toEqual([join('lib', 'clipboard.ts')]);
});
