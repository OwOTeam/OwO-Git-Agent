import { expect, test } from 'vitest';
import type { ConflictBlock } from '../src/api/types';
import { choicesFor, ConflictHistory, keepEndings } from '../src/logic/conflicts';

const block: ConflictBlock = { type: 'conflict', index: 0, ours: 'A\r\n', theirs: 'B\r\n', base: null };

test('each choice undoes to the hand-written result, including its line endings', () => {
  for (const choice of choicesFor(block, (key) => key)) {
    const history = new ConflictHistory();
    history.write(block.ours + block.theirs);
    history.write('a', 100);
    history.write(keepEndings('a reply\n', block), 150);
    history.write(choice.text);
    history.write(choice.text);
    expect(history.move(-1)).toBe('a reply\r\n');
    expect(history.move(-1)).toBe(block.ours + block.theirs);
    expect(history.move(1)).toBe('a reply\r\n');
    expect(history.move(1)).toBe(choice.text);
  }
});

test('opening a decision again differs from keeping an empty block', () => {
  const history = new ConflictHistory();
  history.write('');
  history.write(undefined);
  expect(history.move(-1)).toBe('');
  expect(history.move(-1)).toBeUndefined();
  expect(history.move(-1)).toBeUndefined();
  expect(history.move(1)).toBe('');
});

test('a new edit forgets the redo branch and leaves another block alone', () => {
  const first = new ConflictHistory('one');
  const second = new ConflictHistory('two');
  first.write('old');
  first.move(-1);
  first.write('new', 100);
  expect(first.move(1)).toBe('new');
  expect(second.move(-1)).toBe('two');
  expect(first.move(-1)).toBe('one');
});

test('even a very large replacement keeps the most recent hand-written result', () => {
  const history = new ConflictHistory();
  const text = 'x'.repeat(1_000_001);
  history.write(text);
  history.write('A');
  expect(history.move(-1)).toBe(text);
  expect(history.move(1)).toBe('A');
});
