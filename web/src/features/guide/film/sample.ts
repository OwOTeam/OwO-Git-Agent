import type { TouchedFile } from '../../../api/taskTypes';
import type { ChangeKind, FileChange, FileDiff } from '../../../api/types';

/** The invented project of the guide. Code looks the same in every language. */
export const PROJECT = 'book-shop';

export const change = (path: string, kind: ChangeKind = 'modified'): FileChange => ({ path, old_path: null, kind });

export const FILES = [change('src/cart.ts'), change('src/cart.css'), change('docs/cart.md', 'untracked')];

/** The same files in the picture of a commit. */
export const TOUCHED: TouchedFile[] = [
  { kind: 'M', path: 'src/cart.ts' },
  { kind: 'M', path: 'src/cart.css' },
  { kind: 'U', path: 'docs/cart.md' },
];

export const DIFF: FileDiff = {
  path: 'src/cart.ts',
  binary: false,
  truncated: false,
  version: '1',
  hunks: [
    {
      header: '',
      fingerprint: '1',
      lines: [
        { kind: 'context', old_no: 12, new_no: 12, text: 'export function add(book: Book) {' },
        { kind: 'removed', old_no: 13, new_no: null, text: '  books.push(book);' },
        { kind: 'added', old_no: null, new_no: 13, text: '  const same = find(book.id);' },
        { kind: 'added', old_no: null, new_no: 14, text: '  if (same) same.amount += 1;' },
        { kind: 'added', old_no: null, new_no: 15, text: '  else books.push({ ...book, amount: 1 });' },
        { kind: 'context', old_no: 14, new_no: 16, text: '}' },
      ],
    },
  ],
};
