import { conversations, details, list, LOOKS, rivals, shop } from './atWork';
import { check } from './checks';
import { call, expect, open, openView, speak, test } from './world';

test('tiles say a little more, and the choice stays', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Tiles' }).click();
  const tile = list(page, 'Claude Code').getByRole('listitem').filter({ hasText: 'Sort the customers' });
  await expect(tile).toContainText('Let the list of customers be sorted by name and by their last order');
  await expect(tile).toContainText('Now: Sort by the last order');
  await page.reload();
  await openView(page, 'Board');
  await expect(tile.getByRole('button')).toBeVisible();
  await tile.getByRole('button').click();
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
  await page.getByRole('button', { name: 'Zoom in' }).click();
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

  await line('Sort the customers').getByRole('button').click();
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
    await page.locator('.map-ties button').first().click();
    await check(page, `${name}-why`);
  });
}
