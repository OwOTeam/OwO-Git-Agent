import * as T from 'three';
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js';

type Three = [number, number, number];

// The office is grey clay and one blue, each for the light and the dark theme. The crew has soft colours of its own.
// The owl has the strong orange of the logo, because it is the one that waits for the visitor.
const BLUE = ['#2f66dd', '#4d83f0'], PALE = ['#c9daf8', '#33476f'], WHITE = ['#ffffff', '#c9d0de'];
const TONES: Record<string, string[]> = {
  '#f0dcc0': ['#eceff4', '#3b404e'], '#b98a63': ['#ccd3de', '#2f3340'], '#8a5a44': ['#a3acbb', '#252934'],
  '#bfdff2': BLUE, '#d9edf8': PALE, '#fffaf3': ['#fbfcfe', '#4a5060'], '#ead8c2': ['#e0e5ed', '#414655'], '#d9c0a3': ['#c3cad6', '#353a47'],
  '#ffd98a': ['#9dbcf5', '#6b98f2'], '#a9d4f5': BLUE, '#ffb59c': ['#b9c2d0', '#7b8496'], '#c5e99a': PALE, '#e9e2d8': ['#e4e8ef', '#5a6172'],
  '#6fa53a': ['#8794ab', '#4a5469'], '#8cc152': ['#a4b0c4', '#5b677f'], '#a3e635': ['#5a90f5', '#7fb0ff'],
  '#5b3a2b': ['#b08159', '#a87e5b'], '#3c241a': ['#7f5638', '#77543b'], '#fff4e6': WHITE,
  '#8f7be0': BLUE, '#a290ea': ['#4a7ce6', '#6595f5'], '#b9a9f5': ['#8fb0f5', '#93b7ff'],
  '#8d97a5': ['#aaa0cf', '#978ec0'], '#f5f3ef': WHITE, '#f3b7b0': ['#f2c6c9', '#c99aa2'], '#e88a80': ['#d98a8c', '#bd7a7f'],
  '#c9713a': ['#c98a66', '#b37c5f'], '#a95627': ['#a0664a', '#8f5d46'], '#b9622f': ['#b37453', '#a0694e'], '#ffd9b3': ['#f6e0c8', '#d8c3ad'], '#ffeedd': WHITE,
  '#eebc72': ['#f2d79f', '#d9bf8c'], '#d99b4a': ['#dfb070', '#c29b66'], '#fffaf0': WHITE, '#d9756a': ['#d98a8c', '#bd7a7f'], '#ffd9c8': PALE,
  '#dfe6ec': ['#c3e6df', '#9ac7bf'], '#f4f6f8': ['#ffffff', '#dfe5ee'], '#8d5a42': ['#98a3b6', '#4d566a'], '#b57a5c': ['#b3bdcc', '#667087'],
  '#7fb23f': ['#aab6ca', '#434c60'], '#a3cf5b': PALE, '#5f9334': ['#8b99b2', '#373f52'], '#ffffff': ['#ffffff', '#ffffff'],
  '#bone': ['#efe6d6', '#cfc8bd'], '#shrimp': ['#dba79c', '#b98a82'], '#crab': ['#bf7d72', '#a3685f'], '#fish': ['#93a7c4', '#8397b6'], '#berry': ['#5f6fae', '#6f80c4'], '#plum': ['#8d5a75', '#8a5c78'], '#nut': ['#b48d63', '#a07f5c'], '#shell': ['#7a5f47', '#6b5542'], '#seed': ['#4d5565', '#7a8396'],
  '#rack': ['#39424f', '#2a303b'], '#tray': ['#4d5868', '#3a4250'], '#steel': ['#cfd6e1', '#596274'], '#drawer': ['#e6eaf1', '#6a7488'], '#light': ['#3f82ff', '#8fbaff'], '#quiet': ['#66748a', '#4a566b'],
};

export const LOGO = '#f4623a';
const paints: Record<string, { material: T.MeshStandardMaterial; tones: string[]; glow: number }> = {};
let isLogo = false;
/** While this runs, the colour of the logo stays what it is. Everywhere else it turns blue. */
export function inLogoColours<R>(make: () => R): R { isLogo = true; const made = make(); isLogo = false; return made; }

function paint(c: string, glow = 0) {
  const kept = c === LOGO && isLogo, key = `${c}${glow}${kept}`;
  return (paints[key] ??= { material: new T.MeshStandardMaterial({ roughness: 0.62 }), tones: c === LOGO && !kept ? BLUE : TONES[c] ?? [c, c], glow }).material;
}

export function dressClay(isDark: boolean) {
  for (const { material, tones, glow } of Object.values(paints)) {
    const tone = tones[Number(isDark)];
    material.color.set(tone); material.emissive.set(glow ? tone : '#000'); material.emissiveIntensity = glow * (isDark ? 2.5 : 1);
  }
}

export const ball = new T.SphereGeometry(1, 28, 20);
export const add = (to: T.Object3D, geo: T.BufferGeometry, c: string, [x, y, z]: Three = [0, 0, 0], s: number | Three = 1, r: Three = [0, 0, 0], glow = 0) => {
  const m = new T.Mesh(geo, paint(c, glow));
  m.position.set(x, y, z);
  if (typeof s === 'number') m.scale.setScalar(s); else m.scale.set(...s);
  m.rotation.set(...r);
  m.castShadow = m.receiveShadow = true;
  to.add(m);
  return m;
};
export const box = (w: number, h: number, d: number, r = 0.06) => new RoundedBoxGeometry(w, h, d, 3, Math.min(r, w / 2.1, h / 2.1, d / 2.1));
export const rod = (r: number, h: number, r2 = r) => new T.CylinderGeometry(r2, r, h, 24);
export const INK = '#2a0c0a';

export const curve = (points: Three[]) => new T.CatmullRomCurve3(points.map((p) => new T.Vector3(...p)));
export const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const ease = (v: number) => v * v * (3 - 2 * v);
