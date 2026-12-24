import { expect, it } from 'vitest';
import { oneByOne } from '../src/lib/oneByOne';

it('shows the next one only when the first is done', () => {
  const shown: (string | null)[] = [];
  const line = oneByOne<string>((item) => shown.push(item));
  line.add('push');
  line.add('delete');
  line.add('close');
  expect(shown).toEqual(['push']);
  line.done('delete');
  expect(shown).toEqual(['push']);
  line.done('push');
  // Answered twice, as with a double click.
  line.done('push');
  expect(shown).toEqual(['push', 'close']);
  line.done('close');
  expect(shown).toEqual(['push', 'close', null]);
});
