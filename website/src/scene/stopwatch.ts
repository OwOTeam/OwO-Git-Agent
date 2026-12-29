/** The extension that lets the graphics card say how long it worked. Not every browser has it. */
interface Timer { TIME_ELAPSED_EXT: number; GPU_DISJOINT_EXT: number }

/**
 * How long the graphics card needs for one picture. The time between two pictures would say something else:
 * on a computer that is busy with other work they come late, although the card is bored.
 */
export class Stopwatch {
  private readonly timer: Timer | null;
  private readonly open: WebGLQuery[] = [];
  private current: WebGLQuery | null = null;

  constructor(private readonly gl: WebGL2RenderingContext) { this.timer = gl.getExtension('EXT_disjoint_timer_query_webgl2') as Timer | null; }

  get works() { return this.timer !== null; }

  start() {
    if (!this.timer || this.open.length > 3) return;
    this.current = this.gl.createQuery();
    if (this.current) this.gl.beginQuery(this.timer.TIME_ELAPSED_EXT, this.current);
  }

  /** Ends this measurement, and gives the milliseconds of an earlier one as soon as they are known. */
  stop(): number | undefined {
    const { gl, timer } = this;
    if (!timer) return undefined;
    if (this.current) { gl.endQuery(timer.TIME_ELAPSED_EXT); this.open.push(this.current); this.current = null; }
    const first = this.open[0];
    if (!first || !gl.getQueryParameter(first, gl.QUERY_RESULT_AVAILABLE)) return undefined;
    this.open.shift();
    const isValid = !gl.getParameter(timer.GPU_DISJOINT_EXT), ms = gl.getQueryParameter(first, gl.QUERY_RESULT) / 1e6;
    gl.deleteQuery(first);
    return isValid ? ms : undefined;
  }
}
