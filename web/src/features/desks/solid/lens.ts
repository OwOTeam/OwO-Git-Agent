import { PerspectiveCamera } from 'three';
import { ANGLE, eyeOf, fitted, HOME, lookedAt, turned, zoomed, type Corner, type Size, type View } from '../../../lib/floor/camera';
import { buildOf } from '../../../lib/floor/builds';
import type { Area, Office } from '../../../lib/floor/office';
import { from, type Sight } from '../../../lib/floor/plates';
import type { Place } from '../../../lib/floor/ways';
import { WALL_HIGH } from './hall';

/** What has to be in the picture around a desk: the name above the head, and its floor. */
function cornersOf(desk: Place, above: number): Corner[] {
  const { sits, top } = buildOf('claude');
  return [{ point: from(desk, 0, sits + top, -0.95), above }, { point: from(desk, -2, 0, 0.9) }, { point: from(desk, 2, 0, 0.9) }];
}

const placesOf = ({ lead, seats }: Area): Place[] => [...(lead ? [lead] : []), ...seats];

/** Where one looks from. It goes to where it should be little by little. */
export function makeLens() {
  const camera = new PerspectiveCamera(ANGLE, 1, 5, 900);
  let size: Size = { width: 1, height: 1 };
  let far = 80;
  let home: View = HOME;
  let aim: View = HOME;
  let view: View | null = null;
  let area: string | null = null;
  let isFitted = false;
  let areas = new Map<string, { view: View; nearer: number }>();

  const settle = () => {
    aim = (area !== null && areas.get(area)?.view) || home;
  };
  return {
    camera,
    get area() {
      return area;
    },
    get sight(): Sight {
      return { view: view ?? aim, far, size };
    },
    /** Finds the places from which the whole office, or one area, can be seen. `onDoor` is the height of what stands on the door. */
    fit: (office: Office, room: Size, above: number, onDoor = 0) => {
      const isSame = isFitted && Math.abs(office.above - home.above) < 0.01;
      isFitted = true;
      size = room;
      const all = [...office.areas, ...(office.open ? [office.open] : [])];
      const { half, back, front, door } = office;
      const edges: Corner[] = [-0.9, 0.9].flatMap((side) => [
        { point: { x: side * half, y: WALL_HIGH + 0.15, z: back }, above: 6 },
        { point: { x: side * half * 0.92, y: -0.3, z: front } },
      ]);
      if (onDoor) edges.push({ point: { x: door.x, y: WALL_HIGH + onDoor, z: back } });
      const whole = fitted([...all.flatMap(placesOf).flatMap((desk) => cornersOf(desk, above)), ...edges], size, office.above);
      far = whole.far;
      const before = home;
      home = whole.view;
      areas = new Map(
        all.map((one) => {
          const near = fitted(placesOf(one).flatMap((desk) => cornersOf(desk, above * 1.6)), size, 0.62);
          const nearer = far / near.far;
          return [one.id, { view: { ...near.view, zoom: nearer }, nearer }];
        }),
      );
      if (area !== null && !areas.has(area)) area = null;
      // Whoever has turned the office keeps the direction, also in a larger window.
      const kept = isSame ? { around: aim.around - before.around, above: aim.above - before.above } : { around: 0, above: 0 };
      settle();
      aim = turned(aim, kept.around, kept.above);
      camera.aspect = size.width / size.height;
      camera.updateProjectionMatrix();
    },
    turn: (around: number, above: number) => {
      aim = turned(aim, around, above);
    },
    zoom: (by: number) => {
      aim = zoomed(aim, by, area === null ? 1 : areas.get(area)!.nearer);
    },
    /** `null` is the whole office. */
    goTo: (id: string | null) => {
      area = id !== null && areas.has(id) ? id : null;
      settle();
    },
    /** One step towards it. `rate` 1 is all of the way. Says whether it is still on its way. */
    move: (rate: number): boolean => {
      const old = view ?? aim;
      let isBusy = false;
      const next = { ...aim };
      for (const key of ['around', 'above', 'zoom', 'x', 'z'] as const) {
        const [from, to] = [old[key], aim[key]];
        if (rate === 1 || Math.abs(to - from) < 0.0015) continue;
        next[key] = from + (to - from) * rate;
        isBusy = true;
      }
      view = next;
      const eye = eyeOf(view, far);
      const at = lookedAt(view);
      camera.position.set(eye.x, eye.y, eye.z);
      camera.lookAt(at.x, at.y, at.z);
      return isBusy;
    },
  };
}

export type Lens = ReturnType<typeof makeLens>;
