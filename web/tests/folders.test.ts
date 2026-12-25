import { expect, test } from 'vitest';
import { inFolder } from '../src/lib/folders';

test('a new folder goes into the one that was picked, under its own name', () => {
  expect(inFolder('/home/me/trees', '/home/me/shop-topic')).toBe('/home/me/trees/shop-topic');
  expect(inFolder('/', '/home/me/shop-topic')).toBe('/shop-topic');
  expect(inFolder('C:\\Trees', 'D:\\code\\shop-topic')).toBe('C:\\Trees\\shop-topic');
  expect(inFolder('C:\\', 'D:\\code\\shop-topic')).toBe('C:\\shop-topic');
});

test('a folder with this name, or no name yet, is taken as it is', () => {
  expect(inFolder('/home/me/shop-topic', '/code/shop-topic')).toBe('/home/me/shop-topic');
  expect(inFolder('/home/me/trees', '')).toBe('/home/me/trees');
});
