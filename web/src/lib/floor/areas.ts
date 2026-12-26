// The areas of the office, each around its own middle: where whoever leads sits,
// where the others sit, and the points between them that people walk over.

import { ahead, type Curve, type Paths, type Place, type Point } from './ways';

export interface Seat extends Place {
  /** Where somebody from here stands to talk to whoever leads. */
  guest: Point | null;
  /** The line on the floor from whoever leads. */
  line: Curve | null;
}

export interface Shape {
  /** From the middle to its sides, and where it begins and ends. */
  half: number;
  back: number;
  front: number;
  lead: Seat | null;
  seats: Seat[];
  /** What has been merged is piled up here. */
  pile: Point;
  paths: Paths;
}

/** From the middle of a desk to its chair. */
export const CHAIR = -0.95;
/** Behind the chairs at the wall there is room to walk. */
export const LANE = -6.3;
export const SIDES = [-1, 1] as const;

/** Points of a seat are called `lead`, `0`, `1` and so on; the others have longer names. */
export const LEAD = 'lead';

const plus = ({ x, z }: Point, right: number, near: number): Point => ({ x: x + right, z: z + near });
const long = (x: number, z: number, length: number): [number, number] => [(x / Math.hypot(x, z)) * length, (z / Math.hypot(x, z)) * length];
const seat = (x: number, z: number, turn: number, guest: Point | null = null, line: Curve | null = null): Seat => ({ x, z, turn, guest, line });

function addSeats(paths: Paths, lead: Seat | null, seats: Seat[]) {
  if (lead) paths.points[LEAD] = ahead(lead, CHAIR);
  seats.forEach((one, at) => {
    paths.points[at] = ahead(one, CHAIR);
    paths.points[`behind ${at}`] = ahead(one, CHAIR - 1.2);
    paths.links.push([`${at}`, `behind ${at}`]);
    if (one.guest) paths.points[`guest ${at}`] = one.guest;
  });
}

/** From the seat in the middle of a side, over the front, to the back: left and right in turns. */
const AROUND = [
  { x: 6.75, z: 2.2, turn: 0.3, guest: { x: 3.1, z: -2.85 } },
  { x: 2.75, z: 4, turn: 0.1, guest: { x: 2.5, z: -1.6 } },
  { x: 9.9, z: -2.1, turn: 0.52, guest: { x: 3.15, z: -4.2 } },
];

/** Half of a circle around whoever leads, as in the picture that was approved. `wider` moves the sides apart. */
export function circle(count: number, wider: number): Shape {
  const seats = Array.from({ length: count }, (_, at) => {
    const side = SIDES[at % 2]!;
    const order = Math.floor(at / 2);
    const { x, z, turn, guest } = AROUND[order]!;
    const place = { x: side * x * wider, z, turn: -side * turn };
    return seat(place.x, place.z, place.turn, { x: side * guest.x, z: guest.z }, circleLine(place, side, order));
  });
  const lead = seat(0, -3.55, 0);
  const half = (count > 4 ? 12.9 : 9.7) * wider;
  const gap = count > 4 ? (3.05 + 9.9 * wider - 1.75) / 2 : 5.2;
  const paths: Paths = { points: { 'lane middle': { x: 0, z: LANE } }, links: [['lane middle', LEAD]] };
  addSeats(paths, lead, seats);
  for (const [name, side] of [['left', -1], ['right', 1]] as const) {
    paths.points[`lane ${name}`] = { x: side * gap, z: LANE };
    paths.points[`gap ${name}`] = { x: side * gap, z: -0.6 };
    paths.points[`front ${name}`] = { x: side * 2.4, z: -0.35 };
    paths.links.push(['lane middle', `lane ${name}`], [`lane ${name}`, `gap ${name}`], [`gap ${name}`, `front ${name}`]);
  }
  paths.links.push(['front left', 'front right']);
  seats.forEach((_, at) => {
    const name = at % 2 ? 'right' : 'left';
    const isAtBack = at > 3;
    paths.links.push([`behind ${at}`, `${isAtBack ? 'lane' : 'gap'} ${name}`], [`guest ${at}`, `gap ${name}`], [`guest ${at}`, `front ${name}`]);
    if (at === 2 || at === 3) paths.links.push([`behind ${at}`, `front ${name}`]);
  });
  return { half, back: LANE - 1, front: count > 2 ? 6.65 : 4.5, lead, seats, pile: { x: 4.5, z: -4.6 }, paths };
}

function circleLine({ x, z }: Point, side: number, order: number): Curve {
  if (order === 2) {
    const from = { x: side * 3.02, z: -3.1 };
    const to = plus({ x, z: z - 0.3 }, ...long(-side * 1.9, -0.5, 2.14));
    return [from, plus(from, side * 1.4, 0), plus(to, -side * 1.4, 0), to];
  }
  // The nearer the desk is to the middle, the further in front its line begins.
  const from = order === 1 ? { x: side * 0.55, z: -0.62 } : { x: side * 1.3, z: -0.84 };
  const inward = [-side * 1.9, -1.7] as const;
  const to = plus({ x, z: z - 0.3 }, ...long(...inward, 2.14));
  return [from, plus(from, 0, 1.6), plus(to, ...long(...inward, 1.5)), to];
}

/** The first desk, and how far one row is from the next. */
const HEAD = -5.2;
const PITCH = 3.75;
const GATE = HEAD + 1.95;

/** Two columns with an aisle between them. For two teams side by side. */
export function columns(count: number, wider: number): Shape {
  const rows = Math.max(1, Math.ceil(count / 2));
  const x = 4.3 * wider;
  const row = (at: number) => HEAD + 0.25 + (Math.floor(at / 2) + 1) * PITCH;
  const guests = [{ x: 2.8, z: HEAD + 1.35 }, { x: 1.5, z: GATE + 0.25 }, { x: 2.95, z: HEAD - 0.2 }];
  const seats = Array.from({ length: count }, (_, at) => {
    const side = SIDES[at % 2]!;
    const guest = guests[Math.floor(at / 2)]!;
    const from = { x: side * 0.5, z: HEAD + 1.3 };
    const to = { x: side * (x - 2.14), z: row(at) - 0.35 };
    const line: Curve = [from, { x: from.x, z: to.z - 1 }, { x: from.x, z: to.z }, to];
    return seat(side * x, row(at), -side * 0.22, { x: side * guest.x, z: guest.z }, line);
  });
  const lead = seat(0, HEAD, 0);
  const paths: Paths = { points: { 'aisle -1': { x: 0, z: GATE }, back: { x: 0, z: HEAD - 1.75 } }, links: [['back', LEAD]] };
  addSeats(paths, lead, seats);
  for (const [name, side] of [['left', -1], ['right', 1]] as const) {
    paths.points[`gate ${name}`] = { x: side * x, z: GATE };
    paths.points[`side ${name}`] = { x: side * 2.9, z: GATE };
    paths.points[`corner ${name}`] = { x: side * 2.9, z: HEAD - 1.6 };
    paths.links.push(['aisle -1', `side ${name}`], [`side ${name}`, `gate ${name}`], [`side ${name}`, `corner ${name}`], [`corner ${name}`, 'back']);
  }
  for (let at = 0; at < rows; at++) {
    paths.points[`aisle ${at}`] = { x: 0, z: row(at * 2) - 1.6 };
    paths.links.push([`aisle ${at - 1}`, `aisle ${at}`]);
  }
  seats.forEach((_, at) => {
    const name = at % 2 ? 'right' : 'left';
    paths.links.push([`behind ${at}`, `aisle ${Math.floor(at / 2)}`], [`guest ${at}`, `side ${name}`], [`guest ${at}`, 'aisle -1']);
    if (at < 2) paths.links.push([`behind ${at}`, `gate ${name}`]);
  });
  return { half: x + 2.7, back: HEAD - 2.4, front: row((rows - 1) * 2) + 2.1, lead, seats, pile: { x: 3.4, z: HEAD - 0.9 }, paths };
}

/** Single desks in two rows, for conversations that work alone. */
export function singles(count: number, wider: number): Shape {
  const seats = Array.from({ length: count }, (_, at) => seat((((at + 1) % 3) - 1) * 5 * wider, at < 3 ? -3.4 : 3.7, 0));
  const paths: Paths = { points: { 'lane middle': { x: 0, z: LANE }, 'gap left': { x: -2.5 * wider, z: 1.3 }, 'gap right': { x: 2.5 * wider, z: 1.3 } }, links: [['gap left', 'gap right']] };
  addSeats(paths, null, seats);
  for (const [name, side] of [['left', -1], ['right', 1]] as const) {
    paths.points[`lane ${name}`] = { x: side * 2.5 * wider, z: LANE };
    paths.links.push(['lane middle', `lane ${name}`], [`lane ${name}`, `gap ${name}`]);
  }
  seats.forEach(({ x }, at) => {
    const names = x < 0 ? ['left'] : x > 0 ? ['right'] : ['left', 'right'];
    for (const name of names) paths.links.push([`behind ${at}`, `${at < 3 ? 'lane' : 'gap'} ${name}`]);
  });
  return { half: 5 * wider + 2.6, back: LANE - 1, front: count > 3 ? 6.2 : 2, lead: null, seats, pile: { x: 0, z: 0 }, paths };
}
