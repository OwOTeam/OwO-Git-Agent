import { describe, expect, it } from 'vitest';
import { findInBlocks, findInText, locateSpan, MOST_HITS, splitLines, type TextPiece } from '../src/lib/textFind';
import type { FindEntry } from '../src/logic/find';
import { PendingFind } from '../src/logic/findShortcut';

describe('a find shortcut pressed while content loads', () => {
  const entry: FindEntry = {
    id: 1,
    slot: 'history',
    kind: 'text',
    priority: 0,
    fileKey: '',
    requestKey: 'first commit',
    waiting: { current: null },
    getElement: () => null,
    getDialog: () => null,
    open: () => false,
  };

  it('keeps only the latest shortcut, for up to ten seconds', () => {
    const pending = new PendingFind();
    const latest = { ...entry, slot: 'wiki' };
    pending.remember(entry, null, 0);
    pending.remember(latest, null, 500);
    expect(pending.resolve(null, 10_000, (slot) => (slot === 'wiki' ? latest : entry))).toBe(latest);
    expect(pending.resolve(null, 10_500, () => latest)).toBeNull();
    expect(pending.active).toBe(false);
  });

  it('ignores modifier keys and cancels on another key or click', () => {
    const pending = new PendingFind();
    pending.remember(entry, null, 0);
    pending.cancelForKey('Shift');
    pending.cancelForKey('Control');
    expect(pending.resolve(null, 1, () => entry)).toBe(entry);
    pending.cancelForKey('ArrowDown');
    expect(pending.resolve(null, 2, () => entry)).toBeNull();
    pending.remember(entry, null, 3);
    pending.cancel();
    expect(pending.resolve(null, 4, () => entry)).toBeNull();
  });

  it('keeps waiting through content registration, and cancels when its view or dialog changes', () => {
    const pending = new PendingFind();
    const registered = { ...entry, id: 2, fileKey: 'first commit:app.ts' };
    const otherDialog = {} as HTMLDialogElement;
    pending.remember(entry, null, 0);
    expect(pending.resolve(null, 1, () => registered)).toBe(registered);
    expect(pending.resolve(otherDialog, 2, () => registered)).toBeNull();
    pending.remember(entry, otherDialog, 3);
    expect(pending.resolve(null, 4, () => registered)).toBeNull();
    pending.remember(entry, null, 5);
    expect(pending.resolve(null, 6, () => ({ ...registered, requestKey: 'other commit' }))).toBeNull();
    pending.remember(entry, null, 7);
    expect(pending.resolve(null, 8, () => ({ ...registered, waiting: { current: null } }))).toBeNull();
  });
});

const node = (data: string) => ({ data });

function joinedPieces(parts: string[]): { text: string; pieces: TextPiece<{ data: string }>[] } {
  let text = '';
  const pieces: TextPiece<{ data: string }>[] = [];
  for (const part of parts) {
    const start = text.length;
    text += part;
    pieces.push({ node: node(part), nodeOffset: 0, start, end: text.length });
  }
  return { text, pieces };
}

describe('findInText', () => {
  it('returns nothing for an empty query or text', () => {
    expect(findInText('hello world', '')).toEqual({ hits: [], more: false });
    expect(findInText('', 'hello')).toEqual({ hits: [], more: false });
  });

  it('respects case sensitivity', () => {
    expect(findInText('Foo foo FOO', 'foo', false).hits).toEqual([
      { from: 0, to: 3 },
      { from: 4, to: 7 },
      { from: 8, to: 11 },
    ]);
    expect(findInText('Foo foo FOO', 'foo', true).hits).toEqual([{ from: 4, to: 7 }]);
  });

  it('matches German sharp s and Turkish dotted I without shifting later offsets', () => {
    const german = 'Straße foo STRAẞE foo';
    const germanHits = findInText(german, 'foo', false).hits;
    expect(germanHits.map((hit) => german.slice(hit.from, hit.to))).toEqual(['foo', 'foo']);
    expect(germanHits).toEqual([
      { from: 7, to: 10 },
      { from: 18, to: 21 },
    ]);
    expect(findInText('STRAẞE', 'straße', false).hits).toEqual([{ from: 0, to: 6 }]);

    // The last letter of a Greek word looks different when it is small.
    expect(findInText('Η ΟΔΟΣ εδώ', 'οδοσ', false).hits).toEqual([{ from: 2, to: 6 }]);
    expect(findInText('Η ΟΔΟΣ εδώ', 'ΟΔΟΣ', false).hits).toEqual([{ from: 2, to: 6 }]);

    const turkish = 'Xİa İzmir foo';
    expect(findInText(turkish, 'a', false).hits.map((hit) => [hit.from, hit.to, turkish.slice(hit.from, hit.to)])).toEqual([
      [2, 3, 'a'],
    ]);
    expect(findInText(turkish, 'İz', false).hits.map((hit) => turkish.slice(hit.from, hit.to))).toEqual(['İz']);
    expect(findInText(turkish, 'foo', false).hits).toEqual([{ from: 10, to: 13 }]);

    const emoji = '😀 foo 😀 foo';
    expect(findInText(emoji, 'foo', false).hits.map((hit) => emoji.slice(hit.from, hit.to))).toEqual(['foo', 'foo']);
  });

  it('matches Chinese text and regular expression characters literally', () => {
    const cjk = '查找文件里的词，查找两次';
    expect(findInText(cjk, '查找', false).hits).toEqual([
      { from: 0, to: 2 },
      { from: 8, to: 10 },
    ]);
    const regex = 'a.b[0]+(c)?^$*|\\ and aXb0c';
    expect(findInText(regex, 'a.b[0]+(c)?^$*|\\', false).hits).toEqual([{ from: 0, to: 16 }]);
  });

  it('stops at the 2,000 hit cap and reports when more exist', () => {
    const exact = findInText('a '.repeat(MOST_HITS), 'a', true);
    expect(exact.hits).toHaveLength(MOST_HITS);
    expect(exact.more).toBe(false);

    const over = findInText('a '.repeat(MOST_HITS + 5), 'a', true);
    expect(over.hits).toHaveLength(MOST_HITS);
    expect(over.more).toBe(true);
  });
});

describe('findInBlocks and locateSpan', () => {
  it('never joins matches across separate blocks', () => {
    const found = findInBlocks(['const ', 'foo = 1;'], 'const foo', false);
    expect(found).toEqual({ hits: [], more: false });

    const acrossBlocks = findInBlocks(['alpha beta', 'beta gamma'], 'beta', false);
    expect(acrossBlocks).toEqual({
      hits: [
        { block: 0, from: 6, to: 10 },
        { block: 1, from: 0, to: 4 },
      ],
      more: false,
    });
  });

  it('caps hits across blocks once the limit is exceeded', () => {
    const exact = [...Array.from({ length: MOST_HITS }, () => 'hit'), 'miss'];
    expect(findInBlocks(exact, 'hit', true)).toMatchObject({ more: false });
    expect(findInBlocks(exact, 'hit', true).hits).toHaveLength(MOST_HITS);

    const blocks = Array.from({ length: MOST_HITS + 3 }, () => 'hit');
    const found = findInBlocks(blocks, 'hit', true);
    expect(found.hits).toHaveLength(MOST_HITS);
    expect(found.more).toBe(true);
  });

  it('maps matches split across inline span text nodes back to exact offsets', () => {
    const { text, pieces } = joinedPieces(['const', ' ', 'foo', ' = 1;']);
    const [hit] = findInText(text, 'const foo', false).hits;
    expect(hit).toEqual({ from: 0, to: 9 });
    const span = locateSpan(pieces, hit!.from, hit!.to);
    expect(span).toEqual({
      startNode: pieces[0]!.node,
      startOffset: 0,
      endNode: pieces[2]!.node,
      endOffset: 3,
    });

    const [single] = findInText(text, 'oo', false).hits;
    expect(locateSpan(pieces, single!.from, single!.to)).toEqual({
      startNode: pieces[2]!.node,
      startOffset: 1,
      endNode: pieces[2]!.node,
      endOffset: 3,
    });
  });

  it('splits line breaks while keeping exact UTF-16 offsets', () => {
    expect(splitLines('one\ntwo\r\nthree')).toEqual([
      { text: 'one', nodeOffset: 0 },
      { text: 'two', nodeOffset: 4 },
      { text: 'three', nodeOffset: 9 },
    ]);
  });
});
