import * as T from 'three';
import type { Light } from './daylight';
import { HASH } from './noise';

/** The air behind everything: colours by height, the sun or the moon with its glow, and stars. */
export function makeSky() {
  const color = () => ({ value: new T.Color() });
  const uniforms = { top: color(), mid: color(), low: color(), glow: color(), sun: { value: new T.Vector3() }, disc: { value: 0 }, halo: { value: 0 }, stars: { value: 0 }, time: { value: 0 } };
  const air = new T.ShaderMaterial({
    glslVersion: T.GLSL3, uniforms, side: T.BackSide, depthWrite: false, toneMapped: false, fog: false,
    vertexShader: 'out vec3 way; void main() { way = position; vec4 p = projectionMatrix * mat4(mat3(viewMatrix)) * vec4(position, 1.); gl_Position = p.xyww; }',
    fragmentShader: /* glsl */ `
      in vec3 way; out vec4 color; uniform vec3 top, mid, low, glow, sun; uniform float disc, halo, stars, time;
      ${HASH}
      void main() {
        vec3 d = normalize(way); float h = d.y;
        vec3 c = mix(low, mid, smoothstep(-.02, .13, h)); c = mix(c, top, smoothstep(.08, .62, h));
        float near = max(0., dot(d, sun));
        c += glow * halo * (pow(near, 6.) * .32 + pow(near, 60.) * .5 + pow(near, 700.) * .8);
        c = mix(c, glow * (1. + disc), smoothstep(.99955, .9997, near) * min(1., disc));
        vec2 g = vec2(atan(d.x, d.z) * 26., h * 30.), i = floor(g), f = fract(g) - .5; float s = hash(i);
        if (s > .8) c += stars * smoothstep(.0, .25, h) * smoothstep(.06, 0., length(f - (vec2(hash(i + 9.), hash(i + 31.)) - .5) * .8)) * (.5 + .4 * sin(time * 1.3 + s * 90.)) * (s - .7) * 3.;
        color = vec4(c, 1.);
      }`,
  });
  const dome = new T.Mesh(new T.SphereGeometry(100, 32, 24), air);
  dome.frustumCulled = false; dome.renderOrder = -10;
  const dress = (l: Light) => {
    uniforms.top.value.set(l.top); uniforms.mid.value.set(l.mid); uniforms.low.value.set(l.low); uniforms.glow.value.set(l.glow);
    uniforms.sun.value.set(...l.from).normalize(); uniforms.disc.value = l.disc; uniforms.halo.value = l.halo; uniforms.stars.value = l.stars;
  };
  return { dome, dress, uniforms };
}
