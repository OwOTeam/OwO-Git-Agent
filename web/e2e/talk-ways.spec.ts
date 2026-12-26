import { conversations, details, list, LOOKS, rivals, shop } from './atWork';
import { check, colourOf } from './checks';
import { call, expect, open, openView, speak, test } from './world';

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
  const box = (await map.boundingBox())!;
  await page.mouse.move(box.x + box.width - 12, box.y + 12);
  await page.mouse.down();
  await page.mouse.move(box.x + 60, box.y + 12, { steps: 5 });
  await page.mouse.up();
  expect(await map.evaluate((element) => element.scrollLeft)).toBeGreaterThan(50);
  await page.getByRole('button', { name: 'Fit the width' }).click();
  expect(await map.evaluate((element) => element.scrollLeft)).toBe(0);

  await map.getByRole('button', { name: 'Mail service' }).click();
  await expect(details(page, 'Mail service')).toBeVisible();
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
  await expect(page.getByText('Orange means that two get in each other’s way.')).toBeVisible();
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
