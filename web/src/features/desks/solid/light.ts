import { DirectionalLight, HemisphereLight, PCFShadowMap, WebGLRenderer, type Scene } from 'three';
import type { Office } from '../../../lib/floor/office';
import type { Stock } from './stock';

/** So many pixels are drawn at most, however fine the screen is. */
const PIXELS = 4e6;

/** Fails where the processor would have to draw. */
export function makeRenderer(canvas: HTMLCanvasElement): WebGLRenderer {
  const renderer = new WebGLRenderer({ canvas, alpha: true, antialias: true, powerPreference: 'low-power', failIfMajorPerformanceCaveat: true });
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = PCFShadowMap;
  // They are only drawn again when something has moved.
  renderer.shadowMap.autoUpdate = false;
  return renderer;
}

export const finenessFor = (width: number, height: number) => Math.min(devicePixelRatio, 2, Math.max(1, Math.sqrt(PIXELS / (width * height))));

const isDark = () => document.documentElement.dataset.theme === 'dark';

/** The sun, and how much of it falls on the floor. */
const SUN = { x: -0.37, y: 0.795, z: 0.48 };
const BRIGHT = 1.9;

/**
 * One sun from the left in front, and light from everywhere. Together they are
 * so strong that whatever looks up has exactly the colour of its variable.
 */
export function makeLight(renderer: WebGLRenderer, scene: Scene, stock: Stock) {
  const sky = new HemisphereLight(0xffffff, 0xffffff, Math.PI - BRIGHT * SUN.y);
  const sun = new DirectionalLight(0xffffff, BRIGHT);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.radius = 4;
  sun.shadow.bias = -0.0004;
  scene.add(sky, sun, sun.target);

  return {
    /** The shadows only have to be sharp where the office is. */
    fit: ({ half, back, front }: Office) => {
      const middle = (back + front) / 2;
      const deep = (front - back) / 2;
      const far = 1.1 * (half + deep);
      sun.target.position.set(0, 0, middle);
      sun.position.set(SUN.x * far, SUN.y * far, middle + SUN.z * far);
      const camera = sun.shadow.camera;
      Object.assign(camera, { left: -half - 2, right: half + 2, top: deep + 2, bottom: -deep - 3, near: 0.1, far: 2.2 * far });
      camera.updateProjectionMatrix();
      // The coarser the shadows are, the further they have to stay away from what throws them.
      sun.shadow.normalBias = 0.03 * Math.max(1, half / 13);
    },
    paint: () => {
      const dark = isDark();
      sun.shadow.intensity = dark ? 0.8 : 0.5;
      sky.groundColor.copy(stock.tone('var(--m-side)').colour);
      stock.fade('blur shadow', dark ? 0.42 : 0.14);
      stock.fade('blur light', dark ? 0.26 : 0.9);
      renderer.shadowMap.needsUpdate = true;
    },
    release: () => sun.shadow.map?.dispose(),
  };
}
