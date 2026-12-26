import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { WALL_HIGH } from '../src/features/desks/solid/hall';
import { OWL_HIGH } from '../src/features/desks/solid/keepsake';
import { makeLens } from '../src/features/desks/solid/lens';
import { onScreen } from '../src/lib/floor/camera';
import { officeOf } from '../src/lib/floor/office';
import { starCorners, starPath } from '../src/lib/starShape';
import { EDGE, HUG, PLAY, scoreOf, SPARK_COUNT, STAR, type Places, type Track } from '../src/lib/thanks';

const source = (name: string) => readFileSync(join(import.meta.dirname, '../src/features/thanks', name), 'utf8');
/** The button is on the left and further up than the owl. */
const places: Places = { from: { x: 300, y: 250, size: 16 }, hug: { x: 700, y: 760 }, top: 170, unit: 1.25 };
const numbers = (text: unknown) => (String(text).match(/-?[\d.]+/g) ?? []).map(Number);
const all = scoreOf(places);
const find = (part: string): Track => all.find((track) => track.part === part)!;
const at = (part: string, time: number) => find(part).frames.find(({ offset }) => Math.abs(offset! * PLAY - time) < 0.5)!;

describe('the thanks for a star', () => {
  it('moves every part from the beginning to the end, and only what costs no layout', () => {
    expect(new Set(all.map(({ part }) => part)).size).toBe(all.length);
    for (const { part, frames } of all) {
      const offsets = frames.map(({ offset }) => offset!);
      expect([offsets[0], offsets.at(-1)], part).toEqual([0, 1]);
      expect(offsets, part).toEqual(offsets.toSorted((a, b) => a - b));
      expect(new Set(offsets).size, part).toBe(offsets.length);
      for (const frame of frames) {
        expect(Object.keys(frame).filter((name) => !['offset', 'easing', 'transform', 'opacity'].includes(name)), part).toEqual([]);
        expect(JSON.stringify(frame), part).not.toMatch(/NaN|Infinity|undefined/);
      }
      // The browser only moves evenly between the same kinds of change.
      const kinds = frames.map(({ transform }) => String(transform).replace(/-?[\d.]+(px|deg)?/g, ''));
      expect(new Set(kinds).size, part).toBe(1);
    }
  });

  it('ends with the picture that is there without motion', () => {
    for (const { part, frames } of all) {
      const { transform, opacity } = frames.at(-1)!;
      if (part.startsWith('spark')) expect(opacity, part).toBe(0);
      else if (part === 'lid') expect(transform).toBe('scaleY(0)');
      else {
        expect(opacity ?? 1, part).toBe(1);
        if (transform === undefined) continue;
        const scales = numbers(/scale\(([^)]*)\)/.exec(String(transform))?.[1] ?? '1');
        const others = numbers(String(transform).replace(/scale\([^)]*\)/, '').replace(/translateY|translate|rotate/g, ''));
        expect(scales.every((scale) => scale === 1) && others.every((value) => value === 0), `${part}: ${transform}`).toBe(true);
      }
    }
    // The styles have the same: small stars and lids are not to be seen.
    const styles = source('thanks.css');
    expect(styles).toMatch(/\[data-spark\] \{ opacity: 0; \}/);
    expect(styles).toMatch(/\[data-part=lid\] \{ transform: scaleY\(0\);/);
  });

  it('stands on the edge of the window with its feet, and holds the whole star', () => {
    const [, y, high] = /<ellipse cx="53" cy="([\d.]+)" rx="7" ry="([\d.]+)"/.exec(source('Owl.tsx'))!;
    expect(Number(y) + Number(high)).toBeLessThanOrEqual(EDGE);
    // With half of its line.
    expect(HUG.y + Math.max(...starCorners(STAR).map(([, down]) => down)) + 1.5).toBeLessThan(EDGE);
    // It turns and is pressed down around the same places.
    const styles = source('thanks.css');
    expect(styles).toContain(`transform-origin: ${HUG.x}px ${EDGE}px;`);
    expect(styles).toContain(`transform-origin: ${HUG.x}px ${HUG.y}px;`);
  });

  it('begins exactly where the star on the button is', () => {
    const [across] = numbers(find('across').frames[0]!.transform);
    const [, up] = numbers(find('up').frames[0]!.transform);
    expect(places.hug.x + across! * places.unit).toBeCloseTo(places.from.x, 1);
    expect(places.hug.y + up! * places.unit).toBeCloseTo(places.from.y, 1);
    const [, wide] = numbers(find('turn').frames[0]!.transform);
    expect(2 * STAR * wide! * places.unit).toBeCloseTo(places.from.size, 0);
  });

  it('catches the star when it comes down, not before', () => {
    const FALL = 1120;
    const CATCH = 1480;
    expect(places.hug.y + numbers(at('up', FALL).transform)[1]! * places.unit).toBeCloseTo(places.top, 0);
    expect(numbers(at('up', CATCH).transform)).toEqual([0, 0]);
    // The wings are wide open until then, and the drawing as a whole stands still.
    expect(numbers(at('wing', 1465).transform)[0]).toBeGreaterThan(90);
    expect(numbers(at('all', CATCH).transform)).toEqual([0, 0, 1, 1]);
    expect(at('words', 1560).opacity).toBe(0);
  });

  it('names only parts that are drawn, and draws none that is not named', () => {
    const drawn = [...`${source('Owl.tsx')}${source('Thanks.tsx')}`.matchAll(/data-part="([\w-]+)"/g)].map(([, part]) => part!);
    const sparks = Array.from({ length: SPARK_COUNT }, (_, one) => `spark-${one}`);
    expect(new Set([...drawn, ...sparks])).toEqual(new Set(all.map(({ part }) => part)));
  });

  it('shows the owl of the logo, with the same measures', () => {
    const logo = readFileSync(join(import.meta.dirname, '../public/icon.svg'), 'utf8');
    const owl = source('Owl.tsx');
    for (const shape of [/<ellipse cx="64"[^>]*ry="[\d.]+"/, /M35 30[^"]*/, /M93 30[^"]*/, /M59\.500 64\.500[^"]*/, /cx="47\.500" cy="56" r="14"/, /cx="80\.500" cy="56" r="14"/, /cx="64" cy="90\.500" r="16\.500"/]) {
      const found = shape.exec(logo)?.[0];
      expect(found, String(shape)).toBeTruthy();
      expect(owl).toContain(found);
    }
  });
});

it('a star has five points, the first one at the top', () => {
  const corners = starCorners(10, 5);
  expect(corners).toHaveLength(10);
  expect(corners[0]![0]).toBeCloseTo(0);
  expect(corners[0]![1]).toBeCloseTo(-10);
  expect(corners.map(([x, y]) => Math.round(Math.hypot(x, y)))).toEqual([10, 5, 10, 5, 10, 5, 10, 5, 10, 5]);
  expect(starPath(HUG.x, HUG.y, STAR)).toMatch(new RegExp(`^M${HUG.x}\\.00 ${HUG.y - STAR}\\.00L.*Z$`));
});

it.each([[[0], 1], [[6], 0], [[6, 4], 1], [[1, 2, 6], 2], [[6, 6, 6, 6], 0]])('the owl above the door is in the picture: teams of %j', (counts, alone) => {
  for (let width = 800; width < 1700; width += 90) {
    const size = { width, height: counts.length < 3 ? 440 : Math.max(480, width * 0.41) };
    const teams = counts.filter(Boolean).map((count, one) => ({ id: `t${one}`, count }));
    const office = officeOf({ teams, closed: [], alone, shape: size.width / size.height });
    const lens = makeLens();
    lens.fit(office, size, 56, OWL_HIGH);
    lens.move(1);
    const { view, far } = lens.sight;
    const { x, y } = onScreen({ x: office.door.x, y: WALL_HIGH + OWL_HIGH, z: office.back }, view, far, size);
    expect(y, `at ${width}`).toBeGreaterThan(0);
    expect(Math.min(x, width - x), `at ${width}`).toBeGreaterThan(20);
  }
});
