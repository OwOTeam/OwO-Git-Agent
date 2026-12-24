import assert from 'node:assert/strict';
import { test } from 'node:test';
import { load, wordsFor } from '../src/load';

/** Fails with these codes, one after another, and works from then on. */
function page(codes: string[], left = Infinity) {
  const asked: string[] = [];
  /** The page about the failure is still coming for so many looks. */
  let coming = 0;
  return {
    asked,
    isDestroyed: () => asked.length >= left,
    webContents: { isLoading: () => coming-- > 0 },
    loadURL: async (address: string) => {
      assert.ok(coming <= 0, 'the page about the failure was not finished');
      asked.push(address);
      coming = 2;
      const code = codes[asked.length - 1];
      if (code) throw Object.assign(new Error(code), { code });
    },
  };
}
const CHANGED = 'ERR_NETWORK_CHANGED';

test('a change of the network is no reason to give up', async () => {
  const shaky = page([CHANGED, CHANGED]);
  await load(shaky, 'x', [0, 0, 0]);
  assert.deepEqual(shaky.asked, ['x', 'x', 'x']);
});

test('gives up at some point, and says why', async () => {
  const gone = page(Array(9).fill('ERR_CONNECTION_REFUSED'));
  // Without the address, which may contain the code to sign in.
  await assert.rejects(load(gone, 'x', [0, 0]), { message: 'ERR_CONNECTION_REFUSED' });
  assert.equal(gone.asked.length, 3);
});

test('does not disturb a page that loads again by itself', async () => {
  const busy = page(['ERR_ABORTED']);
  await load(busy, 'x', [0, 0]);
  assert.equal(busy.asked.length, 1);
});

test('stops when the window is closed', async () => {
  const closed = page(Array(9).fill(CHANGED), 1);
  await load(closed, 'x', [0, 0]);
  assert.equal(closed.asked.length, 1);
});

test('says it in the language of the system, otherwise in English', () => {
  assert.equal(wordsFor('zh-CN').again, '重新加载');
  assert.equal(wordsFor('de').again, 'Neu laden');
  assert.equal(wordsFor('fr').again, 'Load again');
});
