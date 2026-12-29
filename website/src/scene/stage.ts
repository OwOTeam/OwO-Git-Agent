import * as T from 'three';
import { live } from './animals';
import { makeBranch } from './branch';
import { clamp, dressClay, ease } from './clay';
import { Clouds } from './clouds';
import { LIGHTS, type Sky } from './daylight';
import { LENS, MIX } from './film';
import { Fireworks, type Size } from './fireworks';
import { Dance } from './dance';
import { makeOffice, type Name } from './office';
import type { ToyName } from './toys';
import { Sheet } from './sheet';
import { Pointing } from './pointing';
import { makeSky } from './sky';
import { Stopwatch } from './stopwatch';
import { FLIGHT, LOW, SHOTS } from './shots';

/**
 * How much a computer can do: size of the clouds against the screen, steps of a ray, and how many points for
 * each one of the page. Only clouds may become coarser than the screen. A soft cloud is still a cloud, but a soft
 * office looks broken.
 */
const LEVELS = [{ clouds: 0.67, steps: 72, sharp: 1.75 }, { clouds: 0.5, steps: 60, sharp: 1.5 }, { clouds: 0.4, steps: 48, sharp: 1.25 }, { clouds: 0.3, steps: 36, sharp: 1 }];
/** Milliseconds for one picture. More than this is too much for sixty in a second. */
const ENOUGH = 12;

export interface Marks { name(name: Name | 'star' | 'say', x: number, y: number): void; near(isNear: boolean): void; away(name: Name, isAway: boolean): void }

export class Stage {
  private readonly renderer: T.WebGLRenderer;
  private readonly scene = new T.Scene();
  private readonly camera = new T.PerspectiveCamera(30, 1, 0.5, 400);
  private readonly dome = new T.HemisphereLight();
  private readonly sun = new T.DirectionalLight();
  private readonly lamp = new T.PointLight('#8fb2ff', 0, 26, 1.6);
  private readonly sky = makeSky();
  private readonly office = makeOffice();
  private readonly branch = makeBranch();
  private readonly dance = new Dance();
  private readonly pointing = new Pointing();
  /** The words hang above this. */
  private speaker?: { root: T.Object3D; height: number };
  private readonly clouds: Clouds;
  private readonly solid = new T.WebGLRenderTarget(4, 4, { type: T.HalfFloatType, samples: 4 });
  private readonly mixed = new T.WebGLRenderTarget(4, 4, { type: T.HalfFloatType, depthBuffer: false, generateMipmaps: true, minFilter: T.LinearMipmapLinearFilter });
  private readonly fireworks: Fireworks;
  private readonly burst = new T.PointLight('#fff', 0, 0, 0);
  private readonly starAt = new T.Vector2(-999, -999);
  private readonly pointer = new T.Vector2(-999, -999);
  private warm = 0; private isWanted = false; private isNear = false;
  private readonly watch: Stopwatch;
  private readonly mix: Sheet;
  private readonly lens: Sheet;
  private readonly mouse = new T.Vector2();
  private readonly ray = new T.Raycaster();
  private from: [number, number, number] = [0, 1, 0];
  private slide = 0; private left = 0; private turn = 1; private began = -1e9;
  private clock = 0; private last = 0; private asked = 0; private still = 0;
  private level = 0; private slow = 0; private counted = 0; private settled = false; private before = 0;
  /** For pictures of a moment of the flight. */
  hold = 0;

  constructor(canvas: HTMLCanvasElement, private readonly marks: Marks, private readonly calm: boolean) {
    this.renderer = new T.WebGLRenderer({ canvas, powerPreference: 'high-performance', preserveDrawingBuffer: calm });
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = T.PCFShadowMap;
    this.solid.depthTexture = new T.DepthTexture(4, 4, T.UnsignedIntType);
    this.fireworks = new Fireworks(this.solid.depthTexture);
    this.burst.position.set(0, 14, -8);
    this.watch = new Stopwatch(this.renderer.getContext() as WebGL2RenderingContext);
    this.clouds = new Clouds(this.renderer);
    this.mix = new Sheet(MIX, { scene: { value: this.solid.texture }, clouds: { value: null }, depth: { value: this.solid.depthTexture } });
    this.lens = new Sheet(LENS, { picture: { value: this.mixed.texture }, k: { value: 1 }, soft: { value: 0 }, turn: { value: 1 }, aspect: { value: 1 }, time: { value: 0 }, mist: { value: new T.Color() }, sunny: { value: new T.Vector3() } });
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(2048, 2048);
    Object.assign(this.sun.shadow.camera, { left: -11, right: 11, top: 11, bottom: -11, near: 1, far: 50 });
    this.sun.shadow.bias = -0.0004; this.sun.shadow.normalBias = 0.03; this.sun.shadow.radius = 4;
    this.lamp.position.set(0, 5.5, 1.5);
    this.scene.fog = new T.Fog('#fff', 60, 260);
    this.scene.add(this.sky.dome, this.dome, this.sun, this.sun.target, this.lamp, this.burst, this.office.office, this.branch.tree);
    // The hamster is inside its wheel, and should still be easy to meet.
    for (const a of this.office.crew) this.pointing.add(a.name, a.spot, a.g, a.name === 'hamster' ? 0.9 : 0);
    for (const toy of this.office.toys.all) this.pointing.add(toy.name, toy.root, toy.root);
    addEventListener('resize', () => this.fit());
    addEventListener('pointermove', (e) => { this.mouse.set(e.clientX / innerWidth * 2 - 1, 1 - e.clientY / innerHeight * 2); if (e.pointerType === 'mouse') this.pointer.set(e.clientX, e.clientY); });
    document.addEventListener('visibilitychange', () => { this.last = performance.now(); this.still = 0; this.wake(); });
  }

  dress(sky: Sky, isDark: boolean) {
    const l = LIGHTS[sky];
    this.sky.dress(l); this.clouds.dress(l); dressClay(isDark);
    this.scene.fog!.color.set(l.fog);
    this.dome.color.set(l.dome); this.dome.groundColor.set(l.ground); this.dome.intensity = l.fill;
    this.sun.color.set(l.sun); this.sun.intensity = l.strong; this.lamp.intensity = l.lamp;
    // The sun may stand behind the office. Its light on the faces then comes from the side.
    const [x, y, z] = l.from; this.from = [x, Math.max(y, 8), z < 0 ? 5 : z];
    this.lens.uniforms.mist.value.set(l.mist); this.lens.uniforms.sunny.value.set(...l.from).normalize();
    this.still = 0; this.wake();
  }

  start(slide: number) { this.slide = this.left = slide; this.fit(); }

  /** The camera leaves this screen, and arrives at another one. */
  fly(to: number, turn: number) { this.left = this.slide; this.slide = to; this.turn = turn; this.began = this.last = performance.now(); this.still = 0; this.wake(); }

  /** Who or what is at this place of the window: one of the crew, or a thing that answers. */
  who(x: number, y: number): { name: Name | ToyName; root: T.Object3D } | undefined {
    this.ray.setFromCamera(new T.Vector2(x / innerWidth * 2 - 1, 1 - y / innerHeight * 2), this.camera);
    const hit = this.pointing.find(this.ray.ray);
    return hit && { name: hit.name as Name | ToyName, root: hit.root };
  }

  poke(name: Name) { const a = this.office.crew.find((c) => c.name === name); if (!a) return; a.hop = this.clock; this.speaker = { root: a.spot, height: 2.15 * a.g.scale.y }; this.still = 0; this.wake(); }
  touch(root: T.Object3D) { const toy = this.office.toys.touch(root, this.clock); if (toy) this.speaker = toy; this.still = 0; this.wake(); }

  /** Whether this place of the window is on the star. */
  isStar(x: number, y: number) { return Math.hypot(x - this.starAt.x, y - this.starAt.y) < 42; }
  /** Gold as well for somebody who comes by keyboard. */
  want(isWanted: boolean) { this.isWanted = isWanted; this.still = 0; this.wake(); }
  sprinkle() { if (!this.calm) this.fireworks.sprinkle(this.clock, this.office.star.getWorldPosition(new T.Vector3())); }
  /** Fireworks behind the office. Gives the seconds they take: none for somebody who wants no motion. */
  celebrate(size: Size, number?: number) {
    if (this.calm) return 0; this.still = 0; this.wake();
    const seconds = this.fireworks.start(this.clock, size, number);
    this.dance.start(this.clock + 0.5, seconds - 1);
    return seconds;
  }
  endShow() { this.fireworks.stop(); this.dance.stop(this.clock); }

  get report() { return { level: this.level, ms: Math.round(this.slow * 10) / 10, settled: this.settled }; }

  private fit() {
    const l = LEVELS[this.level], w = innerWidth, h = innerHeight;
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, l.sharp)); this.renderer.setSize(w, h, false);
    const { width, height } = this.renderer.domElement;
    this.solid.setSize(width, height); this.mixed.setSize(width, height); this.clouds.size(w * l.clouds, h * l.clouds, l.steps);
    this.lens.uniforms.aspect.value = this.camera.aspect = w / h; this.camera.updateProjectionMatrix();
    this.still = 0; this.wake();
  }

  private wake() { if (!this.asked && !document.hidden) this.asked = requestAnimationFrame((now) => this.draw(now)); }

  /** Puts the camera where screen `n` wants it. `off` is how far it is from there: 1 on the way in, -1 on the way out. */
  private aim(n: number, off: number, t: number) {
    const shot = SHOTS[n], c = this.camera, far = shot.wide ? clamp(shot.wide / c.aspect, 1, 2.4) : 1, narrow = !!shot.end && c.aspect < 1.1;
    const [ax, ay, az] = shot.at, [ex, ey, ez] = shot.eye, x = narrow ? 0 : ax;
    const at = new T.Vector3(x, ay + (n === 0 ? (far - 1) * 2.4 : narrow ? 9 : 0), az);
    c.position.set(x + (ex - ax) * far, ay + (ey - ay) * far, az + (ez - az) * far);
    if (shot.live) c.position.x += this.mouse.x * 0.8 + Math.sin(t * 0.12) * 0.6;
    // It sinks into the clouds on the way down, and comes out of them on the way in.
    const way = off * off;
    c.position.y += (off > 0 ? 6 : -9) * way * this.turn; c.position.z += (off > 0 ? 8 : -9) * way; at.y += (off > 0 ? 2 : -12) * way * this.turn;
    c.lookAt(at); c.updateMatrixWorld();
    const low = !!shot.low, base = low ? LOW : 0;
    this.office.office.visible = !low; this.branch.tree.visible = low;
    this.sky.dome.position.copy(c.position);
    this.sun.position.set(this.from[0], base + this.from[1], this.from[2]); this.sun.target.position.y = base;
  }

  private draw(now: number) {
    this.asked = 0;
    const gap = now - this.last, dt = clamp(gap / 1000 || 0, 0, 0.05); this.last = now; this.clock += dt;
    const k = this.hold || (this.calm ? 1 : clamp((now - this.began) / FLIGHT)), t = this.calm ? 0 : this.clock, x = ease(k), arriving = x >= 0.5;
    const n = arriving ? this.slide : this.left, shot = SHOTS[n];
    this.aim(n, k >= 1 ? 0 : arriving ? (1 - x) * 2 : -x * 2, t);
    if (shot.low) live(this.branch.hero, t, this.clock, this.mouse); else { this.office.office.position.y = Math.sin(t * 0.5) * 0.1; this.office.move(t, this.clock, this.mouse, this.warm); this.dance.move(this.office.crew, this.clock, dt); this.office.office.updateMatrixWorld(); }
    if (n === 0) this.point();
    const near = n === 0 && k >= 1 && (this.isWanted || this.pointer.distanceTo(this.starAt) < 135);
    if (near !== this.isNear) { this.isNear = near; this.marks.near(near); }
    this.warm += (Number(near) - this.warm) * (this.calm ? 1 : 0.09);
    const light = this.fireworks.move(this.clock, this.renderer.domElement.height), power = Math.max(light.r, light.g, light.b);
    this.burst.intensity = power * 1.5; if (power > 0) this.burst.color.copy(light).multiplyScalar(1 / power);
    this.clouds.flash(light);

    const want = shot.soft ?? 0, lens = this.lens.uniforms, soft = k < 1 ? 0 : this.calm ? want : lens.soft.value + (want - lens.soft.value) * 0.16;
    this.sky.uniforms.time.value = t;
    this.watch.start();
    this.renderer.setRenderTarget(this.solid); this.renderer.render(this.scene, this.camera);
    this.clouds.paint(this.camera, this.solid.depthTexture!, t);
    this.mix.uniforms.clouds.value = this.clouds.picture; this.mix.paint(this.renderer, this.mixed);
    if (this.fireworks.isOn && !shot.low) { this.renderer.autoClear = false; this.renderer.setRenderTarget(this.mixed); this.renderer.render(this.fireworks.scene, this.camera); this.renderer.autoClear = true; }
    lens.k.value = k; lens.turn.value = this.turn; lens.time.value = t % 7; lens.soft.value = soft;
    this.lens.paint(this.renderer, null);
    const worked = this.watch.stop();
    this.measure(this.watch.works ? worked : gap / 1.4, k);

    this.still = k >= 1 && Math.abs(want - soft) < 0.01 ? this.still + 1 : 0;
    // Behind the pages to try, a slow computer shows a picture that stands still. The clouds need some pictures to become smooth.
    if (((shot.live || this.level === 0) && !this.calm) || this.still < 40 || this.hold) this.wake();
  }

  /** A slow computer gets coarser clouds, as long as that makes it faster. */
  private measure(ms: number | undefined, k: number) {
    if (ms === undefined || k < 1 || ms > 200 || !SHOTS[this.slide].live || this.settled || this.calm) return;
    // The first pictures also prepare the shaders.
    if (++this.counted <= 20) { this.slow = ms; return; }
    this.slow += (ms - this.slow) * 0.08;
    if (this.counted < 80) return;
    const isUseless = this.before > 0 && this.slow > this.before * 0.88;
    this.counted = 0; this.before = this.slow;
    if (isUseless) { this.level--; this.settled = true; this.fit(); } else if (this.slow > ENOUGH && this.level < LEVELS.length - 1) { this.level++; this.fit(); } else this.settled = true;
  }

  private point() {
    const v = new T.Vector3();
    if (this.speaker) { this.speaker.root.getWorldPosition(v); v.y += this.speaker.height; v.project(this.camera); this.marks.name('say', (v.x + 1) / 2 * innerWidth, (1 - v.y) / 2 * innerHeight); }
    this.office.star.getWorldPosition(v); v.y += 0.45; v.project(this.camera);
    const x = (v.x + 1) / 2 * innerWidth, y = (1 - v.y) / 2 * innerHeight;
    this.marks.name('star', x, y); this.starAt.set(x, y + 34);
    for (const a of this.office.crew) {
      // The name goes along when somebody walks, but does not bounce.
      v.set(a.g.position.x, a.name === 'hamster' && !a.isAway ? 3.25 : 2.15 * a.g.scale.y, a.g.position.z).applyMatrix4(a.spot.matrixWorld).project(this.camera);
      this.marks.away(a.name, a.isAway);
      this.marks.name(a.name, (v.x + 1) / 2 * innerWidth, (1 - v.y) / 2 * innerHeight);
    }
  }
}
