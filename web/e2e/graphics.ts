import type { Page } from '@playwright/test';

/** What was drawn since the page was loaded. */
export interface Drawn {
  pictures: number;
  /** Of the last picture. */
  calls: number;
  triangles: number;
}

interface Watched extends Window {
  drawn: Drawn;
  contexts: WeakRef<WebGL2RenderingContext>[];
  /** Milliseconds that every picture takes longer. */
  slower: number;
}

/** The browser may draw in 3D with the processor. The program itself never wants that. */
export const SOFTWARE = { args: ['--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] };

/**
 * The browser of the tests has no graphics card. This makes it say that it has
 * one, and counts what is drawn. It is done from outside, by the browser: in
 * the program there is no switch for it that a page or a repository could use.
 */
export const lendGraphics = (page: Page) =>
  page.addInitScript(() => {
    const own = window as unknown as Watched;
    own.drawn = { pictures: 0, calls: 0, triangles: 0 };
    own.contexts = [];
    own.slower = 0;
    const known = new WeakSet<object>();
    const original = HTMLCanvasElement.prototype.getContext as (this: HTMLCanvasElement, kind: string, wish?: object) => RenderingContext | null;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, kind: string, wish?: object) {
      if (kind !== 'webgl2') return original.call(this, kind, wish);
      const gl = original.call(this, kind, { ...wish, failIfMajorPerformanceCaveat: false }) as WebGL2RenderingContext | null;
      if (!gl || known.has(gl)) return gl;
      known.add(gl);
      own.contexts.push(new WeakRef(gl));
      const NAME = 0x9246;
      const ask = gl.getParameter.bind(gl);
      gl.getParameter = (name: number) => (name === NAME ? 'A graphics card for tests' : ask(name));
      let isShadow = false;
      const bind = gl.bindFramebuffer.bind(gl);
      gl.bindFramebuffer = (target, buffer) => {
        isShadow = buffer !== null;
        bind(target, buffer);
      };
      const clear = gl.clear.bind(gl);
      let calls = 0;
      let triangles = 0;
      gl.clear = (mask) => {
        if (!isShadow) {
          own.drawn.pictures++;
          calls = triangles = 0;
          for (const until = performance.now() + own.slower; performance.now() < until; );
        }
        clear(mask);
      };
      const count = (corners: number, times: number) => {
        if (isShadow) return;
        calls++;
        triangles += (corners / 3) * times;
        Object.assign(own.drawn, { calls, triangles });
      };
      const [all, some, allOften, someOften] = [gl.drawArrays.bind(gl), gl.drawElements.bind(gl), gl.drawArraysInstanced.bind(gl), gl.drawElementsInstanced.bind(gl)];
      gl.drawArrays = (mode, first, corners) => (count(corners, 1), all(mode, first, corners));
      gl.drawElements = (mode, corners, type, offset) => (count(corners, 1), some(mode, corners, type, offset));
      gl.drawArraysInstanced = (mode, first, corners, times) => (count(corners, times), allOften(mode, first, corners, times));
      gl.drawElementsInstanced = (mode, corners, type, offset, times) => (count(corners, times), someOften(mode, corners, type, offset, times));
      return gl;
    } as typeof HTMLCanvasElement.prototype.getContext;
  });

export const drawn = (page: Page): Promise<Drawn> => page.evaluate(() => ({ ...(window as unknown as Watched).drawn }));

/** Contexts that hold memory of the graphics card. A browser allows only a few. */
export const contexts = (page: Page): Promise<number> =>
  page.evaluate(() => (window as unknown as Watched).contexts.filter((one) => one.deref()?.isContextLost() === false).length);

export const makeSlower = (page: Page, milliseconds: number) =>
  page.evaluate((more) => {
    (window as unknown as Watched).slower = more;
  }, milliseconds);

/** Waits until no picture was drawn for a while. */
export async function still(page: Page) {
  for (let last = -1; ; ) {
    const { pictures } = await drawn(page);
    if (pictures > 0 && pictures === last) return;
    last = pictures;
    await page.waitForTimeout(400);
  }
}
