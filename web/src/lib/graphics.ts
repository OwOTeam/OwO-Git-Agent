import { isSoftware } from './solid';

/** Without a graphics card, the processor would draw, and everything else would become slow. */
function findGraphics(): boolean {
  const gl = document.createElement('canvas').getContext('webgl2', { failIfMajorPerformanceCaveat: true });
  if (!gl) return false;
  const named = gl.getExtension('WEBGL_debug_renderer_info');
  const renderer = String(gl.getParameter(named ? named.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
  // A browser allows only a few of them at a time.
  gl.getExtension('WEBGL_lose_context')?.loseContext();
  return !isSoftware(renderer);
}

let known: boolean | null = null;
/** It stays the same for as long as the page is open. */
export const hasGraphics = () => (known ??= findGraphics());
