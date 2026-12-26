// From where the solid view of the desks is looked at. The numbers are the same
// as those of the camera that draws, so that names stand where the heads are.

/** `y` is above the floor. */
export interface Spatial {
  x: number;
  y: number;
  z: number;
}

export interface View {
  /** Around the room, in radians. */
  around: number;
  /** Above the floor, in radians. */
  above: number;
  zoom: number;
  x: number;
  z: number;
}

export interface Size {
  width: number;
  height: number;
}

/** The angle from the lower to the upper edge, in degrees. A small one looks calm. */
export const ANGLE = 13;
const EYE_LEVEL = 0.7;
const TURN = 0.95;
const LOW = 0.38;
const HIGH = 1.2;
const NEAREST = 2.6;
const FARTHEST = 0.7;

export const HOME: View = { around: -0.11, above: 0.62, zoom: 1, x: 0, z: 0 };

const between = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

export const turned = (view: View, around: number, above: number): View => ({
  ...view,
  around: between(view.around + around, -TURN, TURN),
  above: between(view.above + above, LOW, HIGH),
});

/** `whole` is how much nearer one is when only one area is in view. */
export const zoomed = (view: View, by: number, whole = 1): View => ({ ...view, zoom: between(view.zoom * by, FARTHEST, NEAREST * whole) });

export const lookedAt = ({ x, z }: View): Spatial => ({ x, y: EYE_LEVEL, z });

/** Where the camera is, `far` steps from what it looks at. */
export function eyeOf(view: View, far: number): Spatial {
  const away = far / view.zoom;
  const flat = away * Math.cos(view.above);
  return { x: view.x + flat * Math.sin(view.around), y: EYE_LEVEL + away * Math.sin(view.above), z: view.z + flat * Math.cos(view.around) };
}

export interface Spot {
  x: number;
  y: number;
  /** Pixels for one step, there. */
  scale: number;
  /** Steps from the camera. */
  away: number;
}

/** Where a point of the room is in the picture. */
export function onScreen(point: Spatial, view: View, far: number, { width, height }: Size): Spot {
  const eye = eyeOf(view, far);
  const [sideways, upwards] = [Math.sin(view.around), Math.sin(view.above)];
  const [ahead, level] = [Math.cos(view.around), Math.cos(view.above)];
  const [x, y, z] = [point.x - eye.x, point.y - eye.y, point.z - eye.z];
  const away = -(x * sideways * level + y * upwards + z * ahead * level);
  const right = x * ahead - z * sideways;
  const up = -x * sideways * upwards + y * level - z * ahead * upwards;
  const scale = height / (2 * Math.tan((ANGLE * Math.PI) / 360) * away);
  return { x: width / 2 + right * scale, y: height / 2 - up * scale, scale, away };
}

/** A point that has to be in the picture, with so many pixels above it and beside it. */
export interface Corner {
  point: Spatial;
  above?: number;
}

const EDGE = 10;

/** As near as possible, with everything still in the picture. */
function distanceFor(corners: Corner[], view: View, size: Size): number {
  let [near, far] = [20, 320];
  for (let step = 0; step < 20; step++) {
    const middle = (near + far) / 2;
    const fits = corners.every(({ point, above = 0 }) => {
      const { x, y } = onScreen(point, view, middle, size);
      return x > EDGE && x < size.width - EDGE && y > above + EDGE && y < size.height - EDGE;
    });
    if (fits) far = middle;
    else near = middle;
  }
  return far;
}

/** From how far everything can be seen, and what has to be in the middle for that. */
export function fitted(corners: Corner[], size: Size, above: number): { far: number; view: View } {
  const [xs, zs] = [corners.map(({ point }) => point.x), corners.map(({ point }) => point.z)];
  const middle = (Math.min(...zs) + Math.max(...zs)) / 2;
  const reach = (Math.max(...zs) - Math.min(...zs)) / 4 + 1;
  const x = (Math.min(...xs) + Math.max(...xs)) / 2;
  const tries = Array.from({ length: 17 }, (_, step) => ({ ...HOME, above, x, z: middle + (step / 8 - 1) * reach }));
  const found = tries.map((view) => ({ view, far: distanceFor(corners, view, size) }));
  return found.reduce((best, one) => (one.far < best.far - 0.01 ? one : best));
}
