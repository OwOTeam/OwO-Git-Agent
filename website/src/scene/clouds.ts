import * as T from 'three';
import type { Light } from './daylight';
import { cloudShape, HASH } from './noise';
import { Sheet } from './sheet';

/**
 * Real clouds: a volume of fog. For every pixel a ray goes through it, and at every step it asks how much
 * sunlight gets to this place through the rest of the cloud. That gives the bright rims, the grey bellies
 * and the soft edges that no surface has.
 *
 * It is painted smaller than the screen and with few steps, and every picture tries other places along the
 * ray. The pictures before are kept and mixed in, so the result is smooth.
 */
const FRAGMENT = /* glsl */ `
  precision highp sampler3D;
  in vec2 u; out vec4 color;
  uniform sampler3D rough, fine; uniform sampler2D depth, past;
  uniform mat4 back, before; uniform vec3 eye, sun, sunlight, above, below, haze;
  uniform vec3 flash; uniform float time, frame, keep, near, far, steps, cover;
  ${HASH}
  const float FLOOR = -19., CEILING = 17.;

  float remap(float v, float a, float b) { return clamp((v - a) / (b - a), 0., 1.); }

  float density(vec3 p, bool exact) {
    vec3 q = p + vec3(time * .22, 0., time * .08);
    vec2 land = texture(rough, vec3(q.xz * .0042, .37)).rg;
    float away = length(p.xz * vec2(.8, 1.));
    // Round the office the sea of clouds lies low. Far away towers grow out of it.
    float tower = smoothstep(26., 95., away) * smoothstep(.44, .72, land.r);
    float top = mix(-5.2 - 2.6 * (1. - land.g), CEILING, tower * .92);
    float h = (p.y - FLOOR) / (top - FLOOR);
    if (h <= 0. || h >= 1.) return 0.;
    float body = smoothstep(0., .16, h) * smoothstep(1., mix(.62, .3, tower), h);
    vec4 n = texture(rough, q * vec3(.021, .027, .021));
    float shape = remap(n.r, 1. - (n.g * .625 + n.b * .25 + n.a * .125) * 1.05, 1.) * .55 + n.r * .55;
    float d = remap(shape * body, 1. - cover * mix(.86, 1.06, land.r), 1.);
    if (d <= 0. || !exact) return d;
    vec3 f = texture(fine, q * .092 + vec3(0., time * .012, 0.)).gba;
    float wisp = dot(f, vec3(.6, .27, .13));
    // Below, the edge frays. Above, it billows.
    wisp = mix(1. - wisp, wisp, clamp(h * 3.5, 0., 1.));
    return remap(d, wisp * .5, 1.) * mix(1., 2.6, h);
  }

  float phase(float c, float g) { return (1. - g * g) / (12.566 * pow(1. + g * g - 2. * g * c, 1.5)); }

  /** What of the sunlight arrives. Light that bounces inside a cloud goes further, hence three times weaker and wider. */
  float arrives(vec3 p, float c) {
    float sum = 0., size = .55, t = 0.;
    for (int i = 0; i < 6; i++) { t += size; sum += density(p + sun * t, i < 3) * size; size *= 1.75; }
    float light = 0., less = 1., weight = 1., g = 1.;
    for (int i = 0; i < 3; i++) { light += weight * exp(-sum * .95 * less) * mix(phase(c, -.18 * g), phase(c, .78 * g), .42); less *= .28; weight *= .58; g *= .5; }
    return light;
  }

  void main() {
    vec4 w = back * vec4(u * 2. - 1., 1., 1.); vec3 ray = normalize(w.xyz / w.w - eye);
    float z = texture(depth, u).r, wall = 1e5;
    if (z < 1.) { vec4 s = back * vec4(u * 2. - 1., z * 2. - 1., 1.); wall = length(s.xyz / s.w - eye); }

    float a = (FLOOR - eye.y) / ray.y, b = (CEILING - eye.y) / ray.y;
    float t0 = max(0., min(a, b)), t1 = min(min(max(a, b), wall), 330.);
    if (eye.y > FLOOR && eye.y < CEILING) t0 = 0.;
    vec3 light = vec3(0.); float clear = 1., reach = 0., mass = 0.;
    float c = dot(ray, sun), jitter = fract(hash(gl_FragCoord.xy) + frame * .61803399);
    if (t1 > t0) {
      float size = max(.55, (min(t1, t0 + 150.) - t0) / steps), t = t0 + size * jitter; int empty = 0;
      for (int i = 0; i < 128; i++) {
        if (t > t1 || clear < .012 || float(i) > steps) break;
        vec3 p = eye + ray * t; float here = size * (1. + t * .011);
        float rough = density(p, false);
        if (rough > 0.) {
          float d = density(p, true);
          if (d > .003) {
            float h = clamp((p.y - FLOOR) / (CEILING - FLOOR), 0., 1.);
            vec3 glow = sunlight * arrives(p, c) * (1. - .5 * exp(-d * 5.)) * 14. + mix(below, above, smoothstep(.05, .75, h)) * (.55 + .45 * exp(-d * 2.)) + flash * (.25 + .75 * h) * exp(-length(p.xz - vec2(0., -20.)) * .02);
            float far = 1. - exp(-t * .0052); glow = mix(glow, haze, far);
            float through = exp(-d * here * 1.25);
            light += clear * (1. - through) * glow; mass += clear * (1. - through); reach += t * clear * (1. - through); clear *= through;
          }
          t += here * .6;
        } else t += here * 1.25;
      }
    }
    vec4 now = vec4(light, 1. - clear);
    // Where was this place in the picture before?
    vec3 place = eye + ray * (mass > .01 ? reach / mass : 120.);
    vec4 old = before * vec4(place, 1.); vec2 o = old.xy / old.w * .5 + .5;
    float stays = all(greaterThan(o, vec2(0.))) && all(lessThan(o, vec2(1.))) ? keep : 0.;
    color = mix(now, texture(past, o), stays);
  }`;

export class Clouds {
  private readonly sheet: Sheet;
  private targets: [T.WebGLRenderTarget, T.WebGLRenderTarget];
  private readonly last = new T.Matrix4();
  private readonly here = new T.Matrix4();
  private frame = 0;
  private fresh = true;
  private isFlashing = false;

  constructor(private readonly renderer: T.WebGLRenderer) {
    const { rough, fine } = cloudShape(renderer), make = () => new T.WebGLRenderTarget(4, 4, { type: T.HalfFloatType, depthBuffer: false });
    this.targets = [make(), make()];
    const color = () => ({ value: new T.Color() });
    this.sheet = new Sheet(FRAGMENT, {
      rough: { value: rough }, fine: { value: fine }, depth: { value: null }, past: { value: null }, back: { value: new T.Matrix4() }, before: { value: new T.Matrix4() },
      eye: { value: new T.Vector3() }, sun: { value: new T.Vector3() }, sunlight: color(), above: color(), below: color(), haze: color(), flash: color(),
      time: { value: 0 }, frame: { value: 0 }, keep: { value: 0 }, near: { value: 0 }, far: { value: 0 }, steps: { value: 64 }, cover: { value: 0.5 },
    });
  }

  get picture() { return this.targets[0].texture; }

  size(width: number, height: number, steps: number) {
    for (const target of this.targets) target.setSize(Math.ceil(width), Math.ceil(height));
    this.sheet.uniforms.steps.value = steps;
    this.fresh = true;
  }

  dress(light: Light) {
    const u = this.sheet.uniforms;
    u.sun.value.set(...light.from).normalize();
    u.sunlight.value.set(light.sun).multiplyScalar(light.cloud.sun);
    u.above.value.set(light.cloud.above); u.below.value.set(light.cloud.below); u.haze.value.set(light.fog); u.cover.value = light.cloud.cover;
    this.fresh = true;
  }

  /** Light of fireworks. */
  flash(light: T.Color) { this.sheet.uniforms.flash.value.copy(light).multiplyScalar(0.55); this.isFlashing = light.r + light.g + light.b > 0.02; }

  /** The pictures before are of another place. */
  cut() { this.fresh = true; }

  paint(camera: T.PerspectiveCamera, depth: T.Texture, time: number) {
    const u = this.sheet.uniforms;
    this.here.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
    u.back.value.copy(this.here).invert(); u.before.value.copy(this.fresh ? this.here : this.last); u.eye.value.copy(camera.position);
    u.depth.value = depth; u.past.value = this.targets[0].texture; u.time.value = time; u.frame.value = this.frame++ % 64; u.keep.value = this.fresh ? 0 : this.isFlashing ? 0.72 : 0.9;
    this.sheet.paint(this.renderer, this.targets[1]);
    this.targets.reverse(); this.last.copy(this.here); this.fresh = false;
  }
}
