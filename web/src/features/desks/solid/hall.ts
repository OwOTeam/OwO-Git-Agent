import { BufferAttribute, BufferGeometry, ExtrudeGeometry, Mesh, MeshBasicMaterial, MeshLambertMaterial, Object3D, Shape, SphereGeometry } from 'three';
import type { Area, Office } from '../../../lib/floor/office';
import { along, type Curve, type Point } from '../../../lib/floor/ways';
import { hangKeepsake, STAR_ASIDE } from './keepsake';
import { lay, put, type Stock } from './stock';
import { LEAD_STEP } from './worker';

const FLOOR = 'var(--m-floor)';
const WALL = 'var(--m-wall)';
const SIDE = 'var(--m-side)';
const LID = 'var(--m-lid)';
const MAT = 'var(--m-mat)';

/** The wall behind everybody. Those at the sides are lower. */
export const WALL_HIGH = 1.9;
const WALL_SIDE = 1.2;
const DOOR = 1.9;
const WINDOW = 3;
/** Windows are where nothing else is at the wall. At most so many. */
const WINDOWS = 3;

/** A plate with round corners, with its upper side at the origin. In one piece, or one would see the seams. */
function slab(wide: number, deep: number, thick: number, round: number) {
  const [x, y] = [wide / 2, deep / 2];
  const edge = new Shape()
    .moveTo(round - x, -y)
    .lineTo(x - round, -y)
    .absarc(x - round, round - y, round, -Math.PI / 2, 0, false)
    .lineTo(x, y - round)
    .absarc(x - round, y - round, round, 0, Math.PI / 2, false)
    .lineTo(round - x, y)
    .absarc(round - x, y - round, round, Math.PI / 2, Math.PI, false)
    .lineTo(-x, round - y)
    .absarc(round - x, round - y, round, Math.PI, 1.5 * Math.PI, false);
  return new ExtrudeGeometry(edge, { depth: thick, bevelEnabled: false }).rotateX(-Math.PI / 2).translate(0, -thick, 0);
}

function plant(stock: Stock, size: number) {
  const root = new Object3D();
  put(root, stock.rod(0.34, 0.5, LID, 'matte', true, 0.26), 0, 0.25);
  for (const at of [0, 1, 2, 3, 4]) {
    const leaf = put(root, stock.form('leaf', () => new SphereGeometry(0.3, 10, 7), 'var(--m-leaf)', 'matte', true), Math.cos(at * 1.257) * 0.24, 0.92 + (at % 2) * 0.18, Math.sin(at * 1.257) * 0.24);
    leaf.scale.set(0.62, 1.5, 0.62);
    leaf.rotation.set(Math.sin(at * 1.257) * 0.5, 0, -Math.cos(at * 1.257) * 0.5);
  }
  root.scale.setScalar(size);
  return root;
}

function shelf(stock: Stock) {
  const root = new Object3D();
  for (const side of [-1, 1]) put(root, stock.bar(0.08, 1.6, 0.42, LID, 'matte', true), side * 1.2, 0.8);
  for (const high of [0.12, 0.62, 1.12, 1.58]) put(root, stock.bar(2.4, 0.07, 0.42, LID, 'matte', true), 0, high);
  // Books, in the colours of the furniture: here they say nothing.
  [0.24, 0.3, 0.2, 0.28, 0.25, 0.3, 0.22, 0.27].forEach((high, at) => put(root, stock.bar(0.13, high, 0.26, at % 3 ? SIDE : 'var(--m-line)'), -0.95 + at * 0.16 + (at > 4 ? 0.5 : 0), (at % 2 ? 0.655 : 1.155) + high / 2));
  return root;
}

/** All lines on the floor as one shape. */
function ribbons(lines: Curve[], high: number) {
  const STEPS = 30;
  const HALF = 0.04;
  const places: number[] = [];
  const corners: number[] = [];
  for (const line of lines) {
    const start = places.length / 3;
    for (let step = 0; step <= STEPS; step++) {
      const at = along(line, step / STEPS);
      const [a, b] = [along(line, Math.max(0, step - 0.5) / STEPS), along(line, Math.min(STEPS, step + 0.5) / STEPS)];
      const long = Math.hypot(b.x - a.x, b.z - a.z) || 1;
      const [x, z] = [(-(b.z - a.z) / long) * HALF, ((b.x - a.x) / long) * HALF];
      places.push(at.x + x, high, at.z + z, at.x - x, high, at.z - z);
      const one = start + step * 2;
      if (step < STEPS) corners.push(one, one + 2, one + 1, one + 1, one + 2, one + 3);
    }
  }
  const shape = new BufferGeometry();
  shape.setAttribute('position', new BufferAttribute(new Float32Array(places), 3));
  shape.setIndex(corners);
  return shape;
}

/** The office without the people: floor, walls, areas, and the rooms of those who rest. */
export function makeHall(stock: Stock, scene: Object3D) {
  const root = put(scene, new Object3D());
  let built = new Object3D();
  let areas = new Map<string, Object3D>();
  let sides: Object3D[] = [];
  const paint = new MeshBasicMaterial({ toneMapped: false });
  // The same object as in the paint box, so it changes with the theme.
  paint.color = stock.tone('var(--m-line)').colour;
  const ground = { floor: new MeshLambertMaterial(), carpet: new MeshLambertMaterial() };
  ground.floor.color = stock.tone(FLOOR).colour;
  ground.carpet.color = stock.tone('var(--m-carpet)').colour;
  let slabs: Mesh[] = [];
  const lines = put(root, new Mesh(new BufferGeometry(), paint));
  lines.frustumCulled = false;
  let drawn = '';

  function lies(into: Object3D, kind: keyof typeof ground, shape: BufferGeometry, y: number, z: number) {
    const mesh = put(into, new Mesh(shape, ground[kind]), 0, y, z);
    mesh.receiveShadow = true;
    slabs.push(mesh);
  }

  function walls({ half, back, front, door, areas: all, empty, rooms }: Office, hasStar: boolean) {
    const wall = (from: number, to: number) => put(built, stock.bar(to - from, WALL_HIGH, 0.22, WALL, 'matte', true), (from + to) / 2, WALL_HIGH / 2, back - 0.1);
    wall(-half, door.x - DOOR / 2);
    wall(door.x + DOOR / 2, half);
    for (const side of [-1, 1]) put(built, stock.bar(0.12, WALL_HIGH + 0.12, 0.34, LID, 'matte'), door.x + side * (DOOR / 2 + 0.03), WALL_HIGH / 2, back - 0.1);
    put(built, stock.bar(DOOR + 0.18, 0.12, 0.34, LID, 'matte'), door.x, WALL_HIGH + 0.06, back - 0.1);
    // It stands open, folded back to the wall.
    const leaf = put(built, new Object3D(), door.x - DOOR - 0.12, 0, back + 0.1);
    put(leaf, stock.bar(DOOR - 0.1, WALL_HIGH - 0.06, 0.08, MAT, 'smooth'), 0, WALL_HIGH / 2);
    put(leaf, stock.bar(0.1, 0.34, 0.1, SIDE, 'smooth'), 0.2 - DOOR / 2, 0.92, 0.06);
    lay(put(built, stock.bar(DOOR - 0.1, 0.9, 0.02, SIDE), door.x, 0.02, back + 0.55));
    sides = [-1, 1].map((side) => put(built, stock.bar(0.22, 1, front - back - 2.6, WALL, 'matte', true), side * (half - 0.05), 0, (front + back) / 2 - 1.3));

    /** What is at the wall already: from the left to the right. */
    const taken: [number, number][] = [[door.x - 1.6 * DOOR, door.x + 0.6 * DOOR]];
    if (hasStar) {
      hangKeepsake(stock, built, door, { high: WALL_HIGH, front: back + 0.01 });
      taken.push([door.x, door.x + STAR_ASIDE + 0.5]);
    }
    const stands = (thing: Object3D, x: number, z: number, wide: number) => {
      put(built, thing, x, 0, back + z);
      taken.push([x - wide / 2, x + wide / 2]);
    };
    for (const { x } of rooms) taken.push([x - 2, x + 2]);
    const place = empty[0] ?? (all.length < 2 ? { x: -0.62 * half - 3.3, z: 0 } : null);
    if (place) stands(shelf(stock), Math.max(place.x, -half + 3), 0.3, 2.6);
    stands(plant(stock, 1), -half + 0.95, 0.9, 1);
    stands(plant(stock, 0.85), door.x - 1.6 * DOOR - 0.5, 0.62, 0.9);
    for (const { x } of empty.slice(1)) stands(plant(stock, 1.1), x, 1.2, 0.6);
    if (all.length < 3) put(built, plant(stock, 0.95), -half + 1.1, 0, front - 1.7);

    let windows = 0;
    for (let x = -half + 2.6; x < half - 2 && windows < WINDOWS; x += 0.5) {
      if (taken.some(([from, to]) => x + WINDOW / 2 + 0.2 > from && x - WINDOW / 2 - 0.2 < to)) continue;
      put(built, stock.bar(WINDOW, 0.95, 0.1, LID), x, 1.2, back + 0.02);
      for (const pane of [-1, 1]) put(built, stock.bar(1.32, 0.78, 0.04, 'var(--m-pane)', 'plain'), x + pane * 0.71, 1.2, back + 0.07);
      windows++;
      x += WINDOW + 1.6;
    }
  }

  function area({ id, x, z, half, back, front, lead }: Area, isAlone: boolean) {
    const place = put(built, new Object3D(), x, 0, z);
    if (!isAlone) lies(place, 'carpet', slab(2 * half, front - back - 0.9, 0.06, 1.3), 0.03, (front + back) / 2 - z + 0.35);
    if (lead) put(place, stock.rod(isAlone ? 3.05 : 2.5, LEAD_STEP, MAT, 'matte', false, isAlone ? 3.12 : 2.56), lead.x - x, LEAD_STEP / 2, lead.z - z - 0.1);
    areas.set(id, place);
  }

  /** A closed door and a dark window. The name is written on it by the page. */
  function room({ x, z }: Point) {
    const box = put(built, new Object3D(), x, 0, z);
    put(box, stock.block(3.9, 1.7, 2.6, 0.08, WALL, 'matte', true), 0, 0.85);
    put(box, stock.bar(4.05, 0.1, 2.75, LID, 'matte'), 0, 1.72);
    put(box, stock.bar(0.95, 1.35, 0.06, LID), 1.1, 0.7, 1.31);
    put(box, stock.bar(1.8, 0.75, 0.06, SIDE), -0.75, 1, 1.31);
    lay(put(box, stock.blur('shadow', 5.2, 4, 'var(--m-shade)'), 0, 0.04, 0.2));
  }

  return {
    /** Builds everything anew. That only happens when the areas or the size of the window change. */
    arrange: (office: Office, hasStar: boolean) => {
      built.removeFromParent();
      for (const { geometry } of slabs) geometry.dispose();
      slabs = [];
      built = put(root, new Object3D());
      areas = new Map();
      const { half, back, front, open, rooms } = office;
      lies(built, 'floor', slab(2 * half, front - back + 0.3, 0.3, 1.5), 0, (front + back) / 2);
      const under = lay(put(built, stock.blur('shadow', 2.5 * half, (front - back) * 1.45, 'var(--m-shade)'), 0, -0.62, (front + back) / 2 + 0.8));
      under.renderOrder = -1;
      for (const one of office.areas) area(one, office.areas.length === 1);
      if (open && office.areas.length === 3) area(open, false);
      rooms.forEach(room);
      walls(office, hasStar);
    },
    /** How much of an area is there, from 0 to 1. It appears before whoever leads it comes in. */
    grow: (id: string, grown: number) => {
      const place = areas.get(id);
      if (!place) return;
      place.visible = grown > 0;
      place.scale.set(Math.max(0.001, grown), 1, Math.max(0.001, grown));
    },
    /** The lines from those who lead to the others. */
    connect: (all: Map<string, Curve>) => {
      const key = [...all].map(([id, [from, , , to]]) => [id, from.x, from.z, to.x, to.z].join(' ')).join();
      if (key === drawn) return;
      drawn = key;
      lines.geometry.dispose();
      lines.geometry = ribbons([...all.values()], 0.045);
    },
    /** The walls at the sides are cut down where one looks over them, so they never hide a desk. */
    lower: (around: number) => {
      sides.forEach((wall, at) => {
        const near = (at ? 1 : -1) * Math.sin(around);
        const high = near > 0 ? Math.max(0.12, WALL_SIDE - near * 5) : WALL_SIDE;
        wall.scale.y = high;
        wall.position.y = high / 2;
      });
    },
    release: () => {
      for (const { geometry } of [lines, ...slabs]) geometry.dispose();
      for (const material of [paint, ground.floor, ground.carpet]) material.dispose();
    },
  };
}

export type Hall = ReturnType<typeof makeHall>;
