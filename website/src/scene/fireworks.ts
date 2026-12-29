import * as T from 'three';

/** How big a show is: every ten stars, every fifty, every hundred. */
export type Size = 1 | 2 | 3;
const SHOWS: Record<Size, { bursts: number; sparks: number; seconds: number }> = { 1: { bursts: 12, sparks: 90, seconds: 11 }, 2: { bursts: 22, sparks: 110, seconds: 13 }, 3: { bursts: 44, sparks: 120, seconds: 18 } };
/** Every spark is drawn several times, a little later each time and weaker. That is its trail. */
const TRAIL = 9, LAG = 0.034;
const TINTS = ['#ffc94d', '#6ea2ff', '#ffffff', '#ff8a5c', '#9cc0ff', '#ffe29a'];

/** Where the points of a number lie, so that sparks can write it into the sky. */
function written(text: string): [number, number][] {
  const canvas = document.createElement('canvas'), c = canvas.getContext('2d', { willReadFrequently: true })!;
  canvas.width = 64 * text.length; canvas.height = 96;
  c.font = '800 96px system-ui, sans-serif'; c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillText(text, canvas.width / 2, 52);
  const { data } = c.getImageData(0, 0, canvas.width, canvas.height), points: [number, number][] = [];
  for (let y = 0; y < canvas.height; y += 3) for (let x = 0; x < canvas.width; x += 3) if (data[(y * canvas.width + x) * 4 + 3] > 128) points.push([(x - canvas.width / 2) / 12, (canvas.height / 2 - y) / 12]);
  return points;
}

/**
 * Rockets that rise, burst, slow down in the air and fall. Every spark knows from the start what it will do,
 * so the graphics card alone moves them.
 */
export class Fireworks {
  readonly scene = new T.Scene();
  private readonly paint: T.ShaderMaterial;
  private sparks?: T.Points;
  private flashes: { when: number; tint: T.Color; power: number }[] = [];
  private ends = 0;
  private readonly light = new T.Color();

  constructor(depth: T.Texture) {
    this.paint = new T.ShaderMaterial({
      glslVersion: T.GLSL3, transparent: true, depthTest: false, depthWrite: false, blending: T.AdditiveBlending, toneMapped: false,
      uniforms: { time: { value: 0 }, height: { value: 1 }, depth: { value: depth } },
      vertexShader: /* glsl */ `
        in vec3 aim, tint; in vec4 kind; in float lag; out vec3 glow; uniform float time, height;
        void main() {
          float age = time - kind.x - lag, life = kind.y; vec3 p = position; float light = 0.;
          if (age < 0.) {
            // One spark in twelve is the tail of the rocket on its way up.
            float up = 1. + age / 1.1; if (up > 0. && kind.w < .085) { p.y -= 15. * (1. - up) * (1. - up) + kind.w * 14. * (1.1 - up); p.x += sin(up * 9. + kind.w * 60.) * .05; light = .55 * up; }
          } else if (age < life) {
            float fade = 1. - age / life;
            if (kind.z > .5) { p += aim * (1. - exp(-age * 5.)); float late = max(0., age - life * .55); p.y -= late * late * 1.6; light = min(1., fade * 2.2) * (.75 + .25 * sin(time * 17. + kind.w * 90.)); }
            else { p += aim * (1. - exp(-age * 2.1)) / 2.1; p.y -= .75 * age * age; light = fade * fade * (fade < .45 ? .55 + .75 * step(.4, fract(time * 9. + kind.w * 13.)) : 1.) + exp(-age * 9.) * 2.5; }
          }
          float follows = 1. - lag / (${(TRAIL * LAG).toFixed(3)}); glow = tint * light * 3.4 * follows * follows;
          vec4 seen = modelViewMatrix * vec4(p, 1.); gl_Position = light > .004 ? projectionMatrix * seen : vec4(2., 2., 2., 1.);
          gl_PointSize = height * (kind.z > .5 ? .25 : (.23 + .3 * exp(-max(age, 0.) * 6.)) * (.55 + .45 * follows)) / -seen.z * 1.9;
        }`,
      fragmentShader: /* glsl */ `
        in vec3 glow; out vec4 color; uniform sampler2D depth;
        void main() {
          if (texelFetch(depth, ivec2(gl_FragCoord.xy), 0).r < gl_FragCoord.z) discard;
          float d = length(gl_PointCoord - .5) * 2.; if (d > 1.) discard;
          color = vec4(glow * (pow(1. - d, 2.2) + smoothstep(.34, .12, d)), 1.);
        }`,
    });
  }

  get isOn() { return this.sparks !== undefined; }

  /** Starts a show at `now`, and says how many seconds it takes. `number` is written into the sky at its end. */
  start(now: number, size: Size, number?: number) {
    const { bursts, sparks, seconds } = SHOWS[size], place: number[] = [], aim: number[] = [], tint: number[] = [], kind: number[] = [], lag: number[] = [], c = new T.Color(), way = new T.Vector3();
    this.stop();
    const add = (at: number[], to: T.Vector3, color: T.Color, when: number, life: number, isWritten: boolean) => { place.push(...at); aim.push(to.x, to.y, to.z); tint.push(color.r, color.g, color.b); const seed = Math.random(); for (let k = 0; k < (isWritten ? 1 : TRAIL); k++) { if (k) { place.push(...at); aim.push(to.x, to.y, to.z); tint.push(color.r, color.g, color.b); } kind.push(when, life, Number(isWritten), seed); lag.push(k * LAG); } };
    const burst = (when: number, at: number[], power: number, first: string, second: string, count: number) => {
      const isRing = Math.random() < 0.28, tilt = new T.Euler(Math.random() * 3, Math.random() * 3, 0);
      for (let i = 0; i < count; i++) {
        way.randomDirection(); if (isRing) { way.set(Math.cos(i), Math.sin(i), 0).applyEuler(tilt); }
        way.multiplyScalar(power * (isRing ? 1 : 0.72 + Math.random() * 0.4));
        add(at, way, c.set(i % 3 ? first : second), when, 1.9 + Math.random() * 1.1, false);
      }
      this.flashes.push({ when, tint: new T.Color(first), power: power / 9 });
    };
    const last = seconds - 3.4;
    for (let i = 0; i < bursts; i++) {
      // More and more of them towards the end.
      const when = now + 1.2 + (i / bursts) ** 0.72 * (last - 1.4), side = i % 2 ? 1 : -1, first = Math.floor(Math.random() * TINTS.length);
      burst(when, [side * (2.5 + Math.random() * 12.5), 5.4 + Math.random() * 4.6, -13 - Math.random() * 10], 6 + Math.random() * 3.5 + size, TINTS[first], TINTS[(first + 1) % TINTS.length], sparks);
    }
    if (number) {
      const scale = 0.66 + size * 0.05;
      for (const [x, y] of written(String(number))) add([0, 6.9, -12], way.set(x * scale, y * scale, 0), c.set(Math.random() < 0.8 ? '#ffc94d' : '#ffffff'), now + last, 3.4, true);
      this.flashes.push({ when: now + last, tint: new T.Color('#ffc94d'), power: 2 });
    }
    this.build(place, aim, tint, kind, lag);
    this.ends = now + seconds + 0.6;
    return seconds;
  }

  /** A handful of golden sparks at one place. */
  sprinkle(now: number, at: T.Vector3) {
    if (this.isOn) return;
    const place: number[] = [], aim: number[] = [], tint: number[] = [], kind: number[] = [], c = new T.Color(), way = new T.Vector3();
    for (let i = 0; i < 70; i++) { way.randomDirection().multiplyScalar(2.4 + Math.random() * 1.6); way.y = Math.abs(way.y) + 0.6; place.push(at.x, at.y, at.z); aim.push(way.x, way.y, way.z); c.set(i % 4 ? '#ffc94d' : '#ffffff'); tint.push(c.r, c.g, c.b); kind.push(now, 1 + Math.random() * 0.7, 0, Math.random()); }
    this.build(place, aim, tint, kind);
    this.ends = now + 1.8;
  }

  private build(place: number[], aim: number[], tint: number[], kind: number[], lag: number[] = kind.filter((_, i) => i % 4 === 0).map(() => 0)) {
    const shape = new T.BufferGeometry(), put = (name: string, list: number[], size: number) => shape.setAttribute(name, new T.Float32BufferAttribute(list, size));
    put('position', place, 3); put('aim', aim, 3); put('tint', tint, 3); put('kind', kind, 4); put('lag', lag, 1);
    this.sparks = new T.Points(shape, this.paint); this.sparks.frustumCulled = false; this.scene.add(this.sparks);
  }

  stop() { this.sparks?.removeFromParent(); this.sparks?.geometry.dispose(); this.sparks = undefined; this.flashes = []; }

  /** Moves on, and gives the light that the bursts throw on everything else. */
  move(now: number, height: number) {
    this.light.setRGB(0, 0, 0);
    if (!this.isOn) return this.light;
    if (now > this.ends) { this.stop(); return this.light; }
    this.paint.uniforms.time.value = now; this.paint.uniforms.height.value = height;
    for (const { when, tint, power } of this.flashes) { const age = now - when; if (age > 0 && age < 1.5) { const p = power * Math.exp(-age * 4.2); this.light.r += tint.r * p; this.light.g += tint.g * p; this.light.b += tint.b * p; } }
    return this.light;
  }
}
