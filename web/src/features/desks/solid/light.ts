import { DirectionalLight, HemisphereLight, PCFShadowMap, PMREMGenerator, WebGLRenderer, type Scene } from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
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

/** One sun from the left, and a bright room around everything. */
export function makeLight(renderer: WebGLRenderer, scene: Scene, stock: Stock) {
  const maker = new PMREMGenerator(renderer);
  const room = new RoomEnvironment();
  const around = maker.fromScene(room, 0.05);
  maker.dispose();
  room.dispose();
  scene.environment = around.texture;
  const sky = new HemisphereLight(0xffffff, 0xffffff, 1);
  const sun = new DirectionalLight(0xffffff, 1);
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
      const far = half + deep;
      sun.target.position.set(0, 0, middle);
      sun.position.set(-0.4 * far, 0.86 * far, middle + 0.52 * far);
      const camera = sun.shadow.camera;
      Object.assign(camera, { left: -half - 2, right: half + 2, top: deep + 2, bottom: -deep - 3, near: 0.1, far: 2.4 * far });
      camera.updateProjectionMatrix();
      // The coarser the shadows are, the further they have to stay away from what throws them.
      sun.shadow.normalBias = 0.03 * Math.max(1, half / 13);
    },
    paint: () => {
      const dark = isDark();
      sky.intensity = dark ? 1 : 0.82;
      sun.intensity = dark ? 2 : 1.5;
      scene.environmentIntensity = dark ? 0.42 : 0.22;
      sun.shadow.intensity = dark ? 0.8 : 0.5;
      sky.groundColor.copy(stock.tone('var(--m-side)').colour);
      stock.fade('blur shadow', dark ? 0.42 : 0.14);
      stock.fade('blur light', dark ? 0.26 : 0.9);
      renderer.shadowMap.needsUpdate = true;
    },
    release: () => {
      around.dispose();
      sun.shadow.map?.dispose();
    },
  };
}
