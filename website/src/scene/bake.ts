import * as T from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

/** This part moves by itself, so it is not baked into what it stands on. */
export function moves<O extends T.Object3D>(part: O): O { part.userData.moves = true; return part; }

/**
 * Hundreds of small things that never move become one thing for each colour. The graphics card is asked
 * once instead of hundreds of times, for the picture and again for the shadows.
 */
export function bake(root: T.Object3D) {
  root.updateMatrixWorld(true);
  const back = root.matrixWorld.clone().invert(), alike = new Map<string, { material: T.Material; cast: boolean; parts: T.BufferGeometry[] }>(), gone: T.Object3D[] = [];
  const collect = (o: T.Object3D) => {
    for (const child of o.children) {
      if (child.userData.moves) { bake(child); continue; }
      collect(child);
      if (!(child instanceof T.Mesh) || !(child.material instanceof T.MeshStandardMaterial)) continue;
      const key = child.material.uuid + child.castShadow, shape: T.BufferGeometry = child.geometry.index ? child.geometry.toNonIndexed() : child.geometry.clone();
      if (!alike.has(key)) alike.set(key, { material: child.material, cast: child.castShadow, parts: [] });
      alike.get(key)!.parts.push(shape.applyMatrix4(back.clone().multiply(child.matrixWorld)));
      gone.push(child);
    }
  };
  collect(root);
  for (const mesh of gone) mesh.removeFromParent();
  for (const { material, cast, parts } of alike.values()) {
    const mesh = new T.Mesh(mergeGeometries(parts), material);
    mesh.castShadow = cast; mesh.receiveShadow = cast;
    root.add(mesh);
  }
}
