import * as T from 'three';
import { moves } from './bake';
import { add, ball, box, clamp, curve, ease, rod } from './clay';
import { bump, type Toys } from './toys';

/** A light that is on or off. Many share two materials, so blinking costs nothing. */
function lamps(to: T.Object3D, at: [number, number, number][]) {
  return at.map((place, i) => {
    const on = moves(add(to, box(0.07, 0.035, 0.02, 0.008), '#light', place, 1, [0, 0, 0], 1.6));
    on.castShadow = false; add(to, box(0.066, 0.031, 0.018, 0.008), '#quiet', place);
    return { on, pace: 0.7 + (i * 7 % 11) * 0.23, phase: i * 2.4 };
  });
}

function group(to: T.Object3D, x: number, z: number, turn: number, scale = 1) {
  const g = new T.Group();
  g.position.set(x, 0, z); g.rotation.y = turn; g.scale.setScalar(scale);
  to.add(g);
  return g;
}

/** A rack full of servers, with a strip of light down its side. */
function rack(to: T.Object3D, height: number) {
  add(to, box(1.02, height, 0.95, 0.05), '#rack', [0, height / 2, 0]);
  const rows = Math.floor((height - 0.25) / 0.27), places: [number, number, number][] = [];
  for (let i = 0; i < rows; i++) {
    const y = 0.24 + i * 0.27;
    add(to, box(0.82, 0.21, 0.05, 0.02), '#tray', [0, y, 0.475]);
    for (let k = 0; k < 5; k++) add(to, box(0.05, 0.11, 0.02, 0.008), '#rack', [0.06 + k * 0.075, y, 0.5]);
    places.push([-0.32, y + 0.035, 0.505], [-0.21, y + 0.035, 0.505], [-0.32, y - 0.035, 0.505]);
  }
  for (const s of [-1, 1]) add(to, box(0.025, height - 0.16, 0.02, 0.008), '#light', [s * 0.46, height / 2, 0.48], 1, [0, 0, 0], 1.1);
  return lamps(to, places);
}

/** A cabinet for files. One drawer is open. A click shuts it, and it opens again with the files jumping. */
function cabinet(to: T.Object3D, toys: Toys) {
  add(to, box(1.15, 1.95, 0.95, 0.06), '#steel', [0, 0.975, 0]);
  const front = (on: T.Object3D, y: number, z: number, isOpen: boolean) => {
    add(on, box(1.01, 0.4, 0.07, 0.03), '#drawer', [0, y, z]); add(on, box(0.34, 0.045, 0.06, 0.02), '#rack', [0, y + 0.08, z + 0.06]); add(on, box(0.26, 0.09, 0.02, 0.01), isOpen ? '#a9d4f5' : '#fff4e6', [0, y - 0.07, z + 0.04]);
  };
  for (let i = 0; i < 3; i++) front(to, 0.3 + i * 0.46, 0.48, false);
  const drawer = moves(new T.Group()), files = moves(new T.Group()), out = 0.62, y = 1.68;
  to.add(drawer); drawer.add(files); front(drawer, y, 0.48 + out, true);
  for (const s of [-1, 1]) add(drawer, box(0.04, 0.26, out, 0.015), '#steel', [s * 0.46, y - 0.05, 0.47 + out / 2]);
  add(drawer, box(0.92, 0.03, out, 0.01), '#steel', [0, y - 0.17, 0.47 + out / 2]);
  for (let k = 0; k < 6; k++) add(files, box(0.82, 0.34, 0.025, 0.01), ['#ffffff', '#ffd98a', '#a9d4f5'][k % 3], [0, y + 0.06 + (k % 2) * 0.04, 0.56 + k * 0.085], 1, [-0.09, 0, 0]);
  toys.add('cabinet', to, 2.4, (age) => { drawer.position.z = -0.6 * (ease(clamp(age / 0.22)) - ease(clamp((age - 0.6) / 0.3))); files.position.y = bump(age - 0.8, 0.6) * 0.42; });
}

/** A small server that shows the history of a project in the air above it. */
function projector(to: T.Object3D, toys: Toys) {
  add(to, box(1.2, 0.72, 1.2, 0.12), '#rack', [0, 0.36, 0]);
  add(to, rod(0.46, 0.06, 0.42), '#tray', [0, 0.75, 0]);
  add(to, new T.TorusGeometry(0.4, 0.025, 10, 48), '#light', [0, 0.79, 0], 1, [Math.PI / 2, 0, 0], 1.8);
  const lights = lamps(to, [-0.36, -0.24, -0.12].map((x) => [x, 0.5, 0.605]));
  add(to, box(0.4, 0.03, 0.02, 0.008), '#light', [0.24, 0.5, 0.605], 1, [0, 0, 0], 1.2);

  const beam = new T.Mesh(new T.CylinderGeometry(0.78, 0.36, 1.5, 48, 1, true), new T.ShaderMaterial({
    transparent: true, depthWrite: false, side: T.DoubleSide, blending: T.AdditiveBlending, uniforms: {},
    vertexShader: 'varying float h; void main() { h = uv.y; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }',
    fragmentShader: 'varying float h; void main() { gl_FragColor = vec4(vec3(.2, .46, 1.) * pow(clamp(1. - h, 0., 1.), 1.6) * .34, 1.); }',
  }));
  beam.position.y = 1.55; to.add(beam);

  const graph = moves(new T.Group()); graph.position.y = 1.62; to.add(graph);
  const main = curve([[0, -0.62, 0], [0, 0, 0], [0, 0.72, 0]]), side = curve([[0, -0.36, 0], [0.3, -0.12, 0.08], [0.36, 0.14, 0.1], [0.24, 0.34, 0.06], [0, 0.5, 0]]);
  const other = curve([[0, -0.1, 0], [-0.26, 0.08, -0.08], [-0.34, 0.36, -0.12]]);
  for (const line of [main, side, other]) add(graph, new T.TubeGeometry(line, 40, 0.02, 8), '#light', [0, 0, 0], 1, [0, 0, 0], 1.3);
  for (const [line, at] of [[main, 0], [main, 0.2], [main, 0.44], [main, 0.84], [main, 1], [side, 0.3], [side, 0.62], [other, 0.55], [other, 1]] as [T.CatmullRomCurve3, number][]) {
    const p = line.getPoint(at); add(graph, ball, '#light', [p.x, p.y, p.z], 0.068, [0, 0, 0], 2);
  }
  graph.traverse((o) => { o.castShadow = o.receiveShadow = false; });
  toys.add('projector', to, 3.0, (age, t) => { const big = bump(age, 3); graph.rotation.y = t * 0.5 + ease(clamp(age / 3)) * Math.PI * 6; graph.scale.setScalar(1 + big * 0.75); graph.position.y = 1.62 + Math.sin(t * 1.1) * 0.035 + big * 0.55; beam.scale.set(1 + big * 0.35, 1 + big * 0.4, 1 + big * 0.35); });
  return lights;
}

/** A sign with a star on a stand. The number hangs above it, as a link of the page. */
export function starSign(office: T.Object3D) {
  const g = group(office, 1.0, 4.05, 0.12), point = new T.Shape();
  add(g, rod(0.3, 0.05, 0.26), '#steel', [0, 0.03, 0]);
  add(g, rod(0.035, 0.78), '#steel', [0, 0.42, 0]);
  for (let i = 0; i < 10; i++) { const a = i * Math.PI / 5, r = i % 2 ? 0.145 : 0.33; point[i ? 'lineTo' : 'moveTo'](Math.sin(a) * r, Math.cos(a) * r); }
  const star = moves(new T.Group()); star.position.y = 1.08; g.add(star);
  const paint = new T.MeshStandardMaterial({ roughness: 0.35, metalness: 0.1 }), body = new T.Mesh(new T.ExtrudeGeometry(point, { depth: 0.1, bevelEnabled: true, bevelSize: 0.03, bevelThickness: 0.03, bevelSegments: 3 }), paint);
  body.position.z = -0.05; body.castShadow = true; star.add(body);
  const blue = new T.Color('#3f78ea'), gold = new T.Color('#ffb81f');
  let turned = 0, last = 0;
  /** `warm` goes from 0 to 1 while somebody comes near: it turns to gold, glows, grows and spins. */
  const move = (t: number, warm: number) => {
    turned += Math.min(0.05, Math.max(0, t - last)) * (0.7 + warm * 4.6); last = t;
    star.rotation.y = Math.sin(turned) * 0.5 * (1 - warm) + turned * warm;
    star.scale.setScalar(1 + warm * (0.42 + Math.sin(t * 6) * 0.06)); star.position.y = 1.08 + warm * 0.16;
    paint.color.lerpColors(blue, gold, warm); paint.emissive.copy(gold); paint.emissiveIntensity = warm * 0.95;
  };
  return { star, move };
}

/** What stands around in the office. The answer moves it. */
export function furnish(office: T.Object3D, toys: Toys) {
  const racks = ([[5.0, -4.7, -0.42, 2.75], [6.12, -4.05, -0.6, 2.2]] as const).map(([x, z, turn, height]) => {
    const g = group(office, x, z, turn), lights = rack(g, height); let hurry = 1e6;
    toys.add('rack', g, height + 0.35, (age) => { hurry = age; g.rotation.z = Math.sin(age * 46) * 0.014 * Math.max(0, 1 - age / 1.8); });
    return { lights, hurry: () => hurry };
  });
  cabinet(group(office, -6.5, 1.5, 0.55), toys);
  const shown = projector(group(office, 6.35, 1.7, -0.45), toys);
  const blink = (t: number, pace: number, phase: number) => Math.sin(t * pace * 4 + phase) + Math.sin(t * pace * 1.7 + phase * 3) > -0.35;
  return (t: number) => {
    for (const { on, pace, phase } of shown) on.visible = blink(t, pace, phase);
    // After a click, a wave of light runs up the rack.
    for (const { lights, hurry } of racks) lights.forEach(({ on, pace, phase }, i) => { on.visible = hurry() < 2.6 ? Math.sin(hurry() * 15 - i * 0.55) > 0.1 : blink(t, pace, phase); });
  };
}
