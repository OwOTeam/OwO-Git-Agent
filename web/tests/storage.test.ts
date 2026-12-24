import { describe, expect, it } from 'vitest';
import type { StorageEntry, StorageLevel } from '../src/api/types';
import { translate } from '../src/i18n';
import { cellsOf, mainKind, treemap, wayTo } from '../src/lib/storage';

const entry = (name: string, size: number): StorageEntry => ({
  name,
  folder: false,
  size,
  files: 1,
  space: { tracked: size, history: 0, ignored: 0, new: 0 },
});

describe('storage', () => {
  it('fills the area with boxes as large as the values', () => {
    const values = [600, 300, 200, 90, 40, 10, 5];
    const boxes = treemap(values, 800, 300);
    const total = values.reduce((sum, value) => sum + value, 0);
    boxes.forEach((box, at) => {
      expect((box.width * box.height) / 10_000).toBeCloseTo(values[at]! / total, 6);
      expect(box.left + box.width).toBeLessThanOrEqual(100.0001);
      expect(box.top + box.height).toBeLessThanOrEqual(100.0001);
    });
    // None lies on top of another.
    for (const [at, a] of boxes.entries()) {
      for (const b of boxes.slice(at + 1)) {
        const wide = Math.min(a.left + a.width, b.left + b.width) - Math.max(a.left, b.left);
        const high = Math.min(a.top + a.height, b.top + b.height) - Math.max(a.top, b.top);
        expect(wide > 0.001 && high > 0.001).toBe(false);
      }
    }
    // Squares are easier to compare than stripes.
    const worst = boxes.map(({ width, height }) => (width * 8) / (height * 3)).map((side) => Math.max(side, 1 / side));
    expect(Math.max(...worst)).toBeLessThan(4);
  });

  it('has an answer for an area without a size and for nothing', () => {
    expect(treemap([1, 2], 0, 0)).toEqual([]);
    expect(treemap([], 100, 100)).toEqual([]);
    expect(treemap([5], 100, 100)).toEqual([{ left: 0, top: 0, width: 100, height: 100 }]);
  });

  it('puts what is too small together, and loses nothing', () => {
    const entries = [entry('large', 900_000), entry('small', 80_000), entry('tiny', 900), entry('empty', 0)];
    const level: StorageLevel = { path: '', size: 990_900, files: 9, entries, rest: 10_000, rest_files: 5 };
    const cells = cellsOf(level);
    expect(cells.map((cell) => cell.entry?.name ?? null)).toEqual(['large', 'small', null]);
    expect(cells.reduce((sum, cell) => sum + cell.size, 0)).toBe(level.size);
  });

  it('knows the way to a folder and what most of it is', () => {
    expect(wayTo('')).toEqual([]);
    expect(wayTo('web/src/lib')).toEqual(['web', 'web/src', 'web/src/lib']);
    expect(mainKind({ tracked: 5, history: 0, ignored: 9, new: 1 })).toBe('ignored');
    expect(translate('de', 'storage.kind_ignored')).toBe('Ignorierte Dateien');
  });
});
