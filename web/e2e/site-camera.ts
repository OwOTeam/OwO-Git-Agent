import type { Locator, Page } from '@playwright/test';
import { setTimeout as pace } from 'node:timers/promises';
import { settled } from './checks';
import { expect } from './world';
import { encodeWebm, encodeWebp, FPS, SIZE } from './site-webm';

const START = { x: 1040, y: 765 };
const POINTER_ID = 'site-film-pointer';

interface Point {
  x: number;
  y: number;
}

/** Outside React and above native dialogs. Ignore input so the application handles the real mouse. */
async function installPointer(page: Page) {
  await page.evaluate(({ x, y, id }) => {
    const canvas = document.createElement('canvas');
    canvas.id = id;
    canvas.setAttribute('popover', 'manual');
    canvas.setAttribute('aria-hidden', 'true');
    Object.assign(canvas.style, {
      position: 'fixed', inset: '0', margin: '0', padding: '0', border: '0',
      background: 'transparent', pointerEvents: 'none', width: '100%', height: '100%',
    });
    canvas.width = window.innerWidth;
    canvas.height = window.innerHeight;
    const pen = canvas.getContext('2d')!;
    const arrow = new Path2D('M0 0 L2 22 L7 16 L12 23 L16 20 L11 13 L19 12 Z');
    let current = { x, y };
    const presses: { x: number; y: number; at: number }[] = [];
    let next = 0;
    const draw = (time: number) => {
      pen.clearRect(0, 0, canvas.width, canvas.height);
      while (presses[0] && time - presses[0].at > 370) presses.shift();
      if (!presses.length) delete canvas.dataset.pulsing;
      for (const press of presses) {
        const part = Math.max(0, (time - press.at) / 370);
        pen.strokeStyle = `rgba(30, 110, 244, ${1 - part})`;
        pen.lineWidth = 2.5;
        pen.beginPath();
        pen.arc(press.x, press.y, 5 + 24 * part, 0, Math.PI * 2);
        pen.stroke();
      }
      pen.save();
      pen.translate(current.x, current.y);
      pen.fillStyle = '#172033';
      pen.strokeStyle = '#fff';
      pen.lineWidth = 1.8;
      pen.lineJoin = 'round';
      pen.fill(arrow);
      pen.stroke(arrow);
      pen.restore();
      next = presses.length ? requestAnimationFrame(draw) : 0;
    };
    const move = (event: Event) => {
      if (!(event instanceof MouseEvent)) return;
      current = { x: event.clientX, y: event.clientY };
      if (event.type === 'pointerdown') {
        canvas.dataset.pulsing = 'true';
        presses.push({ ...current, at: performance.now() });
      }
      if (!next) next = requestAnimationFrame(draw);
    };
    for (const event of ['pointermove', 'pointerdown', 'dragover']) {
      document.addEventListener(event, move, { capture: true });
    }
    const raise = () => {
      // Chrome's modal top layer is ordered by opening time, above any z-index.
      // Moving the popover inside the dialog keeps it outside the inert background.
      if (canvas.matches(':popover-open')) canvas.hidePopover();
      const last = [...document.querySelectorAll<HTMLDialogElement>('dialog:modal')].at(-1);
      (last ?? document.body).append(canvas);
      canvas.showPopover();
    };
    const watch = new MutationObserver(() => {
      const last = [...document.querySelectorAll<HTMLDialogElement>('dialog:modal')].at(-1);
      if (canvas.parentElement !== (last ?? document.body)) raise();
    });
    watch.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['open'] });
    raise();
    draw(performance.now());
  }, { ...START, id: POINTER_ID });
}

const stepsFor = (ms: number) => Math.round(ms * FPS / 1_000);

export const png = async (page: Page) =>
  `data:image/png;base64,${(await page.screenshot({ scale: 'css' })).toString('base64')}`;

export class Camera {
  private cursor = START;

  constructor(
    private readonly page: Page,
    readonly act: (ms: number, action: () => Promise<void>) => Promise<void>,
    readonly hold: (ms: number) => void,
  ) {}

  async move(to: Point, duration = 520) {
    const from = this.cursor;
    const steps = stepsFor(duration);
    const start = performance.now();
    for (let at = 1; at <= steps; at++) {
      const left = start + at * duration / steps - performance.now();
      if (left > 0) await pace(left); // Pace the gesture, independent of application readiness.
      const factor = (1 - Math.cos(Math.PI * at / steps)) / 2;
      await this.page.mouse.move(from.x + (to.x - from.x) * factor, from.y + (to.y - from.y) * factor);
    }
    this.cursor = to;
  }

  async click(control: Locator) {
    await control.click({ trial: true });
    await this.move(await this.point(control));
    await this.page.mouse.down();
    await this.page.mouse.up();
  }

  async type(text: string) {
    for (const letter of text) {
      // insertText behaves like committed IME text for Chinese without depending on an OS layout.
      await this.page.keyboard.insertText(letter);
      await pace(62);
    }
  }

  async drag(card: Locator, lane: Locator) {
    await card.scrollIntoViewIfNeeded();
    await this.move(await this.point(card));
    await this.page.mouse.down();
    try {
      await this.move(await this.point(lane, 0.24), 920);
      // Chromium needs another move over the drop target to issue dragover.
      await this.page.mouse.move(this.cursor.x, this.cursor.y);
    } finally {
      await this.page.mouse.up();
    }
  }

  private async point(locator: Locator, vertical = 0.5) {
    const box = await locator.boundingBox();
    if (!box) throw new Error(`The camera cannot reach ${locator}`);
    const viewport = this.page.viewportSize()!;
    const top = Math.max(0, box.y);
    const bottom = Math.min(viewport.height, box.y + box.height);
    return { x: box.x + box.width / 2, y: top + (bottom - top) * vertical };
  }
}

/** Record each action separately on one fixed timeline. Static holds need only one screenshot. */
export async function film(page: Page, story: (camera: Camera) => Promise<void>) {
  await page.mouse.move(START.x, START.y);
  await installPointer(page);
  await settled(page);
  let frame = await png(page);
  const timeline: string[] = [];
  let take: { at: number; image: string }[] | undefined;
  const cdp = await page.context().newCDPSession(page);
  cdp.on('Page.screencastFrame', ({ data, sessionId }) => {
    take?.push({ at: performance.now(), image: `data:image/jpeg;base64,${data}` });
    void cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => undefined);
  });

  const hold = (ms: number) => {
    for (let at = 0; at < stepsFor(ms); at++) timeline.push(frame);
  };
  const act = async (ms: number, action: () => Promise<void>) => {
    const start = performance.now();
    const seen = [{ at: start, image: frame }];
    take = seen;
    await action();
    await settled(page);
    await expect(page.locator(`#${POINTER_ID}`)).not.toHaveAttribute('data-pulsing', 'true');
    frame = await png(page);
    take = undefined;
    if (seen.length === 1) throw new Error('Chromium returned no screencast frames during the action');
    const end = performance.now();
    // Normalize slow API responses into the shot's allotted time without omitting its final state.
    let index = 0;
    const steps = stepsFor(ms);
    for (let at = 0; at < steps - 1; at++) {
      const time = start + at * (end - start) / (steps - 1);
      while (index + 1 < seen.length && seen[index + 1]!.at <= time) index++;
      timeline.push(seen[index]!.image);
    }
    timeline.push(frame);
  };

  try {
    await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 93, maxWidth: SIZE.width, maxHeight: SIZE.height, everyNthFrame: 1 });
    await story(new Camera(page, act, hold));
  } finally {
    await cdp.send('Page.stopScreencast').catch(() => undefined);
    await cdp.detach().catch(() => undefined);
  }
  return { video: await encodeWebm(page, timeline), cover: await encodeWebp(page, frame) };
}
