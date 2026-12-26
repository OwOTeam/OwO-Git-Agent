// The plan of the whole office: which area is where, the door, the passage with
// the table for the tests, and the rooms of teams that rest. Nothing in here
// draws, so all of it can be tested.

import { circle, columns, LANE, LEAD, singles, type Seat, type Shape } from './areas';
import type { Paths, Place, Point } from './ways';

/** So many teams have an area of their own. The others have a room at the wall. */
export const AREAS = 4;
/** More desks than these are not drawn for conversations that work alone. */
const ALONE = 6;

/** A seat of the office. Its key is the name of its chair among the points. */
export interface Chair extends Seat {
  key: string;
}

export interface Area extends Point {
  id: string;
  half: number;
  back: number;
  front: number;
  lead: Chair | null;
  seats: Chair[];
  pile: Point;
}

export interface Office {
  half: number;
  back: number;
  front: number;
  /** How steep one looks down on it. Two rows of areas need more. */
  above: number;
  door: Point;
  /** The tests run here, one after the other. */
  bench: Place;
  areas: Area[];
  /** Single desks for conversations that work alone. */
  open: Area | null;
  /** Teams that rest. */
  rooms: (Point & { id: string })[];
  /** Kept free, for about one and a half desks. */
  spare: Point;
  /** Nobody uses these places at the wall now. */
  empty: Point[];
  paths: Paths;
}

export interface Wish {
  teams: { id: string; count: number }[];
  closed: string[];
  alone: number;
  /** The width of the picture divided by its height. */
  shape: number;
}

const between = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** Places at the wall behind the areas, for rooms and for single desks. */
const placesAtWall = (teams: number, largest: number) => (teams > 1 ? 5 : teams === 1 ? (largest > 4 ? 4 : 3) : 0);

/** How many rooms and single desks there are at most. What is left over is only listed. */
export function capacity(teams: number, largest: number, closed: number): { rooms: number; alone: number } {
  const places = placesAtWall(teams, largest);
  if (teams === 0) return { rooms: 0, alone: ALONE };
  if (teams === 3) return { rooms: Math.min(closed, places), alone: ALONE };
  const rooms = Math.min(closed, places - 1);
  return { rooms, alone: places - rooms };
}

/** How deep the places at the wall are. */
const WALL = 4.3;
/** Half of the passage between two areas. */
const PASSAGE = 1.8;

/** Puts together what is described around different middles. */
function makePaths() {
  const paths: Paths = { points: {}, links: [] };
  const add = (id: string, { lead, seats, paths: own, pile, ...rest }: Shape, x: number, z: number, count: number): Area => {
    const moved = (point: Point): Point => ({ x: point.x + x, z: point.z + z });
    for (const [name, point] of Object.entries(own.points)) paths.points[`${id}/${name}`] = moved(point);
    for (const [a, b] of own.links) paths.links.push([`${id}/${a}`, `${id}/${b}`]);
    const chair = (seat: Seat, key: string): Chair => ({
      ...seat,
      ...moved(seat),
      guest: seat.guest && moved(seat.guest),
      line: seat.line && [moved(seat.line[0]), moved(seat.line[1]), moved(seat.line[2]), moved(seat.line[3])],
      key: `${id}/${key}`,
    });
    return { id, x, z, half: rest.half, back: z + rest.back, front: z + rest.front, lead: lead && chair(lead, LEAD), seats: seats.slice(0, count).map((seat, at) => chair(seat, `${at}`)), pile: moved(pile) };
  };
  return { paths, add };
}

/** At the wall: rooms from the left, then single desks, and the last place stays free. */
function wall(half: number, back: number, door: Point, teams: number, places: number) {
  const width = teams > 1 ? half - 2.6 : 2 * half - 4.8;
  // Beside the door in the corner, or left and right of the one in the middle.
  const sides = teams > 1 ? [-half + 0.3, door.x + 2.3] : [-half + 0.3];
  const each = Math.ceil((places + (teams > 1 ? 1 : 0)) / sides.length);
  return sides.flatMap((start) => Array.from({ length: each }, (_, at) => ({ x: start + ((at + 0.5) * width) / each, z: back + 2.7 })));
}

/**
 * One team has the whole office. Two are side by side, and three or four in two
 * rows. Seats are given by their number, so nobody moves when others come.
 */
export function officeOf({ teams, closed, alone, shape }: Wish): Office {
  const { paths, add } = makePaths();
  const largest = Math.max(0, ...teams.map(({ count }) => count));
  const two = teams.length > 2;
  let areas: Area[] = [];
  let open: Area | null = null;
  let half: number;
  if (teams.length === 0) {
    open = add('open', singles(alone, between(shape / 2.4, 0.9, 1.2)), 0, 0, alone);
    half = open.half;
  } else if (teams.length === 1) {
    const kind = circle(largest, between((shape * 4.96) / (largest > 4 ? 12.9 : 9.7), 0.8, 1.34));
    areas = teams.map(({ id, count }) => add(id, kind, 0, 0, count));
    half = kind.half;
  } else {
    const kind = two ? circle(largest, between((0.8 * shape) / 2.15, 0.8, 1.05)) : columns(largest, between(shape / 2.4, 1, 1.25));
    const right = kind.half + PASSAGE;
    const near = two ? { back: -PASSAGE - kind.front, front: PASSAGE - kind.back } : { back: 0, front: 0 };
    const middles = [{ x: -right, z: near.back }, { x: right, z: near.back }, { x: -right, z: near.front }, { x: right, z: near.front }];
    areas = teams.map(({ id, count }, at) => add(id, kind, middles[at]!.x, middles[at]!.z, count));
    if (teams.length === 3 && alone > 0) open = add('open', singles(alone, (kind.half - 2.6) / 5), middles[3]!.x, middles[3]!.z, alone);
    half = right + kind.half;
  }

  const first = Math.min(...[...areas, ...(open ? [open] : [])].map(({ back }) => back));
  const front = Math.max(3, ...[...areas, ...(open ? [open] : [])].map((area) => area.front));
  const atWall = open ? 0 : alone;
  const hasWall = teams.length === 2 || closed.length + atWall > 0;
  const back = first - (hasWall ? WALL : 0);
  const door = { x: teams.length > 1 ? 0 : half - 2.1, z: back };
  const places = hasWall ? wall(half, back, door, teams.length, placesAtWall(teams.length, largest)) : [];
  paths.points.door = door;
  paths.points.hall = { x: door.x, z: hasWall ? back + 0.65 : LANE };
  paths.links.push(['door', 'hall']);
  if (atWall > 0) {
    const desks = places.slice(closed.length, closed.length + atWall);
    open = {
      id: 'open',
      ...{ x: 0, z: back + 2.7, half, back, front: back + WALL + 0.8, lead: null, pile: { x: 0, z: 0 } },
      seats: desks.map(({ x, z }, at) => ({ x, z, turn: 0, guest: null, line: null, key: `open/${at}` })),
    };
    desks.forEach(({ x, z }, at) => {
      paths.points[`open/${at}`] = { x, z: z - 0.95 };
      paths.points[`open/behind ${at}`] = { x, z: back + 0.65 };
      paths.links.push([`open/${at}`, `open/behind ${at}`], [`open/behind ${at}`, 'hall']);
    });
  }
  const bench = connect(paths, areas, open, door);
  return {
    ...{ half, back, front, door, bench, areas, open, paths },
    above: two ? 0.78 : 0.62,
    empty: places.slice(closed.length + atWall, teams.length > 1 ? -1 : undefined),
    rooms: closed.map((id, at) => ({ id, x: places[at]!.x, z: back + 1.75 })),
    // Beside the desks in front, in the empty quarter, or the last place at the wall.
    spare: teams.length === 2 || teams.length === 4 ? (places.at(-1) ?? { x: half - 3, z: front - 1.6 }) : { x: half - 2.8, z: front - 1.8 },
  };
}

/** From the door to every area, around the table for the tests. Says where the table stands. */
function connect(paths: Paths, areas: Area[], open: Area | null, door: Point): Place {
  const { points, links } = paths;
  if (areas.length < 2) {
    const id = areas[0]?.id ?? 'open';
    points.lane = { x: door.x, z: LANE };
    links.push(['hall', 'lane'], ['lane', `${id}/lane right`]);
    return { x: 0, z: areas.length ? 1.05 : -0.8, turn: 0 };
  }
  const [left, right, nearLeft, nearRight] = areas.map(({ id }) => id);
  if (areas.length === 2) {
    points['hall gate'] = { x: 0, z: points[`${left}/gate right`]!.z };
    links.push(['hall', 'hall gate'], ['hall gate', `${left}/gate right`], ['hall gate', `${right}/gate left`]);
    return { x: 0, z: 2.4, turn: Math.PI / 2 };
  }
  points['hall back'] = { x: 0, z: points[`${left}/lane right`]!.z };
  points['hall middle'] = { x: 0, z: -1.4 };
  points['hall left'] = { x: -2.7, z: 0 };
  points['hall right'] = { x: 2.7, z: 0 };
  links.push(['hall', 'hall back'], ['hall back', `${left}/lane right`], ['hall back', `${right}/lane left`], ['hall back', 'hall middle']);
  links.push(['hall middle', 'hall left'], ['hall middle', 'hall right'], ['hall left', `${nearLeft}/lane right`]);
  const fourth = nearRight ?? (open && open.back > 0 ? open.id : null);
  if (fourth) links.push(['hall right', `${fourth}/lane left`]);
  return { x: 0, z: 0, turn: 0 };
}
