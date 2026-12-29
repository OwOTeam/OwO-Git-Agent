import * as T from 'three';
import { kinds } from './animals';
import { bake, moves } from './bake';
import { add, ball, curve } from './clay';
import { LOW } from './shots';


/** A branch that is a history of Git: it splits, and comes together again. */
export function makeBranch() {
let seed = 7; const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
const tree = new T.Group(); tree.position.y = LOW;
const main = curve([[-17, -2.4, -1], [-9, -1.7, 0], [-3, -1.5, 0], [3, -1.25, 0], [9, -0.6, 0], [17, 0.9, -1]]);
const side = curve([[-6.2, -1.6, 0], [-4.2, -0.2, 0.1], [-1.5, 0.75, 0.1], [2, 0.85, 0.1], [5.2, 0.1, 0], [7.1, -0.9, 0]]);
add(tree, new T.TubeGeometry(main, 90, 0.36, 14), '#8d5a42');
add(tree, new T.TubeGeometry(side, 60, 0.17, 12), '#b57a5c');
for (const [c, t, r, col] of [[main, 0.262, 0.52, '#a9d4f5'], [main, 0.5, 0.52, '#a9d4f5'], [main, 0.74, 0.62, '#a9d4f5'], [side, 0.3, 0.36, '#a3e635'], [side, 0.68, 0.36, '#a3e635']] as [T.CatmullRomCurve3, number, number, string][]) { const p = c.getPoint(t); add(tree, ball, col, [p.x, p.y, p.z + 0.08], r); }
for (let i = 0; i < 46; i++) { const t = i < 23 ? rnd() * 0.2 : 0.81 + rnd() * 0.19, p = main.getPoint(t); add(tree, ball, ['#7fb23f', '#a3cf5b', '#5f9334'][i % 3], [p.x + rnd() - 0.5, p.y + (rnd() - 0.35) * 2.6, p.z + (rnd() - 0.6) * 2], [0.55 + rnd() * 0.5, 0.26 + rnd() * 0.2, 0.45], [rnd(), rnd(), rnd() * 2]); }
const hero = kinds.owl(); hero.g.scale.setScalar(1.5); hero.g.position.set(-0.1, 0.86, 0.1); hero.g.rotation.y = 0.1; tree.add(hero.g);
hero.seed = 3; hero.base = 0.86;
for (const arm of hero.arms) moves(arm);
bake(tree);
return { tree, hero };
}
