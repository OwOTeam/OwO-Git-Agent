import * as T from 'three';

/** Shared by every shader here: random numbers that repeat, so that a texture has no seam. */
export const HASH = /* glsl */ `
  float hash(vec2 p) { uvec2 q = uvec2(ivec2(floor(p)) + 32768) * uvec2(1597334673u, 3812015801u); uint n = (q.x ^ q.y) * 1597334673u; n ^= n >> 15; n *= 2246822519u; n ^= n >> 13; return float(n) / 4294967295.; }
  vec3 hash3(vec3 p, float size) { uvec3 q = uvec3(ivec3(mod(floor(p), size))) * uvec3(1597334673u, 3812015801u, 2798796415u); uint n = q.x ^ q.y ^ q.z; uvec3 m = n * uvec3(1597334673u, 3812015801u, 2798796415u); m ^= m >> 15; m *= 2246822519u; m ^= m >> 13; return vec3(m) / 4294967295.; }
`;

const VERTEX = 'out vec2 u; void main() { u = uv; gl_Position = vec4(position.xy, 0., 1.); }';

/**
 * The shape of clouds as a block of numbers. R is the rough shape, billowing and connected; G, B and A are
 * finer and finer cells, which eat into its edge. Painted once by the graphics card, slice by slice.
 */
function block(renderer: T.WebGLRenderer, size: number, cells: number, billow: boolean) {
  const target = new T.WebGL3DRenderTarget(size, size, size, { depthBuffer: false });
  Object.assign(target.texture, { wrapS: T.RepeatWrapping, wrapT: T.RepeatWrapping, wrapR: T.RepeatWrapping, minFilter: T.LinearFilter, magFilter: T.LinearFilter });
  const paint = new T.ShaderMaterial({
    glslVersion: T.GLSL3,
    uniforms: { slice: { value: 0 } },
    vertexShader: VERTEX,
    fragmentShader: /* glsl */ `
      in vec2 u; out vec4 color; uniform float slice;
      ${HASH}
      float cell(vec3 p, float n) {
        p *= n; vec3 i = floor(p), f = fract(p); float near = 1.;
        for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) for (int z = -1; z <= 1; z++) { vec3 o = vec3(x, y, z); vec3 d = o + hash3(i + o, n) - f; near = min(near, dot(d, d)); }
        return 1. - sqrt(near);
      }
      float slope(vec3 i, vec3 f, vec3 o, float n) { return dot(hash3(i + o, n) * 2. - 1., f - o); }
      float wave(vec3 p, float n) {
        p *= n; vec3 i = floor(p), f = fract(p), w = f * f * f * (f * (f * 6. - 15.) + 10.);
        return mix(mix(mix(slope(i, f, vec3(0, 0, 0), n), slope(i, f, vec3(1, 0, 0), n), w.x), mix(slope(i, f, vec3(0, 1, 0), n), slope(i, f, vec3(1, 1, 0), n), w.x), w.y),
                   mix(mix(slope(i, f, vec3(0, 0, 1), n), slope(i, f, vec3(1, 0, 1), n), w.x), mix(slope(i, f, vec3(0, 1, 1), n), slope(i, f, vec3(1, 1, 1), n), w.x), w.y), w.z);
      }
      float cells(vec3 p, float n) { return cell(p, n) * .625 + cell(p, n * 2.) * .25 + cell(p, n * 4.) * .125; }
      void main() {
        vec3 p = vec3(u, slice); const float n = ${cells.toFixed(1)};
        float a = cells(p, n), b = cells(p, n * 2.), c = cells(p, n * 4.), shape = a;
        ${billow ? 'float w = 0., s = .5; for (int i = 0; i < 5; i++) { w += s * wave(p, n * exp2(float(i))); s *= .5; } w = clamp(w * .9 + .5, 0., 1.); shape = clamp((w - (a - 1.)) / (2. - a) , 0., 1.); shape = mix(w, shape, .75) ;' : ''}
        color = vec4(shape, a, b, c);
      }`,
  });
  const scene = new T.Scene(), eye = new T.OrthographicCamera(-1, 1, 1, -1, 0, 1), sheet = new T.Mesh(new T.PlaneGeometry(2, 2), paint);
  sheet.frustumCulled = false;
  scene.add(sheet);
  for (let i = 0; i < size; i++) {
    paint.uniforms.slice.value = (i + 0.5) / size;
    renderer.setRenderTarget(target, i);
    renderer.render(scene, eye);
  }
  renderer.setRenderTarget(null);
  paint.dispose();
  return target.texture;
}

export const cloudShape = (renderer: T.WebGLRenderer) => ({ rough: block(renderer, 96, 4, true), fine: block(renderer, 32, 3, false) });
