import { describe, expect, it } from 'vitest';
import type { DeskEvent } from '../src/api/desks';
import { buildOf } from '../src/lib/floor/builds';
import { comingsOf, OPENS, placeOf, SETTLE, startsOf, WALK_IN } from '../src/lib/floor/comings';
import { isBlinking, moodOf } from '../src/lib/floor/mood';
import { cellsOf, FLY, movesAt, movesOf, shining, TALK, WALK, walkOf } from '../src/lib/floor/moves';
import { covered, hitAt, placePlates, type Box, type Plate } from '../src/lib/floor/plates';
import { walking } from '../src/lib/floor/ways';
import { EASY, isSoftware, isStuttering, pictureEvery, REST, viewOf, withGap } from '../src/lib/solid';

describe('solid or flat', () => {
  const fine = { chosen: null, hasRoom: true, hasGraphics: () => true, isMoving: true, gaveUp: null };

  it('is solid first', () => {
    expect(viewOf(fine)).toEqual({ view: 'solid', why: null, canChoose: true });
    expect(viewOf({ ...fine, chosen: 'flat' })).toEqual({ view: 'flat', why: null, canChoose: true });
  });

  it('gives way with a reason, and the user decides where that can help', () => {
    const cases = [
      [{ hasRoom: false }, 'narrow', false],
      [{ hasGraphics: () => false }, 'graphics', false],
      [{ gaveUp: 'graphics' as const }, 'graphics', false],
      [{ isMoving: false }, 'still', true],
      [{ gaveUp: 'slow' as const }, 'slow', true],
      [{ gaveUp: 'lost' as const }, 'lost', true],
      [{ gaveUp: 'missing' as const }, 'missing', true],
    ] as const;
    for (const [change, why, canChoose] of cases) {
      expect(viewOf({ ...fine, ...change })).toEqual({ view: 'flat', why, canChoose });
      // Whoever chose it gets it, unless there is nothing to show it with.
      const insists = viewOf({ ...fine, ...change, chosen: 'solid' });
      expect(insists.view).toBe(why === 'still' || why === 'slow' ? 'solid' : 'flat');
      // Whoever likes the flat one is not told why it is there.
      expect(viewOf({ ...fine, ...change, chosen: 'flat' }).why).toBeNull();
    }
  });

  it('does not look for graphics where there is no room anyway', () => {
    const hasGraphics = () => {
      throw new Error('asked');
    };
    expect(viewOf({ ...fine, hasRoom: false, hasGraphics }).why).toBe('narrow');
  });

  it('knows the names of what draws without a graphics card', () => {
    expect(isSoftware('ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero)), SwiftShader driver)')).toBe(true);
    expect(isSoftware('Mesa llvmpipe (LLVM 17.0.6, 256 bits)')).toBe(true);
    expect(isSoftware('Microsoft Basic Render Driver')).toBe(true);
    expect(isSoftware('ANGLE (Intel, Mesa Intel(R) UHD Graphics 620 (KBL GT2), OpenGL 4.6)')).toBe(false);
  });
});

describe('when it is drawn', () => {
  const calm = { isSeen: true, isBusy: false, hasLoops: false, idle: 0 };

  it('is not drawn as long as nothing moves', () => {
    expect(pictureEvery(calm)).toBeNull();
    expect(pictureEvery({ ...calm, hasLoops: true })).toBe(EASY);
    expect(pictureEvery({ ...calm, hasLoops: true, idle: REST })).toBeNull();
    expect(pictureEvery({ ...calm, isBusy: true, idle: REST })).toBe(0);
    expect(pictureEvery({ ...calm, isSeen: false, isBusy: true, hasLoops: true })).toBeNull();
  });

  it('notices that it is slow, but not a single pause', () => {
    const after = (...all: number[]) => all.reduce(withGap, [] as number[]);
    const many = (count: number, gap: number) => Array.from({ length: count }, () => gap);
    expect(isStuttering(after(...many(40, 17)))).toBe(false);
    expect(isStuttering(after(...many(40, 17), 3000, 17, 17))).toBe(false);
    expect(isStuttering(after(...many(10, 90)))).toBe(false);
    expect(isStuttering(after(...many(40, 17), ...many(24, 90)))).toBe(true);
    // Two pictures a second: nobody waits for 24 of them.
    expect(isStuttering(after(...many(4, 500)))).toBe(false);
    expect(isStuttering(after(...many(5, 500)))).toBe(true);
  });
});

describe('coming to work', () => {
  const chair = { x: 6.28, z: 0.09, turn: -0.3 };
  const roads = { way: [{ x: 0, z: -8 }, { x: 0, z: -2 }, { x: 5, z: -2 }, { x: 6.28, z: 0.09 }], visit: [{ x: 6.28, z: 0.09 }, { x: 5, z: -2 }, { x: 2, z: -3 }], host: { x: 0, z: -3.5 } };
  const sits = { far: 0, isBack: false };
  const at = (since: number, left: number | null = null, walk = sits) => placeOf('claude', chair, { since, left }, roads, walk);

  it('goes from the door to the chair, and then the light goes on', () => {
    expect(at(-0.1).isAway).toBe(true);
    expect(at(0)).toMatchObject({ x: 0, z: -8, y: 0, deed: 'walk', light: 0 });
    expect(at(WALK_IN / 2).deed).toBe('walk');
    expect(at(WALK_IN)).toMatchObject({ ...chair, y: buildOf('claude').sits, deed: 'sit', light: 0 });
    expect(at(WALK_IN + SETTLE).light).toBe(1);
    // Whoever was there before simply sits there.
    expect(at(Infinity)).toEqual(at(WALK_IN + SETTLE));
  });

  it('jumps nowhere on the way in, out, and to whoever leads', () => {
    const steps = Array.from({ length: 400 }, (_, one) => one / 200);
    const ways = [
      steps.map((time) => at(time)),
      steps.map((time) => at(Infinity, time)).filter(({ isAway }) => !isAway),
      steps.map((time) => at(Infinity, null, walkOf('a', [{ kind: 'walk', who: 'a', since: time * 1.4 }]))),
    ];
    for (const way of ways) for (let one = 1; one < way.length; one++) expect(Math.hypot(way[one]!.x - way[one - 1]!.x, way[one]!.y - way[one - 1]!.y, way[one]!.z - way[one - 1]!.z)).toBeLessThan(0.35);
  });

  it('leaves through the door', () => {
    expect(at(Infinity, 0)).toMatchObject({ y: buildOf('claude').sits, deed: 'walk' });
    const last = at(Infinity, WALK_IN - 0.001);
    expect(Math.hypot(last.x, last.z + 8)).toBeLessThan(0.01);
    expect(at(Infinity, WALK_IN).isAway).toBe(true);
  });

  it('lets several in one after the other, and nobody waits for long', () => {
    expect(startsOf([10, 10, 10])).toEqual([10, 10.35, 10.7]);
    expect(startsOf([10, 20, 5])).toEqual([10, 20, 5]);
    const crowd = startsOf(Array.from({ length: 20 }, () => 0));
    expect(Math.max(...crowd) + WALK_IN + SETTLE).toBeLessThanOrEqual(5);
    // Whoever was there before does not hold anybody up.
    expect(startsOf([-Infinity, 3, -Infinity])).toEqual([-Infinity, 3, -Infinity]);
  });

  it('opens an area before anybody comes into it', () => {
    const { starts, opens } = comingsOf([{ id: 'lead', area: 'a', came: 8 }, { id: 'one', area: 'a', came: 8 }, { id: 'alone', area: null, came: 7 }, { id: 'old', area: 'b', came: -Infinity }]);
    expect(opens.get('a')).toBe(8);
    expect(starts.get('lead')).toBe(8 + OPENS);
    expect(starts.get('one')).toBeGreaterThan(8 + OPENS);
    expect(starts.get('alone')).toBe(7);
    expect(starts.get('old')).toBe(-Infinity);
  });

  it('cuts corners without missing the ends', () => {
    const way = [{ x: 0, z: 0 }, { x: 0, z: 4 }, { x: 4, z: 4 }];
    expect(walking(way, 0)).toMatchObject({ x: 0, z: 0, turn: 0 });
    expect(walking(way, 1)).toMatchObject({ x: 4, z: 4 });
    const corner = walking(way, 0.5);
    expect(corner.x).toBeGreaterThan(0);
    expect(corner.z).toBeLessThan(4);
  });
});

describe('what passes between two desks', () => {
  const chiefs = new Map([['a', 'lead'], ['b', 'other']]);
  const event = (more: Partial<DeskEvent>): DeskEvent => ({ id: 'x', at: 1000, kind: 'told', from: 'a', to: 'lead', title: '', ...more });
  const kinds = (one: DeskEvent) => movesOf([{ event: one, since: 0.5 }], chiefs).map(({ kind, who }) => [kind, who]);

  it('is a letter, a visit or a brick, and only within a team', () => {
    expect(kinds(event({ kind: 'handed_out', from: 'lead', to: 'a' }))).toEqual([['letter', 'a']]);
    expect(kinds(event({ kind: 'told', from: 'lead', to: 'a' }))).toEqual([['letter', 'a']]);
    expect(kinds(event({ kind: 'returned' }))).toEqual([['walk', 'a']]);
    expect(kinds(event({ kind: 'merged', to: null }))).toEqual([['brick', 'a']]);
    expect(kinds(event({ kind: 'cut_off' }))).toEqual([]);
    expect(kinds(event({ kind: 'asked', to: null }))).toEqual([]);
    expect(kinds(event({ from: 'b', to: 'lead' }))).toEqual([]);
  });

  it('looks the same from both directions', () => {
    const events = [event({ at: 1000 }), event({ at: 1500, kind: 'handed_out', from: 'lead', to: 'a' }), event({ at: 1900, kind: 'merged', to: null })];
    const moments = Array.from({ length: 90 }, (_, one) => 900 + one * 50);
    const look = (at: number) => JSON.stringify(movesAt(events, chiefs, at, 600));
    expect(moments.toReversed().map(look).toReversed()).toEqual(moments.map(look));
    expect(movesAt(events, chiefs, 1000, 600)).toHaveLength(1);
    expect(movesAt(events, chiefs, 999, 600)).toHaveLength(0);
  });

  it('goes there, talks and goes back', () => {
    const walk = (since: number) => walkOf('a', [{ kind: 'walk', who: 'a', since }]);
    expect(walk(0)).toEqual({ far: 0, isBack: false });
    expect(walk(WALK + TALK / 2)).toEqual({ far: 1, isBack: false });
    expect(walk(WALK + TALK + WALK / 2).isBack).toBe(true);
    expect(walk(WALK + TALK + WALK / 2).far).toBeCloseTo(0.5);
    expect(walkOf('b', [{ kind: 'walk', who: 'a', since: 1 }]).far).toBe(0);
  });

  it('lights the line from where it comes', () => {
    expect(shining({ kind: 'letter', who: 'a', since: FLY / 2 })).toEqual([0, 0.5]);
    expect(shining({ kind: 'brick', who: 'a', since: FLY / 2 })).toEqual([0.5, 1]);
  });

  it('shows steps as cells, and the last one only at the end', () => {
    expect(cellsOf([2, 5])).toEqual({ lit: 2, all: 5 });
    expect(cellsOf(null)).toEqual({ lit: 0, all: 0 });
    expect(cellsOf([39, 40])).toEqual({ lit: 9, all: 10 });
    expect(cellsOf([40, 40])).toEqual({ lit: 10, all: 10 });
  });
});

describe('faces', () => {
  it('frown only if something has failed', () => {
    const states = ['working', 'in_line', 'your_turn', 'done', 'halted', 'failed', 'unclear', 'absent'] as const;
    expect(states.filter((state) => moodOf(state).frown > 0)).toEqual(['failed']);
    expect(states.filter((state) => moodOf(state).mouth < 0)).toEqual(['failed']);
    // As in the flat view.
    expect(states.filter((state) => moodOf(state).eyes === 0)).toEqual(['halted', 'unclear', 'absent']);
  });

  it('blink now and then', () => {
    const times = Array.from({ length: 1000 }, (_, at) => at / 50);
    const part = times.filter((time) => isBlinking(time, 3)).length / times.length;
    expect(part).toBeGreaterThan(0.01);
    expect(part).toBeLessThan(0.06);
  });
});

describe('names', () => {
  const room = { width: 1000, height: 500 };
  const face = (x: number, y: number): Box => ({ left: x - 30, right: x + 30, top: y, bottom: y + 40 });
  const far: Box = { left: -9, right: -8, top: -9, bottom: -8 };
  const plate = (id: string, x: number, y: number): Plate => ({
    ...{ id, width: 150, height: 30, near: y + 120 },
    wishes: [[x - 75, y - 40], [x - 120, y - 40], [x - 30, y - 40], [x - 75, y + 120], [x - 190, y + 5], [x + 40, y + 5], [x - 75, y - 76], [x - 120, y - 76], [x - 30, y - 76]],
  });
  const place = (spots: [string, number, number][], taken: Box[] = [], before = new Map<string, number>()) => {
    const plates = spots.map(([id, x, y]) => plate(id, x, y));
    const seen = spots.map(([id, x, y]) => ({ id, face: face(x, y), sign: far, body: far }));
    const placed = placePlates(plates, seen, room, taken, before);
    const boxes = [...placed.values()].map(({ left, top }) => ({ left, top, right: left + 150, bottom: top + 30 }));
    return { placed, boxes, faces: seen.map((one) => one.face) };
  };

  it('stand above the head if nothing is in the way', () => {
    const { placed } = place([['a', 300, 200]]);
    expect(placed.get('a')).toEqual({ left: 225, top: 160, choice: 0 });
  });

  it('cover neither each other nor a face', () => {
    const { boxes, faces } = place([['a', 300, 200], ['b', 380, 210], ['c', 340, 150], ['d', 500, 240], ['e', 640, 200], ['f', 700, 230], ['g', 760, 160]]);
    boxes.forEach((box, at) => {
      boxes.forEach((other, one) => at !== one && expect(covered(box, other)).toBe(0));
      for (const other of faces) expect(covered(other, box)).toBe(0);
    });
  });

  it('stay in the picture and off the other things on it', () => {
    const corner = { left: 0, top: 390, right: 250, bottom: 500 };
    const { boxes } = place([['a', 20, 10], ['b', 990, 470]], [corner]);
    for (const { left, top, right, bottom } of boxes) {
      expect(Math.min(left, top)).toBeGreaterThanOrEqual(0);
      expect(right).toBeLessThanOrEqual(room.width);
      expect(bottom).toBeLessThanOrEqual(room.height);
    }
    expect(covered(place([['a', 100, 430]], [corner]).boxes[0]!, corner)).toBe(0);
  });

  it('do not jump for a small advantage', () => {
    expect(place([['a', 300, 200]], [], new Map([['a', 1]])).placed.get('a')!.choice).toBe(1);
  });

  it('and desks are hit where they are seen, the front one first', () => {
    const box = { left: 0, top: 0, right: 10, bottom: 10 };
    expect(hitAt([{ id: 'back', box, away: 9 }, { id: 'front', box, away: 5 }], 5, 5)).toBe('front');
    expect(hitAt([{ id: 'back', box, away: 9 }], 50, 5)).toBeNull();
  });
});
