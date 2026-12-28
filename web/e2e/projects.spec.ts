import { existsSync } from 'node:fs';
import { settled } from './checks';
import { agree, expect, open, test } from './world';

test('takes over the project list of Sublime Merge', async ({ page, world }) => {
  const repos = [world.repo('alpha'), world.repo('beta')];
  world.sublimeMerge([...repos.map((repo) => repo.path), '/gone']);
  await open(page, world, []);
  await page.getByRole('main').getByRole('button', { name: 'Add projects' }).click();
  await page.getByRole('button', { name: 'Take over from Sublime Merge' }).click();
  await expect(page.getByText('Selected 2 / 2')).toBeVisible();
  await page.getByRole('button', { name: 'Add 2 projects' }).click();
  await expect(page.getByRole('navigation').getByRole('button', { name: /alpha/ }).first()).toBeVisible();
  await expect(page.getByRole('heading', { level: 1, name: 'alpha' })).toBeVisible();
});

test('finds repositories below a folder', async ({ page, world }) => {
  world.repo('one');
  world.repo('nested/two');
  await open(page, world, []);
  await page.getByRole('main').getByRole('button', { name: 'Add projects' }).click();
  await page.getByLabel('Folder').fill(world.projects);
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog');
  await expect(dialog.locator('.guide-found legend')).toHaveCount(2);
  await expect(dialog.getByRole('checkbox', { name: 'two', exact: true })).toBeChecked();
  await page.getByRole('button', { name: 'Add 2 projects' }).click();
  await expect(page.getByRole('button', { name: /^nested/ })).toBeVisible();
});

test('finds a project by typing', async ({ page, world }) => {
  const repos = Array.from({ length: 12 }, (_, at) => world.repo(`project-${at + 1}`));
  await open(page, world, [...repos, world.repo('needle')]);
  await page.keyboard.press('Control+k');
  await page.keyboard.type('need');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1, name: 'needle' })).toBeVisible();

  await page.getByRole('searchbox', { name: 'Find a project' }).fill('project-7');
  await expect(page.getByRole('navigation').getByRole('listitem')).toHaveCount(1);
});

test('Ctrl+P opens the project switcher and selects the matching project', async ({ page, world }) => {
  await open(page, world, [world.repo('shop'), world.repo('archive')]);
  await page.keyboard.press('Control+p');
  const switcher = page.getByRole('dialog');
  const search = switcher.getByRole('combobox', { name: 'Find a project' });
  await expect(search).toBeFocused();
  await search.fill('archive');
  await expect(switcher.getByRole('option', { name: /archive/ })).toHaveAttribute('aria-selected', 'true');
  await search.press('Enter');
  await expect(switcher).toBeHidden();
  await expect(page.getByRole('heading', { level: 1, name: 'archive' })).toBeVisible();
});

test('never removes a project without asking, and can undo it', async ({ page, world }) => {
  const repo = world.repo('precious');
  await open(page, world, [repo]);
  const row = page.getByRole('navigation').getByRole('listitem');
  await row.hover();
  await row.getByRole('button', { name: 'Settings for precious' }).click();
  await page.getByRole('button', { name: 'Remove from list' }).click();

  // Enter must not confirm by accident: "Cancel" has the focus.
  await expect(page.getByRole('heading', { name: 'Remove precious from the list?' })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(row).toHaveCount(1);

  await page.getByRole('button', { name: 'Remove from list' }).click();
  await page.getByRole('dialog', { name: 'Remove precious' }).getByRole('button', { name: 'Remove from list' }).click();
  await expect(page.getByText('No projects yet')).toBeVisible();
  expect(existsSync(repo.path)).toBe(true);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'precious' })).toBeVisible();
});

test('groups and pins projects', async ({ page, world }) => {
  await open(page, world, [world.repo('a'), world.repo('b')]);
  const row = page.getByRole('navigation').getByRole('listitem').filter({ hasText: 'b' });
  await row.hover();
  await row.getByRole('button', { name: 'Settings for b' }).click();
  await page.getByLabel('Group').fill('Kunden');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByRole('button', { name: /Kunden/ })).toBeVisible();
  await page.getByRole('button', { name: /Kunden/ }).click();
  await expect(row).toHaveCount(0);
});

test('a link works once and a stranger gets nothing', async ({ page, browser, world }) => {
  world.repo('x');
  const link = await world.start();
  await page.goto(link);
  await expect(page.getByText('No projects yet')).toBeVisible();
  expect(page.url()).not.toContain('code');
  const stranger = await browser.newPage();
  await stranger.goto(link);
  await expect(stranger.getByText('This window is not signed in')).toBeVisible();
  await stranger.close();
});

test('moving a pinned project leaves its group visible on the row', async ({ page, world }) => {
  await open(page, world, [world.repo('shop')]);
  const nav = page.getByRole('navigation', { name: 'Projects' });
  const row = nav.getByRole('button', { name: /^shop/ }).first();
  await row.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Pin to the top' }).click();
  await expect(row).toContainText('Group · projects');
  await row.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to a group' }).click();
  await page.getByRole('dialog').getByLabel('Group').fill('Checkout');
  await agree(page, 'Move to a group');
  await expect(row).toContainText('Group · Checkout');
  await expect(nav.getByRole('heading', { name: 'Pinned' })).toBeVisible();
});

test('the project path has a line of its own and saving stays in reach', async ({ page, world }) => {
  const repo = world.repo('projects-with-long-names/another-folder/shop');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Settings for shop' }).click();
  await page.setViewportSize({ width: 860, height: 720 });
  const dialog = page.getByRole('dialog', { name: 'shop', exact: true });
  const save = dialog.getByRole('button', { name: 'Save', exact: true });
  await expect(save).toBeInViewport({ ratio: 1 });
  await settled(page);
  const path = (await dialog.locator('.address').first().boundingBox())!;
  const tools = (await dialog.getByRole('button', { name: 'Open folder' }).boundingBox())!;
  expect(tools.y).toBeGreaterThanOrEqual(path.y + path.height);
  const before = (await save.boundingBox())!;
  const window = (await dialog.boundingBox())!;
  expect(window.y + window.height - before.y - before.height).toBeGreaterThanOrEqual(16);
  await dialog.locator('.sheet-b, .dialog__body').evaluate((body) => { body.scrollTop = body.scrollHeight; });
  expect((await save.boundingBox())!.y).toBe(before.y);
  await save.click();
  await expect(dialog).toBeHidden();
});
