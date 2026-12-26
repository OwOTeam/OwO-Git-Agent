import { PerspectiveCamera, Vector3 } from 'three';
import { describe, expect, it } from 'vitest';
import type { Desk, DeskSpell, DeskState } from '../src/api/desks';
import { ANGLE, eyeOf, fitted, HOME, lookedAt, onScreen, turned, zoomed } from '../src/lib/floor/camera';
import { capacity, officeOf, type Office, type Wish } from '../src/lib/floor/office';
import { areaPlate, covered, deskPlate, placePlates, roomPlate, seenOf, type Box } from '../src/lib/floor/plates';
import { openTeams, isAwake, type Team } from '../src/lib/floor/teams';
import { ahead, apart, walking, wayBetween } from '../src/lib/floor/ways';
import { makeLens } from '../src/features/desks/solid/lens';
import { lookAt } from '../src/lib/desks';
import { seated } from '../src/lib/seats';

const chairsOf = ({ areas, open }: Office) => [...areas.flatMap(({ lead, seats }) => [lead!, ...seats]), ...(open?.seats ?? [])];

const wish = (counts: number[], alone = 0, closed = 0, shape = 2.3): Wish => ({
  teams: counts.map((count, at) => ({ id: `t${at}`, count })),
  closed: Array.from({ length: closed }, (_, at) => `c${at}`),
  alone,
  shape,
});

const OFFICES: [string, Wish][] = [
  ['one small team', wish([2])],
  ['one large team', wish([6])],
  ['one team and four who work alone', wish([6], 4)],
  ['one team with a room beside it', wish([5], 1, 2)],
  ['two teams', wish([3, 6])],
  ['two teams, rooms and single desks', wish([6, 6], 2, 3)],
  ['three teams', wish([6, 4, 1])],
  ['three teams and six who work alone', wish([6, 6, 6], 6, 5)],
  ['four teams', wish([6, 6, 6, 6])],
  ['four teams, a room and four alone', wish([4, 3, 2, 1], 4, 1)],
  ['nobody who leads', wish([], 5)],
  ['one who works alone', wish([], 1)],
];

describe('the plan of the office', () => {
  for (const shape of [1.5, 2.3, 3.4]) {
    it.each(OFFICES)(`gives everybody a place and a way to it: %s, ${shape}`, (_, one) => {
      const office = officeOf({ ...one, shape });
      const chairs = chairsOf(office);
      expect(chairs).toHaveLength(one.teams.reduce((all, { count }) => all + count + 1, one.alone));
      expect(office.rooms.map(({ id }) => id)).toEqual(one.closed);
      for (const chair of chairs) {
        // On the floor, also with the desk around it.
        expect(Math.abs(chair.x) + 1.4).toBeLessThanOrEqual(office.half);
        expect(chair.z - 1.4).toBeGreaterThanOrEqual(office.back);
        expect(chair.z + 0.9).toBeLessThanOrEqual(office.front);
        for (const other of chairs) if (other !== chair) expect(apart(chair, other), `${chair.key} and ${other.key}`).toBeGreaterThan(3);
        for (const room of office.rooms) expect(Math.abs(room.x - chair.x) > 3.2 || Math.abs(room.z - chair.z) > 2.2, `${chair.key} and ${room.id}`).toBe(true);
        expect(apart(chair, office.bench), chair.key).toBeGreaterThan(2);

        const way = wayBetween(office.paths, 'door', chair.key);
        expect(way.length, chair.key).toBeGreaterThan(2);
        expect(way[0]).toEqual(office.door);
        expect(apart(way.at(-1)!, ahead(chair, -0.95))).toBeLessThan(0.001);
        // Nobody walks over a desk.
        for (let part = 0; part <= 1; part += 0.02) {
          const at = walking(way, part);
          for (const other of chairs) if (other !== chair) expect(apart(at, ahead(other, 0.25)), `${chair.key} at ${other.key}`).toBeGreaterThan(0.8);
        }
        if (chair.guest) {
          const area = chair.key.split('/')[0]!;
          const visit = wayBetween(office.paths, chair.key, `${area}/guest ${chair.key.split('/')[1]}`);
          expect(visit.length).toBeGreaterThan(2);
        }
      }
    });
  }

  it('keeps the chairs of the others when somebody comes', () => {
    const [few, more] = [officeOf(wish([2, 5])), officeOf(wish([3, 5]))];
    expect(more.areas[0]!.seats.slice(0, 2)).toEqual(few.areas[0]!.seats);
    expect(more.areas[1]).toEqual(few.areas[1]);
  });

  it('gives a large team more floor than a small one', () => {
    const { areas, half, door } = officeOf(wish([1, 2, 6], 2));
    expect(areas[2]!.half).toBeGreaterThan(areas[1]!.half * 1.2);
    // The rows and columns stay in line, and all of it is used.
    expect(areas[0]!.half).toBe(areas[2]!.half);
    expect(areas[0]!.x - areas[0]!.half).toBeCloseTo(-half);
    expect(areas[1]!.x + areas[1]!.half).toBeCloseTo(half);
    expect(door.x).toBeGreaterThan(0);
  });

  it('puts two side by side, and three or four in two rows', () => {
    const middles = (count: number) => officeOf(wish(Array.from({ length: count }, () => 4))).areas.map(({ x, z }) => [Math.sign(x), Math.sign(z)]);
    expect(middles(1)).toEqual([[0, 0]]);
    expect(middles(2)).toEqual([[-1, 0], [1, 0]]);
    expect(middles(4)).toEqual([[-1, -1], [1, -1], [-1, 1], [1, 1]]);
    expect(middles(3)).toEqual(middles(4).slice(0, 3));
  });

  it('knows how many fit beside the areas', () => {
    expect(capacity(0, 0, 0)).toEqual({ rooms: 0, alone: 6 });
    expect(capacity(1, 6, 0)).toEqual({ rooms: 0, alone: 4 });
    expect(capacity(1, 2, 9)).toEqual({ rooms: 2, alone: 1 });
    expect(capacity(3, 6, 1)).toEqual({ rooms: 1, alone: 6 });
    expect(capacity(4, 6, 3)).toEqual({ rooms: 3, alone: 2 });
  });
});

describe('the camera', () => {
  const size = { width: 1060, height: 460 };

  it('says where something is exactly as the one that draws', () => {
    const view = { around: 0.4, above: 0.7, zoom: 1.3, x: 2, z: -1 };
    const real = new PerspectiveCamera(ANGLE, size.width / size.height, 5, 900);
    const [eye, at] = [eyeOf(view, 90), lookedAt(view)];
    real.position.set(eye.x, eye.y, eye.z);
    real.lookAt(at.x, at.y, at.z);
    real.updateMatrixWorld();
    for (const [x, y, z] of [[0, 0, 0], [-9, 2.5, -4], [7, 1, 6]] as const) {
      const point = new Vector3(x, y, z).project(real);
      const found = onScreen({ x, y, z }, view, 90, size);
      expect(found.x).toBeCloseTo(((point.x + 1) / 2) * size.width, 3);
      expect(found.y).toBeCloseTo(((1 - point.y) / 2) * size.height, 3);
    }
  });

  it('goes as near as it can with everything in the picture', () => {
    const corners = [[-20, 0, -8], [20, 0, -8], [-20, 0, 7], [20, 0, 7]].map(([x, y, z]) => ({ point: { x: x!, y: y!, z: z! }, above: 40 }));
    const { far, view } = fitted(corners, size, 0.62);
    const spots = corners.map(({ point }) => onScreen(point, view, far, size));
    for (const { x, y } of spots) {
      expect(x).toBeGreaterThan(9);
      expect(x).toBeLessThan(size.width - 9);
      expect(y).toBeGreaterThan(49);
      expect(y).toBeLessThan(size.height - 9);
    }
    expect(Math.min(...spots.map(({ x }) => Math.min(x, size.width - x)))).toBeLessThan(30);
  });

  it('does not go through the floor or behind the wall', () => {
    expect(turned(HOME, 9, -9)).toMatchObject({ around: 0.95, above: 0.38 });
    expect(zoomed(HOME, 100).zoom).toBe(2.6);
    expect(zoomed(HOME, 0).zoom).toBe(0.7);
  });
});

const spell = (from: number, state: DeskState): DeskSpell => ({ from, to: null, state, doing: { kind: 'thinks' }, step: null, steps: null });
const desk = (id: string, from: number, state: DeskState, chief: string | null = null): Desk => ({
  ...{ agent: 'claude', id, before: [], title: id, role: null, is_helper: false, live: false, chief, leads: chief === null, below: 0, model: null, folder: '/p', branch: null },
  ...{ asked: [], items: [], spells: [spell(from, state)] },
});

describe('areas for teams', () => {
  const NOW = 100_000;
  const team = (id: string, ago: number, state: DeskState = 'done'): Team => ({ lead: desk(id, NOW - ago, state), members: [desk(`${id}1`, NOW - ago - 10, 'done', id)] });
  const awake = (one: Team) => isAwake(one, (who) => lookAt(who, [], NOW), NOW);

  it('gives one to whoever is at work or was within the last hour', () => {
    const teams = [team('a', 60), team('b', 4000), team('c', 9000, 'working')];
    expect(openTeams([], teams, awake, [])).toEqual(['a', 'c']);
    // Somebody always has one.
    expect(openTeams([], [team('x', 9000), team('y', 5000)], awake, [])).toEqual(['y']);
  });

  it('moves nobody when another one comes', () => {
    const teams = [team('a', 60), team('b', 50), team('c', 40)];
    expect(openTeams(['a', 'b'], teams, awake, [])).toEqual(['a', 'b', 'c']);
    // The free place is taken, and the one behind it stays.
    expect(openTeams(['a', 'b', 'c'], [teams[0]!, teams[2]!, team('d', 5)], awake, [])).toEqual(['a', 'd', 'c']);
  });

  it('gives a fifth one a place only if the user wants it, instead of the quietest', () => {
    const teams = [team('a', 60), team('b', 900), team('c', 40), team('d', 30), team('e', 5)];
    const before = ['a', 'b', 'c', 'd'];
    expect(openTeams(before, teams, awake, [])).toEqual(before);
    expect(openTeams(before, teams, awake, ['e'])).toEqual(['a', 'e', 'c', 'd']);
    // With room for it, nobody has to go.
    expect(openTeams(['a'], [team('a', 60), team('r', 9000)], awake, ['r'])).toEqual(['a', 'r']);
  });

  it('gives fewer seats where there is less room', () => {
    const members = ['a', 'b', 'c'].map((id, at) => desk(id, NOW - at, at === 2 ? 'working' : 'done'));
    expect(seated([], members, (who) => lookAt(who, [], NOW), 2).toSorted()).toEqual(['a', 'c']);
  });
});

describe('names in the whole office', () => {
  const NARROW = { width: 812, height: 440 };
  const USUAL = { width: 1032, height: 440 };
  const TALL = { width: 1052, height: 480 };
  const WIDE = { width: 1592, height: 660 };
  /** One line from afar, and two where there is room. */
  const [ONE, TWO] = [{ width: 172, height: 30 }, { width: 212, height: 47 }];
  const cases = [
    ['one team', wish([6]), USUAL, TWO],
    ['one team and one who works alone', wish([6], 1), USUAL, TWO],
    ['one team and one who works alone, wide', wish([6], 1), WIDE, TWO],
    ['one team and one who works alone, narrow', wish([6], 1), NARROW, ONE],
    ['two teams', wish([6, 4], 1), TALL, ONE],
    ['three teams', wish([1, 2, 6], 2, 1), TALL, ONE],
    ['three teams, narrow', wish([1, 2, 6], 2, 1), { width: 828, height: 480 }, ONE],
    ['three teams, wide', wish([1, 2, 6], 2, 1), WIDE, ONE],
    ['four teams', wish([6, 4, 5, 3], 0, 1), WIDE, ONE],
  ] as const;

  it.each(cases)('cover neither each other nor a face: %s', (_, one, size, name) => {
    const office = officeOf({ ...one, shape: size.width / size.height });
    const lens = makeLens();
    lens.fit(office, size, 56);
    const { sight } = lens;
    const all = [...office.areas, ...(office.open ? [office.open] : [])];
    const chairs = chairsOf(office);
    const signs = one.teams.length > 1 ? all : office.open ? [office.open] : [];
    const plates = [
      ...chairs.map((chair) => deskPlate(sight, chair.key, chair, 'claude', name)),
      ...signs.map((area) => areaPlate(sight, area.id, area, { width: 150, height: 30 })),
      ...office.rooms.map((room) => roomPlate(sight, room.id, room, { width: size.width < 1000 ? 170 : 240, height: 30 })),
    ];
    const seen = chairs.map((chair) => seenOf(sight, chair.key, chair, 'claude'));
    const taken: Box[] = [{ left: 4, top: size.height - 80, right: 130, bottom: size.height - 8 }, { left: size.width - 190, top: size.height - 44, right: size.width - 4, bottom: size.height - 8 }];
    const placed = placePlates(plates, seen, size, taken, new Map());
    const boxes = plates.map(({ id, width, height }) => {
      const { left, top } = placed.get(id)!;
      return { id, box: { left, top, right: left + width, bottom: top + height } };
    });
    const clashes = boxes.flatMap(({ id, box }, at) => boxes.slice(at + 1).filter((other) => covered(box, other.box) > 0).map((other) => `${id} on ${other.id}`));
    expect(clashes).toEqual([]);
    expect(boxes.filter(({ box }) => taken.some((one) => covered(box, one) > 0)).map(({ id }) => id)).toEqual([]);
    const hidden = seen.flatMap(({ face }, at) => boxes.filter(({ box }) => covered(face, box) > 0.35).map(({ id }) => `${id} on the face of ${chairs[at]!.key}`));
    expect(hidden).toEqual([]);
    if (size.width < 1000) return;
    // Otherwise it would look like the name of whoever sits there.
    const strange = seen.flatMap(({ id, body }) => boxes.filter((other) => other.id !== id && covered(body, other.box) > 0.4).map((other) => `${other.id} on ${id}`));
    expect(strange).toEqual([]);
  });
});
