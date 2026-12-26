import { cpSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { parts } from './atWork';
import { idOf, lamp, LATER, lit, opener, pretend, row, side, SOON, started, works } from './lamps';
import { call, expect, open, openView, test } from './world';
import { desk } from './workshop';

const heading = (page: Page) => page.getByRole('heading', { level: 1 });

test('only the beginning, each question and the end are read out', async ({ page, world }) => {
  await open(page, world, [started(world, 'shop')]);
  const service = await pretend(page);
  const shop = await idOf(page, 'shop');
  const news = page.locator('[data-lamp-news]');
  // What is new in the page is read out, and the same words are new if they come in again.
  await news.evaluate((element) => {
    const said: (string | null)[] = [];
    Object.assign(window, { said });
    new MutationObserver((changes) => said.push(...changes.flatMap(({ addedNodes }) => [...addedNodes].map((node) => node.textContent)))).observe(element, { childList: true, subtree: true });
  });
  await service.say([lit(shop, 'works')]);
  await expect(news).toHaveText('shop: an agent has begun to work');
  const name = await lamp(page, 'shop').getAttribute('aria-label');
  await service.say([lit(shop, 'works', { doing: { kind: 'reads' }, others: 3 })]);
  await expect(lamp(page, 'shop')).toHaveAttribute('title', /Reading files/);
  await expect(lamp(page, 'shop')).toHaveAttribute('aria-label', name!);
  const waits = lit(shop, 'waits', { doing: { kind: 'wants_permission' } });
  await service.say([waits]);
  await expect(news).toHaveText('shop: an agent waits for you');
  await service.say([lit(shop, 'works')]);
  await expect(lamp(page, 'shop')).toHaveAttribute('title', /Running tests/);
  await service.say([waits]);
  await expect(lamp(page, 'shop')).toHaveAttribute('title', /permission/);
  await service.say([lit(shop, 'works')]);
  // Between two turns it is quiet for a moment, and the lamp stays on.
  await service.say([]);
  await expect(lamp(page, 'shop')).toHaveAttribute('title', 'Claude Code has just stopped');
  await expect(lamp(page, 'shop')).toHaveCount(0, LATER);
  await expect(news).toHaveText('shop: nobody works any more');
  expect(await page.evaluate(() => (window as unknown as { said: string[] }).said)).toEqual([
    'shop: an agent has begun to work',
    'shop: an agent waits for you',
    'shop: an agent waits for you',
    'shop: nobody works any more',
  ]);
});

test('an agent that is quiet has only one time', async ({ page, world }) => {
  await open(page, world, [started(world, 'shop')]);
  const service = await pretend(page);
  const now = Math.floor(Date.now() / 1000);
  await service.say([lit(await idOf(page, 'shop'), 'works', { since: now - 25 * 60, doing: { kind: 'silent', since: now - 8 * 60 } })]);
  await expect(lamp(page, 'shop')).toHaveAttribute('title', 'Claude Code: Quiet for 8 min, perhaps waiting for your permission');
});

test('a lamp that goes out leaves the focus in its row', async ({ page, world }) => {
  await open(page, world, [started(world, 'shop'), started(world, 'site')]);
  const service = await pretend(page);
  const [shop, site] = [await idOf(page, 'shop'), await idOf(page, 'site')];
  await service.say([lit(shop, 'waits'), lit(site, 'waits')]);
  await lamp(page, 'site').focus();
  await service.say([lit(site, 'waits')]);
  await expect(lamp(page, 'shop')).toHaveCount(0);
  await expect(lamp(page, 'site')).toBeFocused();
  await service.say([]);
  await expect(lamp(page, 'site')).toHaveCount(0);
  await expect(row(page, 'site').getByRole('button').first()).toBeFocused();
});

test('the lamps go out when a request gets no answer at all', async ({ page, world }) => {
  // The time limit of a request runs by the real clock.
  test.slow();
  await open(page, world, [started(world, 'shop')]);
  const service = await pretend(page);
  await service.say([lit(await idOf(page, 'shop'), 'works')]);
  await expect(lamp(page, 'shop')).toBeVisible();
  await page.route('**/api/v1/agents/lamps', () => {});
  await expect(lamp(page, 'shop')).toHaveCount(0, { timeout: 45_000 });
});

test('a conversation that covers the desks makes way for them', async ({ page, world, ui }) => {
  test.skip(ui === 'classic', 'There, a part of the desks stays in sight beside it.');
  const shop = started(world, 'shop');
  works(world, shop);
  await open(page, world, [shop]);
  // Only one of them fits, and the list of projects slides over it.
  await page.setViewportSize({ width: 1000, height: 860 });
  const toDesks = async () => {
    await opener(page, ui).click();
    await lamp(page, 'shop').click(SOON);
    await expect(desk(page, 'Repair the sorting')).toBeVisible();
  };
  await toDesks();
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(desk(page, 'Repair the sorting')).toBeHidden();
  await toDesks();
});

test('a click whose desks never came does not count for the next visit', async ({ page, world }) => {
  const [site, shop] = [started(world, 'site'), started(world, 'shop')];
  works(world, shop);
  await open(page, world, [site, shop]);
  const choose = async (name: string) => {
    await row(page, name).getByRole('button').first().click();
    await expect(heading(page)).toHaveText(name);
  };
  await choose('site');
  await expect(lamp(page, 'shop')).toBeVisible(SOON);
  // The project does not get beyond its name, and the user goes elsewhere.
  const status = `**/api/v1/projects/${await idOf(page, 'shop')}/status`;
  await page.route(status, () => {});
  await lamp(page, 'shop').click();
  await expect(heading(page)).toHaveText('shop');
  await choose('site');
  await page.unroute(status);
  await choose('shop');
  await expect(page.getByRole('tab', { name: /^Changes/ })).toHaveAttribute('aria-selected', 'true');
  await openView(page, 'Board');
  await expect(parts(page)).toBeVisible();
  await expect(desk(page, 'Repair the sorting')).toHaveCount(0);
});

test('200 projects are not drawn again for the step of one agent, and scroll as without lamps', async ({ page, world }, info) => {
  test.slow();
  const first = started(world, 'project-000');
  const paths = Array.from({ length: 199 }, (_, at) => join(world.projects, `project-${String(at + 1).padStart(3, '0')}`));
  for (const path of paths) cpSync(first.path, path, { recursive: true });
  await open(page, world, [first]);
  await call(page, 'POST', '/projects', { paths });
  const { projects } = await call(page, 'GET', '/projects');
  // Whenever a row is drawn, the name of its project is put into the label of its last button. What React
  // draws without any change cannot be seen in the page itself, but this can.
  await page.addInitScript(() => {
    const drawn = new Set<string>();
    Object.assign(window, { drawn });
    const { replace } = String.prototype;
    String.prototype.replace = function (this: string, ...values: unknown[]) {
      const text = (replace as (...values: unknown[]) => string).apply(this, values);
      if (text.startsWith('Settings for project-')) drawn.add(text);
      return text;
    } as typeof replace;
  });
  // The lists of the program come with clocks of their own and draw the rows, too. So each is answered only once.
  const answered = new Set<string>();
  await page.route(/\/api\/v1\/(?!agents\/lamps)/, async (route) => {
    const request = `${route.request().method()} ${route.request().url()}`;
    if (answered.has(request)) return;
    answered.add(request);
    await route.continue();
  });
  const lists = ['summaries', 'standings'].map((name) => page.waitForResponse(`**/projects/${name}`));
  const service = await pretend(page);
  await page.reload();
  for (const list of await Promise.all(lists)) await list.finished();

  // Ten of them, from the first to the last, so that some are in sight wherever the list is.
  const busy: string[] = projects.filter((_: unknown, at: number) => at % 20 === 0).map(({ id }: { id: string }) => id);
  // Less than two minutes, so that no time changes meanwhile.
  const since = Math.floor(Date.now() / 1000);
  await service.say(busy.map((id) => lit(id, 'works', { since })));
  await expect(side(page).locator('.lamp')).toHaveCount(10);
  await expect(side(page).locator('li.proj, li.row')).toHaveCount(200);
  /** The rows that were drawn since the last time. */
  const drawn = () =>
    page.evaluate(() => {
      const { drawn } = window as unknown as { drawn: Set<string> };
      const rows = [...drawn];
      drawn.clear();
      return rows.length;
    });
  expect(await drawn()).toBe(200);
  await expect.poll(drawn, { intervals: [1_000] }).toBe(0);
  for (const kind of ['reads', 'thinks', 'plans'] as const) await service.say(busy.map((id, at) => lit(id, 'works', at ? { since } : { since, doing: { kind } })));
  await expect(lamp(page, projects[0].name)).toHaveAttribute('title', /Making a list of steps/);
  expect(await drawn()).toBe(0);

  // How long a picture takes depends on the computer and on what else it does. So the same list is scrolled without,
  // with and again without lamps. What another program costs passes; what the lamps cost stays, however often one looks.
  const scroll = () =>
    page.locator('[data-tour=projects]').evaluate(async (element) => {
      const pictures = 60;
      const start = await new Promise(requestAnimationFrame);
      let now = start;
      for (let at = 1; at <= pictures; at++) {
        element.scrollTop = (element.scrollHeight - element.clientHeight) * (at / pictures);
        now = await new Promise(requestAnimationFrame);
      }
      return (now - start) / pictures;
    });
  const show = async (light: 'works' | 'limit', count: number) => {
    await service.say(busy.map((id) => lit(id, light)));
    // Whoever has no quota does not work, so nothing stays on for a moment.
    if (!count) await service.say([]);
    await expect(side(page).locator('.lamp')).toHaveCount(count);
    return scroll();
  };
  await expect(async () => {
    const [before, shining, after] = [await show('limit', 0), await show('works', busy.length), await show('limit', 0)];
    const description = `a picture takes ${shining.toFixed(1)} ms with lamps, ${before.toFixed(1)} and ${after.toFixed(1)} ms without`;
    info.annotations.push({ type: 'scrolling 200 projects', description });
    expect(shining, description).toBeLessThan(Math.max(before, after) * 1.5);
  }).toPass({ timeout: 120_000 });
});
