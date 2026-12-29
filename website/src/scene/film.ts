import { HASH } from './noise';

/** Lays the clouds over the scene. What stands in front of them was already left out when they were painted. */
export const MIX = /* glsl */ `
  in vec2 u; out vec4 color; uniform sampler2D scene, clouds, depth;
  void main() {
    vec4 c = texture(clouds, u); vec2 e = 1. / vec2(textureSize(clouds, 0)); vec4 near = vec4(0.); float count = 0.; bool isThing = texture(depth, u).r < 1., isEdge = false;
    // The clouds have fewer points than the screen. At the edge of a thing, take the neighbours that belong to the same side.
    for (int i = 0; i < 4; i++) {
      vec4 n = texture(clouds, u + e * vec2(i < 2 ? -1. : 1., i % 2 == 0 ? -1. : 1.));
      bool isSame = (texture(depth, u + e * vec2(i < 2 ? -1. : 1., i % 2 == 0 ? -1. : 1.)).r < 1.) == isThing;
      if (isSame) { near += n; count += 1.; } else isEdge = true;
    }
    if (isEdge && count > 0.) c = near / count;
    color = vec4(texture(scene, u).rgb * (1. - c.a) + c.rgb, 1.);
  }`;

/** The lens: depth of field, glow, the flight through clouds between two screens, and the curve of a film. */
export const LENS = /* glsl */ `
  in vec2 u; out vec4 color; uniform sampler2D picture; uniform float k, soft, turn, aspect, time; uniform vec3 mist, sunny;
  ${HASH}
  vec2 dirs(vec2 p) { float a = hash(p) * 6.2832; return vec2(cos(a), sin(a)); }
  float noise(vec2 p) { vec2 i = floor(p), f = p - i, w = f*f*f*(f*(f*6.-15.)+10.); return .5 + .72*mix(mix(dot(dirs(i), f), dot(dirs(i+vec2(1,0)), f-vec2(1,0)), w.x), mix(dot(dirs(i+vec2(0,1)), f-vec2(0,1)), dot(dirs(i+vec2(1,1)), f-vec2(1,1)), w.x), w.y); }
  float fbm(vec2 p) { float s = 0., w = .5; for (int i = 0; i < 5; i++) { s += w*noise(p); p = mat2(1.6, 1.2, -1.2, 1.6)*p + 7.1; w *= .5; } return s; }
  float billow(vec2 p) { float q = fbm(p*1.4); return fbm(p*1.1 + q*1.3); }
  vec3 at(vec2 p, float level) { return textureLod(picture, p, level).rgb; }
  vec3 blurred() { vec3 s = vec3(0.); float j = hash(gl_FragCoord.xy)*6.28; for (int i = 0; i < 14; i++) { float r = sqrt((float(i)+.5)/14.)*.02*soft, q = float(i)*2.4+j; s += at(u + vec2(cos(q)/aspect, sin(q))*r, 2.*soft); } return s/14.; }
  vec3 rush(float size, float smear) { vec3 s = vec3(0.); float j = hash(gl_FragCoord.xy); for (int i = 0; i < 10; i++) s += at(.5 + (u-.5) * (size - smear*(float(i)+j)/10.), 1.); return s/10.; }
  void main() {
    vec3 c;
    if (k >= 1.) {
      if (soft > .01) c = blurred();
      else {
        // A little more contrast at the edges, held between what is around, so that no bright rims appear.
        vec2 e = 1. / vec2(textureSize(picture, 0)); c = at(u, 0.);
        vec3 l = at(u - vec2(e.x, 0.), 0.), r = at(u + vec2(e.x, 0.), 0.), o = at(u + vec2(0., e.y), 0.), d = at(u - vec2(0., e.y), 0.);
        c = clamp(c + (c - (l + r + o + d) * .25) * .55, min(c, min(min(l, r), min(o, d))), max(c, max(max(l, r), max(o, d))));
      }
    }
    else {
      float x = k*k*(3.-2.*k), up = sin(3.14159*x);
      c = x < .5 ? rush(1. - x*.5, x*.5) : rush(1., (1.-x)*.5);
      vec2 p = vec2((u.x-.5)*aspect, u.y-.5) * (2.4 - 1.6*x); p.y += turn*x*2.2;
      float n = billow(p), lit = clamp((n - billow(p + sunny.xy*.09))*3.2 + .62, 0., 1.3);
      float cover = smoothstep(.86-up*.98, 1.1-up*.9, n);
      c = mix(c, mist * (.58 + .5*lit), cover);
    }
    vec3 glow = (at(u, 4.) + at(u, 5.) + at(u, 6.)) / 3.;
    c += max(glow - .82, 0.) * .5;
    vec2 d = u-.5; c *= 1. - dot(d,d)*.3;
    c *= 1. + (hash(gl_FragCoord.xy + floor(time*24.)*17.) - .5) * .035;
    // Bright light runs out slowly, as on film, and keeps its colour.
    float m = max(c.r, max(c.g, c.b)); if (m > .62) c *= (.62 + .38*(1. - exp(-(m-.62)/.38))) / m;
    color = vec4(mix(c*12.92, 1.055*pow(max(c, 0.), vec3(1./2.4)) - .055, step(.0031308, c)), 1.);
  }`;
