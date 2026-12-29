import * as T from 'three';
import { live, kinds, type Animal } from './animals';
import { bake, moves } from './bake';
import { add, ball, box, clamp, ease, rod } from './clay';
import { furnish, starSign } from './furniture';
import { snackBar } from './snacks';
import { bump, Toys } from './toys';

export type Name = 'dog' | 'octopus' | 'cat' | 'owl' | 'squirrel' | 'hamster' | 'robot';
export interface Worker extends Animal { spot: T.Group; name: Name; /** Out of the seat. */ isAway: boolean }

/** The underside of the island: a rock, not a bowl. */
function rock() {
  const g = new T.SphereGeometry(1, 96, 40, 0, Math.PI * 2, Math.PI / 2, Math.PI / 2), at = g.attributes.position, v = new T.Vector3();
  for (let i = 0; i < at.count; i++) {
    v.fromBufferAttribute(at, i);
    const a = Math.atan2(v.z, v.x), deep = -v.y, ridge = Math.sin(a * 5 + deep * 4) * 0.5 + Math.sin(a * 11 - deep * 9 + 2) * 0.3 + Math.sin(a * 23 + deep * 21) * 0.14;
    const out = 1 + ridge * 0.13 * Math.sin(Math.min(1, deep * 2.2) * 1.57);
    at.setXYZ(i, v.x * out * 7, v.y * (3.9 + ridge * 0.7), v.z * out * 5.85);
  }
  g.computeVertexNormals();
  return g;
}

export function makeOffice() {
const office = new T.Group(), toys = new Toys();
const slab = (a: number, b: number, c: string, y: number, z: number) => add(office, new T.CylinderGeometry(b, a, 0.5, 120), c, [0, y, z], [1, 1, 0.84]);
slab(8.1, 8.3, '#f0dcc0', -0.25, -0.7);
slab(7.2, 8.1, '#b98a63', -0.74, -0.7);
add(office, rock(), '#8a5a44', [0, -0.9, -0.7]);
add(office, new T.CylinderGeometry(3.1, 3.1, 0.04, 96), '#bfdff2', [0, 0.02, 0.6]);
add(office, new T.CylinderGeometry(2.7, 2.7, 0.05, 96), '#d9edf8', [0, 0.02, 0.6]);
// wall with a board
const wall = new T.Group(); wall.position.set(-2.3, 0, -5.9); office.add(wall);
add(wall, box(6.4, 2.9, 0.18, 0.1), '#fffaf3', [0, 1.5, 0]);
// The cards change their columns when somebody touches the board.
const cards: { card: T.Object3D; from: number; to: number }[] = [], place = (n: number) => [-2.2 + (n % 4) * 1.47, 2.2 - Math.floor(n / 4) * 0.45];
['#ffd98a', '#a9d4f5', '#ffb59c', '#c5e99a'].forEach((c, i) => {
  add(wall, box(1.3, 0.16, 0.06), c, [-2.2 + i * 1.47, 2.55, 0.12]);
  for (let k = 0; k < [3, 2, 3, 4][i]; k++) { const n = k * 4 + i, [x, y] = place(n); cards.push({ card: moves(add(wall, box(1.24, 0.34, 0.06), k ? '#e9e2d8' : c, [x, y, 0.12])), from: n, to: n }); }
});
toys.add('board', wall, 3.3, (age) => cards.forEach(({ card, from, to }, i) => {
  const part = ease(clamp((age - i * 0.05) / 0.7)), [x1, y1] = place(from), [x2, y2] = place(to);
  card.position.set(x1 + (x2 - x1) * part, y1 + (y2 - y1) * part, 0.12 + Math.sin(part * Math.PI) * (0.3 + i * 0.03));
}), () => {
  // Each column stays filled from the top, as on the real board.
  const heights = [0, 0, 0, 0], order = cards.map((_, i) => i).sort(() => Math.random() - 0.5);
  for (const i of order) { let column = Math.floor(Math.random() * 4); while (heights[column] > 3) column = (column + 1) % 4; cards[i].from = cards[i].to; cards[i].to = heights[column]++ * 4 + column; }
});
const props = furnish(office, toys), { star, move: shine } = starSign(office);

const crew: Worker[] = [];
function seat(name: Name, x: number, z: number, turn: number, scale = 1): Worker {
  const spot = moves(new T.Group()); spot.position.set(x, 0, z); spot.rotation.y = turn; office.add(spot);
  const animal = kinds[name](); animal.g.scale.setScalar(scale); spot.add(animal.g);
  for (const part of [...animal.arms, ...(animal.tail ? [animal.tail] : [])]) moves(part);
  const worker = Object.assign(animal, { spot, name, isAway: false, seed: crew.length * 1.7 });
  crew.push(worker);
  return worker;
}
function desk(a: Worker, wide = 1.9, screens = 1) {
  const d = new T.Group(); d.position.z = 0.98; a.spot.add(d);
  add(d, box(wide, 0.1, 0.9), '#fffaf3', [0, 0.72, 0]);
  add(d, box(wide - 0.16, 0.5, 0.06), '#ead8c2', [0, 0.45, 0.36]);
  for (const s of [-1, 1]) add(d, box(0.09, 0.68, 0.7), '#d9c0a3', [s * (wide / 2 - 0.12), 0.35, 0]);
  const lids: T.Group[] = [], laptops = new T.Group(); d.add(laptops);
  for (let i = 0; i < screens; i++) {
    const lid = moves(new T.Group()); lid.position.set((i - (screens - 1) / 2) * 0.86, 0.8, 0.14); laptops.add(lid); lids.push(lid);
    add(lid, box(0.66, 0.42, 0.04), '#46525f', [0, 0.18, 0.06], 1, [0.25, 0, 0]);
    add(lid, ball, '#a3e635', [0, 0.18, 0.095], [0.05, 0.05, 0.02], [0, 0, 0], 0.4);
    add(laptops, box(0.66, 0.03, 0.4), '#5b6875', [lid.position.x, 0.785, -0.04]);
  }
  // They close one after the other, and open again.
  toys.add('laptop', laptops, 1.75, (age) => lids.forEach((lid, i) => { lid.rotation.x = -1.75 * (ease(clamp((age - i * 0.12) / 0.25)) - ease(clamp((age - 0.8 - i * 0.12) / 0.35))); }), (clock) => { a.hop = clock + 0.75; });
  return d;
}
const pm = seat('dog', 0, -2.9, 0, 1.12);
desk(pm, 2.3);
const dev = seat('octopus', -4.7, -1.1, 0.3);
desk(dev, 2.9, 3);
const cat = seat('cat', -2.7, 2.5, 0.16);
const mug = moves(add(desk(cat), rod(0.1, 0.2, 0.12), '#f4623a', [0.72, 0.88, 0.1]));
// Down it goes. A new one drops from above.
toys.add('mug', mug, 0.7, (age) => {
  if (age > 2.2) { mug.position.y = 0.88; mug.rotation.z = 0; return; }
  const fall = clamp(age / 0.55), back = clamp((age - 1.5) / 0.6);
  if (age < 1.5) { mug.position.x += fall * 0.5; mug.position.y = 0.88 - fall * fall * 0.78; mug.rotation.z = -fall * 2.6; } else { mug.rotation.z = 0; mug.position.y = 0.88 + (1 - back) ** 2 * 1.6; }
}, (clock) => { cat.hop = clock + 0.5; });
const owl = seat('owl', 2.8, 2.5, -0.16);
desk(owl);
const sq = seat('squirrel', 4.9, -1.1, -0.3);
const sd = desk(sq, 2.2);
const pile = new T.Group(), books = Array.from({ length: 6 }, (_, i) => moves(add(pile, box(0.42, 0.07, 0.34, 0.02), ['#ffffff', '#ffd98a', '#a9d4f5'][i % 3], [0.75, 0.81 + i * 0.075, 0.02], 1, [0, i * 0.4, 0])));
sd.add(pile);
toys.add('books', pile, 1.8, (age) => books.forEach((book, i) => { book.position.y = 0.81 + i * (0.075 + bump(age, 1.5) * 0.17); book.rotation.y = i * 0.4 + ease(clamp((age - i * 0.05) / 1.5)) * Math.PI * 2; }));
const ham = seat('hamster', 2.5, -4.7, -0.35, 0.72);
const wheel = moves(new T.Group()); wheel.position.set(0, 1.02, 0); ham.spot.add(wheel);
for (const z of [-0.42, 0.42]) add(wheel, new T.TorusGeometry(1.06, 0.045, 10, 48), '#f4623a', [0, 0, z]);
for (let i = 0; i < 18; i++) { const t = i / 18 * 6.283; add(wheel, box(0.07, 0.05, 0.86, 0.02), '#ffd9c8', [Math.cos(t) * 1.05, Math.sin(t) * 1.05, 0], 1, [0, 0, t + 1.57]); }
let spun = 0, rolled = 0, before = 0;
toys.add('wheel', wheel, 1.7, (age) => { spun = ease(clamp(age / 3.2)) * Math.PI * 14; }, (clock) => { ham.hop = clock; });
ham.base = 0.06; ham.g.rotation.y = 0.9;
const bot = seat('robot', 0, 0.6, 0, 0.92);
const file = moves(add(bot.g, box(0.5, 0.36, 0.05, 0.02), '#ffd98a', [0, 0.92, 0.62], 1, [-0.4, 0, 0]));
// Everybody has something to eat within reach. The robot is always on its way, so its batteries stand where it passes.
snackBar(pm.spot, 'dog', 1.75, 0.95, 0, toys, pm); snackBar(dev.spot, 'octopus', -0.75, 2.15, 0, toys, dev); snackBar(cat.spot, 'cat', -1.55, 0.95, 0.1, toys, cat); snackBar(owl.spot, 'owl', 1.55, 0.95, -0.1, toys, owl);
snackBar(sq.spot, 'squirrel', 0.75, 2.15, 0, toys, sq); snackBar(ham.spot, 'hamster', 1.6, 0.75, 0.2, toys, ham); snackBar(office, 'robot', -0.95, 4.3, 0.1, toys, bot);
const way = new T.CatmullRomCurve3([[-0.9, -0.4], [-3.0, 0.5], [0, 1.2], [2.9, 0.5], [0.9, -0.4]].map(([x, z]) => new T.Vector3(x, 0, z)), true);

bake(office);

function move(t: number, clock: number, mouse: T.Vector2, warm: number) {
  props(t); shine(clock, warm);
  for (const a of crew) live(a, t, clock, mouse, a.spot.rotation.y);
  dev.arms.forEach((m, i) => { m.rotation.x = Math.sin(t * 7 + i * 2) * 0.09; });
  for (const a of [pm, cat, sq]) a.arms.forEach((m, i) => { m.rotation.x = -1.15 + Math.sin(t * (a === sq ? 2 : 9) + i * 3) * 0.12; });
  owl.arms[1].rotation.set(-2.6 + Math.sin(t * 5) * 0.2, 0, 0.5); owl.arms[1].position.y = 1.05;
  cat.tail!.rotation.y = Math.sin(t * 1.4) * 0.2;
  const push = t % 9; mug.position.x = 0.72 + (push < 1.2 ? 0.16 * ease(push / 1.2) : push < 7 ? 0.16 : 0.16 * (1 - ease((push - 7) / 2)));
  if (!ham.isAway) rolled += Math.max(0, Math.min(0.05, t - before)) * 2.4;
  before = t; wheel.rotation.z = -rolled - spun; ham.arms.forEach((m, i) => { m.rotation.x = -1 + Math.sin(t * 10 + i * 3.1) * 0.7; });
  const u = (t * 0.035) % 1, q = way.getPointAt(u), d = way.getTangentAt(u);
  bot.spot.position.set(q.x, 0, q.z); bot.spot.rotation.y = Math.atan2(d.x, d.z);
  toys.move(clock, t);
  bot.g.rotation.z = Math.sin(t * 7) * 0.045; file.position.y = 0.92 + Math.sin(t * 7) * 0.02;
}
return { office, crew, star, toys, move };
}
