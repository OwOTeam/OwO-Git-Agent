import { realpathSync } from 'node:fs';
import { conversations, details, list, LOOKS, rivals, shop, user, uses } from './atWork';
import { check, colourOf, settled } from './checks';
import { says, starts, teller, told } from './workshop';
import { call, expect, open, openView, speak, test, type Repo, type World } from './world';

test('tiles say a little more, and the choice stays', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Tiles' }).click();
  const tile = list(page, 'Claude Code').getByRole('listitem').filter({ hasText: 'Sort the customers' });
  await expect(tile).toContainText('Let the list of customers be sorted by name and by their last order');
  await expect(tile).toContainText('Now: Sort by the last order');
  await page.reload();
  await openView(page, 'Board');
  const name = tile.getByRole('button', { name: 'Sort the customers', exact: true });
  await expect(name).toBeVisible();
  await name.click();
  await expect(details(page, 'Sort the customers')).toBeVisible();
});

test('the map shows who sent out whom', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Map' }).click();
  const map = page.getByRole('region', { name: 'Map' });
  await expect(map).toContainText('shop');
  await expect(map.getByRole('button', { name: 'Print the invoices' })).toBeVisible();
  // Subagents are folded up, one level after the other.
  const first = map.getByRole('listitem').filter({ has: page.getByRole('button', { name: 'Sort the customers' }) }).last();
  await expect(map.getByRole('button', { name: 'Look for lists' })).toHaveCount(0);
  await first.getByRole('button', { name: '1 subagent' }).click();
  await expect(first.getByRole('button', { name: 'Look for lists' })).toBeVisible();
  await first.getByRole('button', { name: '1 subagent' }).click();
  await expect(first.getByRole('button', { name: 'Count them' })).toBeVisible();

  // Smaller, and moved with the mouse.
  await page.getByRole('button', { name: 'Zoom out' }).click();
  await expect(page.getByText('80%')).toBeVisible();
  await page.setViewportSize({ width: 1900, height: 700 });
  await page.getByRole('button', { name: 'Fit the width' }).click();
  await expect(page.getByText('100%')).toBeVisible();
  await page.setViewportSize({ width: 900, height: 700 });
  // It is held where nothing stands. On a box, the words could be chosen instead.
  await map.scrollIntoViewIfNeeded();
  const free = await map.evaluate((element) => {
    const { left, top, width, height } = element.getBoundingClientRect();
    for (let y = 12; y < height; y += 12) {
      for (let x = width - 24; x > 220; x -= 12) {
        const there = document.elementFromPoint(left + x, top + y);
        if (there && element.contains(there) && !there.closest('button, [data-box], .talk-node')) return { x: left + x, y: top + y };
      }
    }
    return null;
  });
  await page.mouse.move(free!.x, free!.y);
  await page.mouse.down();
  await page.mouse.move(free!.x - 200, free!.y, { steps: 5 });
  await page.mouse.up();
  expect(await map.evaluate((element) => element.scrollLeft)).toBeGreaterThan(50);
  await page.getByRole('button', { name: 'Fit the width' }).click();
  expect(await map.evaluate((element) => element.scrollLeft)).toBe(0);

  await map.getByRole('button', { name: 'Mail service' }).click();
  await expect(details(page, 'Mail service')).toBeVisible();
});

/** One that leads and is at work, and more conversations of its own than a window can show. All of them have done their part. */
function team(world: World, repo: Repo, count: number) {
  const talk = teller(world, realpathSync(repo.path));
  const parts = Array.from({ length: count }, (_, at) => ({ id: `part-${at}`, title: `Part ${at + 1}`, prompt: `Part ${at + 1} of the shop: build it, test it, and say what is left to do.` }));
  talk('lead', {
    title: '[WIP-PM] Build the shop',
    is: 'busy',
    lines: [user(50, 'Build the shop'), ...parts.flatMap(({ id, title, prompt }) => starts(49, `s-${id}`, title, prompt)), uses(2, 'l9', 'Read', { file_path: '/x' })],
  });
  const add = ({ id, title, prompt }: (typeof parts)[number], at: number) =>
    talk(id, { title, lines: [user(at, told(prompt)), says(at - 1, `${id}-1`, 'It is done.')] });
  parts.forEach((part) => add(part, 48));
}

test('a narrow tree shows the names and states at the ends at full size on opening', async ({ page, world }) => {
  await conversations(page, world, (repo) => team(world, repo, 4));
  await page.setViewportSize({ width: 860, height: 720 });
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Map' }).click();
  const map = page.getByRole('region', { name: 'Map' });
  const ends = map.locator('[data-box]').filter({ has: page.getByRole('button', { name: /^Part \d+$/ }) });
  await expect(ends).toHaveCount(4);
  await expect(page.locator('.talk-map__scale')).toHaveText('100%');
  await settled(page);
  const cut = await map.evaluate((frame) => {
    const { top, bottom } = frame.getBoundingClientRect();
    const lead = frame.querySelector('[data-box]')!.getBoundingClientRect();
    return [...frame.querySelectorAll('[data-box]')].filter((node) => {
      const box = node.getBoundingClientRect();
      const fits = Math.max(box.bottom, lead.bottom) - box.top + 16 <= Math.min(innerHeight, bottom) - top;
      return fits && box.top < top && box.bottom > top;
    }).map((node) => node.textContent);
  });
  expect(cut).toEqual([]);
  const area = (await map.boundingBox())!;
  for (const end of await ends.all()) {
    await expect(end.locator('.tag, .badge').first()).toBeVisible();
    const box = (await end.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(area.x);
    expect(box.x + box.width).toBeLessThanOrEqual(area.x + area.width);
  }
});

test('the map opens with the one at work that leads, and does not move after that', async ({ page, world, ui }) => {
  const repo = await conversations(page, world, (repo) => team(world, repo, 14));
  const ways = page.getByRole('group', { name: 'How they are shown' });
  await ways.getByRole('button', { name: 'Map' }).click();
  const map = page.getByRole('region', { name: 'Map' });
  const lead = map.locator('.talk-node').filter({ has: page.getByRole('button', { name: 'Build the shop', exact: true }) });
  const top = () => map.evaluate((element) => element.scrollTop);
  const isShown = async () => {
    const [area, box] = [(await map.boundingBox())!, (await lead.boundingBox())!];
    return box.y >= area.y && box.y + box.height <= area.y + area.height && box.x >= area.x && box.x + box.width <= area.x + area.width;
  };
  await expect(lead).toBeAttached();
  expect(await isShown()).toBe(true);
  // It stands beside the middle of its conversations, far below the first one.
  expect(await top()).toBeGreaterThan(100);
  await settled(page);
  await check(page, `${ui}-map-opens`);

  // Whatever happens now, the user looks at something else.
  await map.evaluate((element) => element.scrollTo({ top: 0, behavior: 'instant' }));
  teller(world, realpathSync(repo.path))('new', { title: 'Somebody new', is: 'busy', lines: [user(1, 'Paint the walls'), says(0, 'n1', 'Which colour?')] });
  await expect(map.getByRole('button', { name: 'Somebody new' })).toBeAttached({ timeout: 30_000 });
  expect(await top()).toBe(0);
  await page.getByRole('button', { name: 'Zoom out' }).click();
  await expect(page.getByText('80%')).toBeVisible();
  expect(await top()).toBe(0);

  // Opened again, it begins there again.
  await ways.getByRole('button', { name: 'List' }).click();
  await ways.getByRole('button', { name: 'Map' }).click();
  await expect(lead).toBeAttached();
  expect(await isShown()).toBe(true);
});

test('two that change the same file at the same time are marked, and one in a work tree of its own is not', async ({ page, world }) => {
  await conversations(page, world, (repo) => rivals(world, repo));
  const claude = list(page, 'Claude Code').getByRole('listitem');
  const line = (name: string) => claude.filter({ has: page.getByRole('button', { name, exact: true }) });
  await expect(line('Sort the customers')).toContainText('“Group the customers” is changing sort.ts, too');
  await expect(line('Group the customers')).toContainText('“Sort the customers” is changing sort.ts, too');
  await expect(line('Print the list')).not.toContainText('too');

  await line('Sort the customers').getByRole('button', { name: 'Sort the customers', exact: true }).click();
  const window = details(page, 'Sort the customers');
  await expect(window.getByRole('heading', { name: 'Related conversations 2' })).toBeVisible();
  const related = (name: string) => window.getByRole('listitem').filter({ has: page.getByRole('button', { name, exact: true }) });
  await expect(related('Group the customers')).toContainText('In each other’s way');
  await expect(related('Group the customers')).toContainText('Both changed src/sort.ts');
  await expect(related('Print the list')).toContainText('Both changed src/sort.ts, each in its own working folder. Merging can lead to a conflict.');
  await expect(related('Print the list')).not.toContainText('In each other’s way');
  await related('Print the list').getByRole('button').click();
  await expect(details(page, 'Print the list')).toBeVisible();
});

test('a line in the map says why it is there', async ({ page, world }) => {
  await conversations(page, world, (repo) => rivals(world, repo));
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Map' }).click();
  const map = page.getByRole('region', { name: 'Map' });
  await expect(map).toContainText('“Group the customers” is changing sort.ts, too');
  await expect(page.getByText('Orange: two get in each other’s way.')).toBeVisible();
  // One for each two of the three.
  await expect(map.getByRole('button', { name: /have something in common/ })).toHaveCount(2);
  const clash = map.getByRole('button', { name: /get in each other’s way/ });
  await expect(clash).toHaveCount(1);
  await clash.press('Enter');
  const why = page.getByRole('dialog', { name: 'Why they are related' });
  await expect(why).toContainText('Both changed src/sort.ts');
  await expect(why).toContainText('can overwrite each other');
  await why.getByRole('button', { name: 'Group the customers' }).click();
  await expect(details(page, 'Group the customers')).toBeVisible();
  await expect(why).toBeHidden();
});

test('the map can also be arranged by what they have in common, or freely', async ({ page, world }) => {
  await conversations(page, world, (repo) => rivals(world, repo));
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Map' }).click();
  const map = page.getByRole('region', { name: 'Map' });
  const arrange = page.getByRole('group', { name: 'Arrangement' });
  await arrange.getByRole('button', { name: 'In common' }).click();
  const files = map.getByRole('region', { name: 'Files' }).getByRole('listitem');
  await expect(files).toHaveCount(1);
  await expect(files).toContainText('src/sort.ts');
  await expect(files).toContainText('3 conversations');
  await expect(files).toContainText('In each other’s way');
  // Two that share nothing are only counted.
  await expect(map).toContainText('2 more conversations share nothing with another one');
  await expect(map.getByRole('button', { name: 'Mail service' })).toHaveCount(0);

  await arrange.getByRole('button', { name: 'Network' }).click();
  await expect(map.locator('[data-box]')).toHaveCount(5);
  await expect(map.getByRole('button', { name: /have something in common/ })).toHaveCount(2);
  // Five of them need no scrolling to be found.
  await page.setViewportSize({ width: 1360, height: 900 });
  for (const box of await map.locator('[data-box]').all()) await expect(box).toBeInViewport({ ratio: 0.5 });
  const before = await map.locator('[data-box]').evaluateAll((boxes) => boxes.map((box) => box.parentElement!.style.left));
  // The choice stays, and so does the picture.
  await page.reload();
  await openView(page, 'Board');
  await expect(map.locator('[data-box]')).toHaveCount(5);
  expect(await map.locator('[data-box]').evaluateAll((boxes) => boxes.map((box) => box.parentElement!.style.left))).toEqual(before);
  await map.getByRole('button', { name: 'Mail service' }).click();
  await expect(details(page, 'Mail service')).toBeVisible();
});

test('before one in the morning there are minute marks, and All opens on the last activity', async ({ page, world }) => {
  await conversations(page, world);
  const midnight = await page.evaluate(() => new Date(2026, 11, 28).getTime());
  const now = midnight + 26 * 60_000;
  await page.clock.setFixedTime(now);
  const span = (day: number) => ({
    from: new Date(midnight + day * 86_400_000 + 5 * 60_000).toISOString(),
    to: new Date(midnight + day * 86_400_000 + 12 * 60_000).toISOString(),
  });
  await page.route('**/board/timeline?*', (route) => {
    const all = new URL(route.request().url()).searchParams.get('lately') === 'all';
    const busy = all ? [span(-30), span(0)] : [span(0)];
    return route.fulfill({ json: { rows: [{ id: 'a', title: 'Print', agent: 'claude', going: false, clashes: [], busy }] } });
  });
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Timeline' }).click();
  const times = page.getByRole('region', { name: 'Timeline' });
  await expect(times.locator('.timeline__ticks')).toContainText('00:05');
  await expect(times.locator('.timeline__ticks')).toContainText('00:26');
  await expect(times.locator('.timeline__who')).toContainText('00:12');
  // Nobody worked here for the next ten days. The last bar must still be in sight.
  await page.clock.setFixedTime(now + 10 * 86_400_000);
  await page.getByRole('group', { name: 'Period' }).getByRole('button', { name: 'All' }).click();
  const bars = times.locator('.timeline__busy');
  await expect(bars).toHaveCount(2);
  await settled(page);
  const last = (await bars.last().boundingBox())!;
  const who = (await times.locator('.timeline__who').boundingBox())!;
  const area = (await times.boundingBox())!;
  expect(last.x).toBeGreaterThan(who.x + who.width);
  expect(last.x + last.width).toBeLessThan(area.x + area.width);
  const edge = await times.locator('.timeline__ticks').evaluate((ticks) => {
    const text = document.createRange();
    text.selectNodeContents(ticks.lastElementChild!);
    return text.getBoundingClientRect().right - ticks.getBoundingClientRect().right;
  });
  expect(edge).toBeLessThanOrEqual(0);
});

test('the timeline shows who was at work when, and who was in the way', async ({ page, world }) => {
  await conversations(page, world, (repo) => rivals(world, repo));
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Timeline' }).click();
  const range = page.getByRole('group', { name: 'Period' });
  await range.getByRole('button', { name: 'Last 7 days' }).click();
  const times = page.getByRole('region', { name: 'Timeline' });
  const row = (name: string) => times.getByRole('listitem').filter({ has: page.getByRole('button', { name, exact: true }) });
  await expect(times.getByRole('listitem')).toHaveCount(5);
  await expect(row('Sort the customers')).toContainText(/At work for \d+ min/);
  await expect(row('Sort the customers')).toContainText('In the way of “Group the customers” for');
  await expect(row('Group the customers')).toContainText('In the way of “Sort the customers” for');
  await expect(row('Print the list')).toContainText('At work for');
  await expect(row('Print the list')).not.toContainText('In the way');
  // Both are at work, which is blue, but the part in which they clash stands out.
  for (const name of ['Sort the customers', 'Group the customers']) {
    expect(await colourOf(row(name).locator('.timeline__busy--clash').first())).toBe('orange');
  }
  // The picture says the same in words.
  await expect(row('Sort the customers').getByRole('img')).toHaveAttribute('aria-label', /\d:\d\d/);

  // The one from long ago is only read on demand.
  await range.getByRole('button', { name: 'All' }).click();
  await expect(times.getByRole('listitem')).toHaveCount(6);
  await row('First steps').getByRole('button').click();
  await expect(details(page, 'First steps')).toBeVisible();
});

for (const { language, scheme, width } of LOOKS) {
  test(`every way to show conversations looks right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    test.slow();
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    rivals(world, repo);
    await open(page, world, [repo]);
    const { projects } = await call(page, 'GET', '/projects');
    await call(page, 'POST', `/projects/${projects[0].id}/board/scan`, {});
    await page.evaluate((project) => localStorage.setItem(`owo-board-part:${project}`, 'talks'), projects[0].id);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, language === 'zh-CN' ? '看板' : 'Board');
    await expect(page.locator('.actor')).toHaveCount(5);
    const name = `${ui}-ways-${language}-${scheme}-${width}`;
    await check(page, `${name}-list`);
    const ways = page.locator('.actors__ways').getByRole('button');
    await ways.nth(1).click();
    await expect(page.locator('.actor-tiles')).toHaveCount(2);
    await check(page, `${name}-tiles`);
    await ways.nth(2).click();
    await page.locator('.talk-node__more').first().click();
    await expect(page.locator('.map-ties button')).toHaveCount(3);
    await check(page, `${name}-map`);
    const arrange = page.locator('.talk-map__bar').getByRole('group').first().getByRole('button');
    await arrange.nth(1).click();
    // The file, and the branch of the two that are in the same folder.
    await expect(page.locator('.shared-thing')).toHaveCount(2);
    await check(page, `${name}-shared`);
    await arrange.nth(2).click();
    await expect(page.locator('.talk-free > li')).toHaveCount(5);
    await check(page, `${name}-free`);
    await ways.nth(3).click();
    for (const [at, range] of ['today', 'week', 'all'].entries()) {
      await page.locator('.timeline').getByRole('group').getByRole('button').nth(at).click();
      // Shortly after midnight, nobody has been at work today.
      if (range !== 'today') await expect(page.locator('.timeline__row').first()).toBeVisible();
      await check(page, `${name}-${range}`);
    }
    await ways.nth(2).click();
    await arrange.nth(0).click();
    await page.locator('.map-ties button').first().click();
    await check(page, `${name}-why`);
  });
}
