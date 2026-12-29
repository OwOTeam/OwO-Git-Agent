import * as T from 'three';

interface Target { name: string; root: T.Object3D; owner: T.Object3D; box: T.Box3; ahead: number }

/**
 * What the pointer is on. Every thing is a box here: asking hundreds of thousands of triangles for each move of
 * the mouse would make the picture stutter.
 */
export class Pointing {
  private readonly targets: Target[] = [];
  private readonly back = new T.Matrix4();
  private readonly local = new T.Ray();
  private readonly at = new T.Vector3();

  /** `owner` is the part that counts, `root` what is given back. `ahead` moves it towards the visitor. */
  add(name: string, root: T.Object3D, owner: T.Object3D, ahead = 0) {
    owner.updateWorldMatrix(true, true);
    const box = new T.Box3(), back = owner.matrixWorld.clone().invert();
    const collect = (o: T.Object3D) => {
      // Something that answers by itself is not a part of what it stands on.
      if (o !== owner && o.userData.hit) return;
      if (o instanceof T.Mesh && o.material instanceof T.MeshStandardMaterial) { o.geometry.computeBoundingBox(); box.union(o.geometry.boundingBox!.clone().applyMatrix4(o.matrixWorld).applyMatrix4(back)); }
      o.children.forEach(collect);
    };
    collect(owner);
    this.targets.push({ name, root, owner, box: box.expandByScalar(name === 'mug' ? 0.13 : 0.03), ahead });
  }

  find(ray: T.Ray) {
    let best: Target | undefined, near = Infinity;
    for (const target of this.targets) {
      this.back.copy(target.owner.matrixWorld).invert();
      if (!this.local.copy(ray).applyMatrix4(this.back).intersectBox(target.box, this.at)) continue;
      const distance = this.at.applyMatrix4(target.owner.matrixWorld).distanceTo(ray.origin) - target.ahead;
      if (distance < near) { near = distance; best = target; }
    }
    return best;
  }
}
