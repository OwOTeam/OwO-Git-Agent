import type { Locator, Page } from '@playwright/test';
import { settled } from './checks';
import { call } from './world';

/** Where something was in one picture that the browser drew. */
export interface Shot {
  top: number;
  bottom: number;
  height: number;
  opacity: number;
}

/**
 * Everything that was watched, by name. In a picture in which something was not
 * there, it is null. `moving` is how much of the whole page was on its way.
 */
export type Film<Name extends string> = Record<Name, (Shot | null)[]> & { at: number[]; moving: string[][] };

interface Camera {
  on: boolean;
  /** In steps: how many times something was moved, and for how many pictures nothing new has begun. */
  steps: number;
  quiet: number;
  frames: { at: number; moving: string[]; shots: Record<string, Shot | null> }[];
}

/**
 * Looks at some parts in every picture, from just before `act` until everything
 * stands still. The parts are CSS selectors, because a row can become another
 * element while it moves from one list to the next.
 */
export async function film<Name extends string>(page: Page, parts: Record<Name, string>, act: () => Promise<unknown>, inSteps = false): Promise<Film<Name>> {
  await settled(page);
  await page.evaluate(({ parts, inSteps }) => {
    const camera: Camera = { on: true, steps: 0, quiet: 0, frames: [] };
    (window as unknown as { camera: Camera }).camera = camera;
    const shoot = (selector: string): Shot | null => {
      const element = document.querySelector(selector);
      if (!element) return null;
      const { top, bottom, height } = element.getBoundingClientRect();
      return { top, bottom, height, opacity: Number(getComputedStyle(element).opacity) };
    };
    // The signs for "busy" turn for ever, and a lamp has the beat of the page.
    const onTheWay = () =>
      document.getAnimations().filter(({ effect }) => {
        if (!(effect instanceof KeyframeEffect) || effect.getComputedTiming().iterations === Infinity) return false;
        return effect.target && !effect.target.closest('.lamp-dots');
      });
    const moving = () =>
      onTheWay().map(({ effect }) => {
        const { target, pseudoElement } = effect as KeyframeEffect;
        return `${target!.tagName}.${target!.getAttribute('class')}${pseudoElement ?? ''}`;
      });
    const picture = () => {
      const shots = Object.fromEntries(Object.entries<string>(parts).map(([name, selector]) => [name, shoot(selector)]));
      camera.frames.push({ at: performance.now(), moving: moving(), shots });
    };
    const held = new Set<Animation>();
    const take = () => {
      if (!camera.on) return;
      if (inSteps) {
        const fresh = onTheWay().filter((one) => one.playState === 'running' && !held.has(one));
        for (const one of fresh) {
          one.pause();
          held.add(one);
        }
        camera.quiet = fresh.length ? 0 : camera.quiet + 1;
        // Everything that belongs together has begun.
        if (held.size && camera.quiet > 2) {
          for (const part of [0, 0.2, 0.4, 0.6, 0.8]) {
            for (const one of held) one.currentTime = Number(one.effect!.getComputedTiming().endTime) * part;
            picture();
          }
          for (const one of held) one.finish();
          held.clear();
          camera.steps++;
          camera.quiet = 0;
        }
      }
      if (!held.size) picture();
      requestAnimationFrame(take);
    };
    take();
  }, { parts: parts as Record<string, string>, inSteps });
  await act();
  if (inSteps) {
    // Nothing at all moves: then the film shows a jump, and the test says so.
    const isOver = () => {
      const { camera } = window as unknown as { camera: Camera };
      return camera.steps > 0 && camera.quiet > 5;
    };
    await page.waitForFunction(isOver, undefined, { timeout: 5_000 }).catch(() => undefined);
  }
  await settled(page);
  const frames = await page.evaluate(() => {
    const { camera } = window as unknown as { camera: Camera };
    camera.on = false;
    return camera.frames;
  });
  const names = Object.keys(parts) as Name[];
  const all = Object.fromEntries(names.map((name) => [name, frames.map(({ shots }) => shots[name] ?? null)]));
  return { ...all, at: frames.map(({ at }) => at), moving: frames.map(({ moving }) => moving) } as Film<Name>;
}

/**
 * The same, but nothing depends on how many pictures the computer draws: what
 * moves is held at its beginning and pushed on step by step. For everything
 * that has to be seen on its way.
 */
export const stepped = <Name extends string>(page: Page, parts: Record<Name, string>, act: () => Promise<unknown>) => film(page, parts, act, true);

/** So that a locator can be watched: the page gives it a name of its own. */
export async function named(part: Locator, name: string): Promise<string> {
  await part.evaluate((element, name) => element.setAttribute('data-film', name), name);
  return `[data-film="${name}"]`;
}

const valuesOf = (shots: (Shot | null)[], of: keyof Shot) => shots.flatMap((shot) => (shot ? [shot[of]] : []));

export const firstOf = (shots: (Shot | null)[], of: keyof Shot) => valuesOf(shots, of)[0]!;
export const lastOf = (shots: (Shot | null)[], of: keyof Shot) => valuesOf(shots, of).at(-1)!;

/** How many different values there were on the way. A jump has none, however slow the computer is. */
export function between(shots: (Shot | null)[], of: 'top' | 'height'): number {
  const values = valuesOf(shots, of);
  const [from, to] = [values[0]!, values.at(-1)!];
  // Half a pixel is no way.
  const [low, high] = [Math.min(from, to) + 0.5, Math.max(from, to) - 0.5];
  return new Set(values.filter((value) => value > low && value < high)).size;
}

/** How many different values there were between not to be seen and fully there. */
export const faded = (shots: (Shot | null)[]) => new Set(valuesOf(shots, 'opacity').filter((value) => value > 0.01 && value < 0.99)).size;

/** Long enough that also a busy computer draws some pictures on the way. */
export const slowDown = (page: Page, ms = 600) =>
  page.evaluate((ms) => {
    for (const name of ['--p-unfold', '--p-glide', '--p-time']) document.documentElement.style.setProperty(name, `${ms}ms`);
  }, ms);

/** Stops everything that moves in the middle of its way, so that it can be looked at and used. */
export const halfway = (page: Page) =>
  page.evaluate(() => {
    for (const animation of document.getAnimations()) {
      const { duration, iterations } = animation.effect!.getComputedTiming();
      if (iterations === Infinity || animation.playState !== 'running') continue;
      animation.pause();
      animation.currentTime = Number(duration) / 2;
    }
  });

export const goOn = (page: Page) =>
  page.evaluate(() => {
    for (const animation of document.getAnimations()) if (animation.playState === 'paused') animation.play();
  });

/** How many things fade in at this moment. */
export const fading = (page: Page) =>
  page.evaluate(
    () =>
      document.getAnimations().filter(({ effect }) => {
        if (!(effect instanceof KeyframeEffect) || effect.getComputedTiming().iterations === Infinity) return false;
        const frames = effect.getKeyframes();
        return !(effect.target as Element | null)?.closest('.lamp-dots') && frames.length === 2 && frames[0]!.opacity === '0' && frames[1]!.opacity === '1';
      }).length,
  );

/** The setting of the program, not the one of the system. */
export async function withoutMotion(page: Page) {
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), motion: 'off' });
  await page.reload();
}
