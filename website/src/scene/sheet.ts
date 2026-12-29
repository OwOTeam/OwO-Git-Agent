import * as T from 'three';

const eye = new T.OrthographicCamera(-1, 1, 1, -1, 0, 1), plane = new T.PlaneGeometry(2, 2);

/** A shader that fills a whole picture. */
export class Sheet {
  readonly uniforms: Record<string, T.IUniform>;
  private readonly scene = new T.Scene();

  constructor(fragmentShader: string, uniforms: Record<string, T.IUniform>) {
    this.uniforms = uniforms;
    const mesh = new T.Mesh(plane, new T.ShaderMaterial({
      glslVersion: T.GLSL3, uniforms, fragmentShader, depthTest: false, depthWrite: false, toneMapped: false,
      vertexShader: 'out vec2 u; void main() { u = uv; gl_Position = vec4(position.xy, 0., 1.); }',
    }));
    mesh.frustumCulled = false;
    this.scene.add(mesh);
  }

  paint(renderer: T.WebGLRenderer, target: T.WebGLRenderTarget | null) {
    renderer.setRenderTarget(target);
    renderer.render(this.scene, eye);
  }
}
