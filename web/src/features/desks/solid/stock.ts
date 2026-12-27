import {
  BoxGeometry,
  CapsuleGeometry,
  CircleGeometry,
  CylinderGeometry,
  DynamicDrawUsage,
  InstancedMesh,
  MeshBasicMaterial,
  MeshLambertMaterial,
  MeshStandardMaterial,
  Object3D,
  PlaneGeometry,
  RingGeometry,
  SphereGeometry,
  TorusGeometry,
  type BufferGeometry,
  type Material,
} from 'three';
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js';
import { drawGlow, drawMark, drawWords, MARK_SIZE, type FindMark, type Paint, type Tone } from './paint';

/** `matte` and `smooth` lie in the light, and `smooth` shines a little. `plain` has a light of its own. */
export type Finish = 'matte' | 'smooth' | 'plain';

interface Batch {
  shape: BufferGeometry;
  of: Material;
  casts: boolean;
  /** `null` until something of it is seen. */
  mesh: InstancedMesh | null;
  count: number;
}

/** Something to be seen: a shape at a place, in a size and a colour. It is a leaf of the tree of the scene. */
export interface Piece extends Object3D {
  batch: Batch;
  tone: Tone;
}

const isPiece = (node: Object3D): node is Piece => 'batch' in node;

/**
 * All shapes and materials of the office. Twenty people with their desks are
 * thousands of pieces, but only some dozens of different ones, so each kind is
 * sent to the graphics card once, together with the list of its places.
 */
export function makeStock(scene: Object3D, paint: Paint, findMark: FindMark) {
  const shapes = new Map<string, BufferGeometry>();
  const materials = new Map<string, Material>();
  const batches = new Map<string, Batch>();
  const glow = paint.texture(MARK_SIZE, MARK_SIZE, drawGlow);
  const FLAT = { transparent: true, depthWrite: false, toneMapped: false } as const;

  const once = <Of,>(all: Map<string, Of>, key: string, make: () => Of): Of => {
    let one = all.get(key);
    if (one === undefined) {
      one = make();
      all.set(key, one);
    }
    return one;
  };
  const finish = (name: Finish) =>
    once(materials, name, () => {
      if (name === 'plain') return new MeshBasicMaterial({ toneMapped: false });
      return name === 'matte' ? new MeshLambertMaterial() : new MeshStandardMaterial({ roughness: 0.5 });
    });

  const piece = (name: string, shape: () => BufferGeometry, material: string, of: () => Material, colour: string, casts = false): Piece => {
    const batch = once(batches, `${name} ${material} ${casts}`, () => ({ shape: once(shapes, name, shape), of: of(), casts, mesh: null, count: 0 }));
    return Object.assign(new Object3D(), { batch, tone: paint.tone(colour) });
  };
  const solid = (name: string, shape: () => BufferGeometry, colour: string, how: Finish, casts: boolean) => piece(name, shape, how, () => finish(how), colour, casts);
  const flat = (name: string, shape: () => BufferGeometry, colour: string, material: string, of: () => Material) => piece(name, shape, material, () => once(materials, material, of), colour);
  const sheet = () => new PlaneGeometry(1, 1);

  function add(node: Piece) {
    const { batch, tone } = node;
    const at = batch.count++;
    if (!batch.mesh || at >= batch.mesh.instanceMatrix.count) {
      const old = batch.mesh;
      const mesh = new InstancedMesh(batch.shape, batch.of, old ? old.instanceMatrix.count * 2 : 16);
      mesh.instanceMatrix.setUsage(DynamicDrawUsage);
      mesh.castShadow = batch.casts;
      mesh.receiveShadow = !(batch.of instanceof MeshBasicMaterial);
      mesh.frustumCulled = false;
      if (old) {
        mesh.instanceMatrix.array.set(old.instanceMatrix.array);
        for (let one = 0; one < at; one++) mesh.setColorAt(one, colourOf(old, one));
        scene.remove(old);
        old.dispose();
      }
      batch.mesh = mesh;
      scene.add(mesh);
    }
    batch.mesh.setMatrixAt(at, node.matrixWorld);
    batch.mesh.setColorAt(at, tone.colour);
  }
  const spare = paint.tone('transparent').colour.clone();
  const colourOf = (mesh: InstancedMesh, at: number) => {
    mesh.getColorAt(at, spare);
    return spare;
  };
  function visit(node: Object3D) {
    if (!node.visible) return;
    if (isPiece(node)) add(node);
    for (const child of node.children) visit(child);
  }

  return {
    /** With rounded edges. */
    block: (wide: number, high: number, deep: number, round: number, colour: string, how: Finish = 'matte', casts = false) => {
      const edge = Math.min(round, wide / 2 - 0.001, high / 2 - 0.001, deep / 2 - 0.001);
      return solid(`block ${wide} ${high} ${deep} ${edge}`, () => new RoundedBoxGeometry(wide, high, deep, edge > 0.15 ? 3 : edge > 0.05 ? 2 : 1, edge), colour, how, casts);
    },
    /** Without: for what is thin, tiny or far away. */
    bar: (wide: number, high: number, deep: number, colour: string, how: Finish = 'matte', casts = false) => {
      const one = solid('bar', () => new BoxGeometry(1, 1, 1), colour, how, casts);
      one.scale.set(wide, high, deep);
      return one;
    },
    rod: (radius: number, high: number, colour: string, how: Finish = 'matte', casts = false, below = radius) =>
      solid(`rod ${radius} ${below} ${high}`, () => new CylinderGeometry(radius, below, high, radius > 1 ? 48 : radius > 0.1 ? 24 : 10), colour, how, casts),
    ball: (radius: number, colour: string, how: Finish = 'smooth', casts = false) =>
      solid(`ball ${radius}`, () => (radius > 0.2 ? new SphereGeometry(radius, 26, 18) : new SphereGeometry(radius, 12, 8)), colour, how, casts),
    pill: (radius: number, high: number, colour: string, how: Finish = 'smooth', casts = false) => solid(`pill ${radius} ${high}`, () => new CapsuleGeometry(radius, high, 3, 12), colour, how, casts),
    hoop: (radius: number, thick: number, colour: string, how: Finish = 'smooth', part = 2 * Math.PI) => solid(`hoop ${radius} ${thick} ${part}`, () => new TorusGeometry(radius, thick, 8, 30, part), colour, how, false),
    disc: (radius: number, colour: string) => solid(`disc ${radius}`, () => new CircleGeometry(radius, 16), colour, 'plain', false),
    /** Any other shape, by its name. */
    form: (name: string, shape: () => BufferGeometry, colour: string, how: Finish = 'matte', casts = false) => solid(name, shape, colour, how, casts),
    /** A ring on the floor. All of them breathe together. */
    halo: (radius: number, colour: string) => flat(`halo ${radius}`, () => new RingGeometry(radius, radius + 0.1, 64), colour, 'halo', () => new MeshBasicMaterial({ ...FLAT })),
    /** A soft shadow or a soft light on the floor. */
    blur: (kind: 'shadow' | 'light', wide: number, deep: number, colour: string) => {
      const one = flat('sheet', sheet, colour, `blur ${kind}`, () => new MeshBasicMaterial({ ...FLAT, map: glow }));
      one.scale.set(wide, deep, 1);
      return one;
    },
    /** The picture of a state. */
    sign: (state: string, colour: string, size: number) => {
      const one = flat('sheet', sheet, 'white', `sign ${state} ${colour}`, () => new MeshBasicMaterial({ ...FLAT, map: paint.texture(MARK_SIZE, MARK_SIZE, (canvas, css) => drawMark(canvas, findMark(state), css(colour))) }));
      one.scale.set(size, size, 1);
      return one;
    },
    words: (text: string, colour: string, wide: number, direction?: 'ltr' | 'rtl') => {
      const draw = (canvas: HTMLCanvasElement, css: (name: string) => string) => drawWords(canvas, text, css(colour), direction);
      const one = flat('sheet', sheet, 'white', `words ${colour} ${text}`, () => new MeshBasicMaterial({ ...FLAT, map: paint.texture(768, 120, draw) }));
      one.scale.set(wide, (wide * 120) / 768, 1);
      return one;
    },
    tone: paint.tone,
    fade: (material: 'halo' | 'blur shadow' | 'blur light', opacity: number) => {
      const of = materials.get(material);
      if (of) of.opacity = opacity;
    },
    /** Hands all pieces of a tree that can be seen to the graphics card. */
    gather: (root: Object3D) => {
      for (const batch of batches.values()) batch.count = 0;
      root.updateMatrixWorld();
      visit(root);
      for (const { mesh, count } of batches.values()) {
        if (!mesh) continue;
        mesh.count = count;
        mesh.visible = count > 0;
        mesh.instanceMatrix.needsUpdate = true;
        if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
      }
    },
    release: () => {
      for (const { mesh } of batches.values()) mesh?.dispose();
      for (const one of [...shapes.values(), ...materials.values()]) one.dispose();
    },
  };
}

export type Stock = ReturnType<typeof makeStock>;

/** Puts something into something else. */
export function put<Thing extends Object3D>(into: Object3D, thing: Thing, x = 0, y = 0, z = 0): Thing {
  thing.position.set(x, y, z);
  into.add(thing);
  return thing;
}

/** Flat on the floor. */
export function lay<Thing extends Object3D>(thing: Thing): Thing {
  thing.rotation.x = -Math.PI / 2;
  return thing;
}
