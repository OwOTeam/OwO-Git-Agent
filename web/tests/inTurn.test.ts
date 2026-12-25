import { expect, it } from 'vitest';
import { allSaved, inTurn } from '../src/lib/inTurn';

const later = (done: () => void) => new Promise<void>((resolve) => setTimeout(() => resolve(done()), 5));

it('changes settings one after the other, and knows when all are saved', async () => {
  const seen: string[] = [];
  const first = inTurn(async () => {
    seen.push('first begins');
    await later(() => seen.push('first ends'));
    throw new Error('refused');
  });
  void inTurn(() => later(() => seen.push('second')));
  // As a picture does that is wanted right after the setting was changed.
  const wanted = allSaved().then(() => seen.push('picture'));
  await expect(first).rejects.toThrow('refused');
  await wanted;
  expect(seen).toEqual(['first begins', 'first ends', 'second', 'picture']);
});
