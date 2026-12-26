import { describe, expect, it } from 'vitest';
import { makeLens } from '../src/features/desks/solid/lens';
import { officeOf, type Wish } from '../src/lib/floor/office';
import { covered, placePlates, type Placed } from '../src/lib/floor/places';
import { areaPlate, deskPlate, isInView, roomPlate, seenOf, type Box, type Plate, type Seen } from '../src/lib/floor/plates';

const MARK = { width: 26, height: 26 };
const boxOf = ({ left, top, isSmall }: Placed, plate: Plate): Box => {
  const { width, height } = isSmall ? MARK : plate;
  return { left, top, right: left + width, bottom: top + height };
};

describe('a name', () => {
  const room = { width: 1000, height: 500 };
  const plate = (id: string, x: number, y: number, rank = 2): Plate => ({
    ...{ id, width: 150, height: 30, rank, near: y + 120 },
    wishes: [[x - 75, y - 40], [x - 120, y - 40], [x - 30, y - 40], [x - 75, y + 120], [x - 190, y + 5], [x + 40, y + 5], [x - 75, y - 76]],
    marks: [[x - 13, y - 30], [x + 33, y + 5], [x - 59, y + 5]],
  });
  const seenAt = (id: string, x: number, y: number): Seen => ({
    id,
    figure: { left: x - 30, right: x + 30, top: y, bottom: y + 40 },
    body: { left: x - 50, right: x + 50, top: y, bottom: y + 110 },
    sign: { left: -9, right: -8, top: -9, bottom: -8 },
  });
  type Spot = [id: string, x: number, y: number, rank?: number];
  const place = (spots: Spot[], taken: Box[] = [], before = new Map<string, number>()) => {
    const plates = spots.map((spot) => plate(...spot));
    const placed = placePlates(plates, { seen: spots.map(([id, x, y]) => seenAt(id, x, y)), room, taken, mark: MARK, isTurning: false }, before);
    return { placed, boxes: plates.map((one) => boxOf(placed.get(one.id)!, one)) };
  };

  it('stands above the head if nothing is in the way', () => {
    expect(place([['a', 300, 200]]).placed.get('a')).toEqual({ left: 225, top: 160, choice: 0, isSmall: false });
  });

  it('stays in the picture and off the other things on it', () => {
    const corner = { left: 0, top: 390, right: 250, bottom: 500 };
    const { boxes } = place([['a', 20, 10], ['b', 960, 380], ['c', 100, 430]], [corner]);
    for (const box of boxes) {
      expect(Math.min(box.left, box.top)).toBeGreaterThanOrEqual(0);
      expect(box.right).toBeLessThanOrEqual(room.width);
      expect(box.bottom).toBeLessThanOrEqual(room.height);
      expect(covered(corner, box)).toBe(0);
    }
  });

  it('does not jump for a small advantage', () => {
    expect(place([['a', 300, 200]], [], new Map([['a', 1]])).placed.get('a')!.choice).toBe(1);
  });

  it('is only a mark without room, and whoever waits for the user keeps the name', () => {
    // Walls all around leave the place above the head, which both want.
    const walls = [{ left: 0, top: 0, right: 1000, bottom: 136 }, { left: 0, top: 0, right: 205, bottom: 500 }, { left: 395, top: 0, right: 1000, bottom: 500 }, { left: 0, top: 300, right: 1000, bottom: 500 }];
    const pair = (first: number, second: number) => place([['a', 280, 180, first], ['b', 330, 182, second]], walls).placed;
    expect([pair(2, 0).get('a')!.isSmall, pair(2, 0).get('b')!.isSmall]).toEqual([true, false]);
    expect([pair(0, 2).get('a')!.isSmall, pair(0, 2).get('b')!.isSmall]).toEqual([false, true]);
  });

  it('comes back only when there is a little more room than it needs', () => {
    const tight = [{ left: 0, top: 0, right: 1000, bottom: 157 }, { left: 0, top: 195, right: 266, bottom: 500 }, { left: 334, top: 195, right: 1000, bottom: 500 }];
    expect(place([['a', 300, 200]], tight).placed.get('a')!.isSmall).toBe(false);
    expect(place([['a', 300, 200]], tight, new Map([['a', 7]])).placed.get('a')!.isSmall).toBe(true);
  });
});

/**
 * One rule for every office: a name covers no other name, no corner, nobody
 * and no desk of somebody else. Whatever has no such place is a mark.
 */
// Much to compute: on a busy computer five seconds are not enough.
describe('names in the whole office', { timeout: 30_000 }, () => {
  const teams = (counts: number[], alone: number, closed: number): Omit<Wish, 'shape'> => ({
    teams: counts.map((count, at) => ({ id: `t${at}`, count })),
    closed: Array.from({ length: closed }, (_, at) => `c${at}`),
    alone,
  });
  const offices: [string, Omit<Wish, 'shape'>][] = [
    ['one team', teams([6], 1, 0)],
    ['two teams', teams([6, 4], 1, 0)],
    ['three teams', teams([1, 2, 6], 2, 1)],
    ['three full teams', teams([6, 6, 6], 4, 2)],
    ['four teams', teams([6, 4, 5, 3], 0, 1)],
    ['four full teams', teams([6, 6, 6, 6], 0, 2)],
  ];
  const DIRECTIONS = [[0, 0], [-0.8, 0], [-0.4, 0.2], [0.4, 0], [0.9, -0.2]] as const;

  function look(one: Omit<Wish, 'shape'>, width: number, [around, above]: readonly [number, number], seed: number, before = new Map<string, number>(), isTurning = false) {
    const size = { width, height: one.teams.length < 3 ? 440 : Math.max(480, width * 0.41) };
    const office = officeOf({ ...one, shape: size.width / size.height });
    const lens = makeLens();
    lens.fit(office, size, 56);
    lens.turn(around, above);
    lens.move(1);
    const { sight } = lens;
    const areas = [...office.areas, ...(office.open ? [office.open] : [])];
    const chairs = areas.flatMap(({ lead, seats }) => [...(lead ? [{ ...lead, rank: 1 }] : []), ...seats.map((seat) => ({ ...seat, rank: 2 }))]).filter((chair) => isInView(sight, chair));
    // Names are not equally long.
    const label = (id: string, wide: number, rank: number) => ({ id, size: { width: wide, height: 30 }, mark: MARK, rank });
    const plates = [
      ...chairs.map((chair, at) => deskPlate(sight, chair, 'claude', label(chair.key, 130 + ((at * 17 + seed * 29) % 43), at === 3 ? 0 : chair.rank))),
      ...(one.teams.length > 1 ? areas : areas.slice(1)).map((area) => areaPlate(sight, area, label(`area ${area.id}`, 150, 3))),
      ...office.rooms.map((room) => roomPlate(sight, room, label(`room ${room.id}`, width < 1000 ? 180 : 250, 2))),
    ];
    const seen = chairs.map((chair) => seenOf(sight, chair.key, chair, 'claude'));
    const corners: Box[] = [{ left: 4, top: size.height - 80, right: 130, bottom: size.height - 8 }, { left: width - 190, top: size.height - 44, right: width - 4, bottom: size.height - 8 }];
    const placed = placePlates(plates, { seen, room: size, taken: corners, mark: MARK, isTurning }, before);
    const choices = new Map([...placed].map(([id, { choice }]) => [id, choice]));
    const names = plates.map((plate) => ({ id: plate.id, isSmall: placed.get(plate.id)!.isSmall, box: boxOf(placed.get(plate.id)!, plate) }));
    return { names, seen, corners, choices };
  }

  it.each(offices)('cover nothing that has to be seen: %s', (_, one) => {
    const wrong: string[] = [];
    for (let width = 800; width < 1640; width += 60) {
      for (const direction of DIRECTIONS) {
        const { names, seen, corners } = look(one, width, direction, width % 7);
        const where = `at ${width}, turned ${direction.join('/')}`;
        names.forEach(({ id, isSmall, box }, at) => {
          for (const other of names.slice(at + 1)) if (covered(box, other.box) > 0) wrong.push(`${id} on ${other.id} ${where}`);
          if (corners.some((corner) => covered(corner, box) > 0)) wrong.push(`${id} on a corner ${where}`);
          for (const { id: who, figure, body } of seen) {
            // A mark can touch somebody by a pixel where the desks themselves cover each other.
            if (covered(figure, box) > (isSmall ? 0.03 : 0)) wrong.push(`${id} on ${who} ${where}`);
            if (who !== id && !isSmall && covered(body, box) > 0.06) wrong.push(`${id} on the desk of ${who} ${where}`);
          }
        });
      }
    }
    expect(wrong).toEqual([]);
  });

  it.each(offices)('come to rest, and do not flicker while the office is turned: %s', (_, one) => {
    for (const width of [812, 860, 1052, 1240, 1592]) {
      for (const direction of DIRECTIONS) {
        const first = look(one, width, direction, 1).choices;
        const second = look(one, width, direction, 1, first).choices;
        // Whatever was found once more is the end of it. A picture for every change would go on for ever.
        expect(Object.fromEntries(look(one, width, direction, 1, second).choices), `${width}, ${direction.join('/')}`).toEqual(Object.fromEntries(second));
      }
    }
    // Slowly to one side: a name becomes a mark once at most, and none comes back before the office stands still.
    let last = look(one, 1052, [0, 0], 1);
    for (let step = 1; step <= 60; step++) {
      const next = look(one, 1052, [step * 0.01, 0], 1, last.choices, true);
      const back = next.names.filter(({ id, isSmall }) => !isSmall && last.names.some((old) => old.id === id && old.isSmall));
      expect(back).toEqual([]);
      last = next;
    }
    const small = (names: { isSmall: boolean }[]) => names.filter(({ isSmall }) => isSmall).length;
    expect(small(look(one, 1052, [0.6, 0], 1, last.choices).names)).toBeLessThanOrEqual(small(last.names));
  });

  it('are nearly all there in a usual window', () => {
    const small = (at: number, width: number) => look(offices[at]![1], width, [0, 0], 0).names.filter(({ isSmall }) => isSmall).length;
    expect(small(0, 1052)).toBeLessThanOrEqual(1);
    expect(small(1, 1052)).toBeLessThanOrEqual(1);
    expect(small(2, 1052)).toBe(0);
    expect(small(2, 828)).toBeLessThanOrEqual(2);
    expect(small(4, 1052)).toBeLessThanOrEqual(3);
    expect(small(5, 1592)).toBeLessThanOrEqual(2);
  });
});
