import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { CHANNELS } from '../src/bridge';

// From `dist-tests/tests`.
const root = join(__dirname, '../..');
const read = (file: string) => readFileSync(join(root, file), 'utf8');

test('the preload uses the channels of the shell, and no others', () => {
  const used = new Set(read('src/preload.ts').match(/owo:[a-z]+/g));
  assert.deepEqual([...used].sort(), Object.values(CHANNELS).sort());
});

test('the page knows the same names', () => {
  const page = read('../web/src/lib/desktop.ts');
  for (const name of ['setColours', 'setTray', 'setClosing', 'close', 'heard', 'show', 'chooseFolder', 'onAsked', 'platform']) {
    assert.match(page, new RegExp(`\\b${name}\\b`), name);
    assert.match(read('src/preload.ts'), new RegExp(`\\b${name}\\b`), name);
  }
});
