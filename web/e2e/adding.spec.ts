import { mkdirSync, renameSync, symlinkSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { drop } from './drop';
import { call, expect, open, openView, speak, test } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();
const button = (page: Page, name: string | RegExp) => dialog(page).getByRole('button', { name });
const title = (page: Page) => page.getByRole('heading', { level: 1 });
const answer = (page: Page, words: string) => dialog(page).getByRole('status').filter({ hasText: words });
/** Orange means that somebody should look, green that something was done. */
const warning = (page: Page, words: string) =>
  page.locator('.toast--attention, .notice:has(.glyph.late)').filter({ hasText: words });
const success = (page: Page) => page.locator('.toast--ok, .notice:has(.glyph.good)');

async function openAdd(page: Page) {
  await page.getByRole('button', { name: 'Add projects' }).first().click();
  await expect(dialog(page).getByRole('textbox', { name: 'Folder' })).toBeVisible();
}

async function search(page: Page, folder: string) {
  await dialog(page).getByRole('textbox', { name: 'Folder' }).fill(folder);
  await button(page, 'Search').click();
}

const paths = async (page: Page) => {
  const { projects } = await call(page, 'GET', '/projects');
  return projects.map((project: { path: string }) => project.path);
};

test('what a search came to is said where it can be seen', async ({ page, world, ui }) => {
  const [first, ...others] = Array.from({ length: 12 }, (_, at) => world.repo(`shop-${at + 1}`));
  world.sublimeMerge([first!, ...others].map((repo) => repo.path));
  await open(page, world, [first!]);
  await openAdd(page);
  // So low that the list would begin outside of it.
  await page.setViewportSize({ width: 1360, height: 420 });
  await button(page, 'Take over from Sublime Merge').click();
  await expect(answer(page, 'Selected 11 / 11')).toBeInViewport({ ratio: 1 });
  const add = button(page, 'Add 11 projects');
  await expect(add).toBeInViewport({ ratio: 1 });
  await check(page, `${ui}-add-found-low`);
  const position = await add.boundingBox();
  await dialog(page).getByRole('checkbox', { name: 'shop-12', exact: true }).scrollIntoViewIfNeeded();
  expect(await add.boundingBox()).toEqual(position);
  await page.setViewportSize({ width: 1360, height: 860 });
  await check(page, `${ui}-add-found`);
  await expect(dialog(page).locator('.guide-found legend')).toHaveCount(1);
  const known = dialog(page).getByRole('checkbox', { name: /^shop-1\b.*already added/ });
  await expect(known).toBeDisabled();
  await button(page, 'Clear selection').click();
  await expect(known).toBeChecked();
  await expect(answer(page, 'Selected 0 / 11')).toBeVisible();
  await expect(button(page, 'Add 0 projects')).toBeDisabled();
  await button(page, 'Select all').click();
  await expect(add).toBeEnabled();
  await dialog(page).getByRole('checkbox', { name: 'shop-12', exact: true }).uncheck();
  await button(page, 'Add 10 projects').click();
  await expect(success(page)).toContainText('Added 10 projects: shop-2');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // The same for a folder. Nothing can be added, so there is no button for it.
  await openAdd(page);
  await search(page, world.projects);
  await expect(answer(page, 'Selected 1 / 1')).toBeVisible();
  await button(page, 'Add 1 project').click();
  await expect(success(page).filter({ hasText: 'Added shop-12' })).toBeVisible();
  await openAdd(page);
  await search(page, world.projects);
  await expect(answer(page, 'All 12 projects are on your list already.')).toBeInViewport({ ratio: 1 });
  await expect(button(page, /^Add \d/)).toHaveCount(0);
  // Without anything to tick, the keyboard scrolls the list itself.
  await expect(dialog(page).locator('.guide-found')).toHaveAttribute('tabindex', '0');
  await check(page, `${ui}-add-all-known`);

  await call(page, 'DELETE', `/projects/${(await call(page, 'GET', '/projects')).projects[0].id}`);
  await search(page, first!.path);
  await expect(answer(page, 'Selected 1 / 1')).toBeVisible();
});

test('an empty list of Sublime Merge is an answer, too', async ({ page, world }) => {
  world.sublimeMerge([]);
  await open(page, world, [world.repo('shop')]);
  await openAdd(page);
  await button(page, 'Take over from Sublime Merge').click();
  await expect(answer(page, 'The list of Sublime Merge is empty.')).toBeInViewport({ ratio: 1 });
});

test('projects of Sublime Merge on a drive that is not connected are named, not denied', async ({ page, world }) => {
  world.sublimeMerge([join(world.folder, 'drive/shop'), join(world.folder, 'drive/blog')]);
  await open(page, world, [world.repo('other')]);
  await openAdd(page);
  await button(page, 'Take over from Sublime Merge').click();
  const words = 'Found 2 projects, but their folders cannot be opened right now.';
  await expect(answer(page, words)).toBeInViewport({ ratio: 1 });
  await expect(button(page, /^Add \d/)).toHaveCount(0);
});

test('a project and its worktree are as new after adding as before', async ({ page, world }) => {
  const shop = world.repo('shop');
  shop.write('a.txt', '1\n');
  shop.commit('init');
  shop.git('worktree', 'add', '-q', '-b', 'fix', join(world.projects, 'shop-fix'));
  await open(page, world, [world.repo('other')]);
  await openAdd(page);
  await search(page, world.projects);
  await expect(answer(page, 'Selected 2 / 2')).toBeVisible();
  await button(page, 'Add 2 projects').click();
  await expect(success(page)).toContainText('Added 2 projects: shop, shop-fix');
});

test('a project that moved and left a link behind is still known', async ({ page, world }) => {
  test.skip(process.platform === 'win32', 'links need special rights there');
  const shop = world.repo('code/shop');
  await open(page, world, [shop]);
  renameSync(join(world.projects, 'code'), join(world.projects, 'archive'));
  symlinkSync(join(world.projects, 'archive'), join(world.projects, 'code'));
  await openAdd(page);
  for (const name of ['code/shop', 'archive/shop']) {
    await search(page, join(world.projects, name));
    await expect(answer(page, 'This project is on your list already.'), name).toBeVisible();
    await expect(warning(page, '“shop” is on the list already'), name).toBeVisible();
    await warning(page, '“shop”').getByRole('button', { name: 'Dismiss' }).click();
  }
  // What is on the list keeps the path that it was added with.
  expect(await paths(page)).toEqual([shop.path]);
});

test('a project that is there already is a warning, whatever its folder is called', async ({ page, world, ui }) => {
  const shop = world.repo('shop');
  shop.write('src/deep/a.txt', '1\n');
  shop.commit('init');
  const other = world.repo('other');
  await open(page, world, [other, shop]);
  const { projects } = await call(page, 'GET', '/projects');
  const entry = { ...projects[1], name: 'My shop', group: 'Work', pinned: true };
  await call(page, 'PUT', `/projects/${entry.id}`, entry);
  await page.reload();
  await expect(title(page)).toHaveText('other');

  const names = [shop.path, `${shop.path}/`, join(shop.path, 'src/deep')];
  if (process.platform !== 'win32') {
    symlinkSync(shop.path, join(world.folder, 'link'));
    names.push(join(world.folder, 'link'));
  }
  const known = warning(page, '“My shop” is on the list already');
  await openAdd(page);
  for (const name of names) {
    await search(page, name);
    await expect(known, name).toBeVisible();
    await expect(answer(page, 'This project is on your list already.'), name).toBeVisible();
    if (name === names[0]) await check(page, `${ui}-add-known`);
    await known.getByRole('button', { name: 'Dismiss' }).click();
    await expect(known).toHaveCount(0);
  }
  await expect(success(page)).toHaveCount(0);
  // Nothing happens to it, and nothing opens by itself.
  expect((await call(page, 'GET', '/projects')).projects).toEqual([projects[0], entry]);
  await search(page, shop.path);
  await known.getByRole('button', { name: 'Open it' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(title(page)).toHaveText('My shop');
});

test('dropping and taking over warn in the same way', async ({ page, world }) => {
  const both = [world.repo('both/first'), world.repo('both/second')];
  const [shop, fresh] = [world.repo('shop'), world.repo('fresh')];
  await open(page, world, [shop, ...both]);
  await drop(page, shop.path);
  await expect(warning(page, '“shop” is on the list already')).toBeVisible();
  await drop(page, join(world.projects, 'both'));
  await expect(warning(page, 'These 2 are on the list already')).toBeVisible();
  await expect(success(page)).toHaveCount(0);
  await expect(title(page)).toHaveText('shop');

  await page.getByRole('button', { name: /^Settings/ }).first().click();
  await page.getByRole('button', { name: 'Choose a folder', exact: true }).click();
  await dialog(page).getByLabel('Folder').fill(both[1]!.path);
  await button(page, 'Check').click();
  await button(page, 'Add this repository').click();
  const known = warning(page, '“second” is on the list already');
  await expect(known).toBeVisible();
  await known.getByRole('button', { name: 'Open it' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(title(page)).toHaveText('second');

  // Some of each: what was done is green, and the rest is not kept quiet.
  await drop(page, world.projects);
  await button(page, 'Add').click();
  await expect(success(page)).toContainText('1 added, 3 were on the list already');
  expect(await paths(page)).toHaveLength(4);
  expect(await paths(page)).toContain(fresh.path);
  await expect(title(page)).toHaveText('fresh');
});

/** Stands for the window of `desktop/`. It notes where picking began, and answers with these folders one after the other. */
async function inWindow(page: Page, picks: (string | null)[] | null) {
  await page.addInitScript((answers) => {
    const begun: string[] = [];
    const nothing = () => {};
    const window = { platform: 'linux', setColours: nothing, setTray: nothing, setClosing: nothing, close: nothing, show: nothing, onAsked: () => nothing };
    const chooseFolder = async (typed: string) => {
      begun.push(typed);
      return answers!.shift() ?? null;
    };
    Object.assign(globalThis, { begun, owoDesktop: answers ? { ...window, chooseFolder } : window });
  }, picks);
}
const begun = (page: Page) => page.evaluate(() => (globalThis as unknown as { begun: string[] }).begun);
const choose = (page: Page) => dialog(page).getByRole('button', { name: 'Choose folder', exact: true });

test('a folder can be picked, and is searched at once', async ({ page, world, ui }) => {
  const repo = world.repo('group/shop');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  repo.git('branch', 'fix/prices');
  const plain = join(world.projects, 'plain');
  mkdirSync(plain);
  const places = join(world.folder, 'places');
  await inWindow(page, [null, join(world.projects, 'group'), plain, places]);
  await open(page, world, [world.repo('other')]);

  await openAdd(page);
  await dialog(page).getByRole('textbox', { name: 'Folder' }).fill('~/code');
  await choose(page).click();
  // Picking nothing changes nothing.
  await expect(dialog(page).getByRole('textbox', { name: 'Folder' })).toHaveValue('~/code');
  await choose(page).click();
  await expect(dialog(page).getByRole('textbox', { name: 'Folder' })).toHaveValue(join(world.projects, 'group'));
  await expect(answer(page, 'Selected 1 / 1')).toBeVisible();
  expect(await begun(page)).toEqual(['~/code', '~/code']);
  await check(page, `${ui}-pick-add`);
  await button(page, 'Add 1 project').click();
  await expect(title(page)).toHaveText('shop');

  await page.getByRole('button', { name: /^Settings/ }).first().click();
  await page.getByRole('button', { name: 'Choose a folder', exact: true }).click();
  await choose(page).click();
  await expect(dialog(page)).toContainText('Only a folder called “.git” is added');
  await check(page, `${ui}-pick-takeover`);
  await button(page, 'Cancel').click();
  await button(page, 'Close').first().click();

  // A new folder cannot be picked, only the place it goes to.
  await openView(page, 'Branches and backups');
  await page.getByText('fix/prices', { exact: true }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Open in a new worktree' }).click();
  const field = dialog(page).getByRole('textbox', { name: 'Folder' });
  await expect(field).toHaveValue(/prices/);
  const name = (await field.inputValue()).split(/[\\/]/).at(-1)!;
  await choose(page).click();
  await expect(field).toHaveValue(join(places, name));
  await check(page, `${ui}-pick-tree`);
});

test('the guide searches first, keeps the selection on return and discards it on a new path', async ({ page, world, ui }) => {
  const [shop] = ['shop', 'greeting', 'notepad', 'empty-project'].map((name) => world.repo(name));
  await open(page, world, []);
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), guide_done: false });
  await page.reload();
  await button(page, 'Skip').click();
  const field = dialog(page).getByRole('textbox', { name: 'Folder' });
  const primary = dialog(page).locator('footer .btn.primary, footer .button--primary');
  await field.fill(world.projects);
  await expect(primary).toHaveText('Find projects');
  await expect(button(page, /^Next$/)).toHaveCount(0);
  await button(page, 'Not now').click();
  await button(page, /^Back$/).click();
  await expect(field).toHaveValue(world.projects);
  await primary.click();
  await expect(answer(page, 'Selected 4 / 4')).toBeVisible();
  await expect(primary).toHaveText('Add 4 projects');
  await expect(dialog(page).getByRole('checkbox', { name: 'empty-project', exact: true })).toBeChecked();
  await expect(dialog(page).locator('.guide-found')).toContainText(world.projects);
  await expect(dialog(page).locator('.guide-found legend')).toHaveCount(1);
  await check(page, `${ui}-guide-project-choice`);
  await button(page, 'Clear selection').click();
  await expect(primary).toBeDisabled();
  await expect(answer(page, 'Selected 0 / 4')).toBeVisible();
  await button(page, 'Select all').click();
  await dialog(page).getByRole('checkbox', { name: 'notepad' }).uncheck();
  await button(page, 'Not now').click();
  await button(page, /^Back$/).click();
  await expect(primary).toHaveText('Add 3 projects');
  await expect(dialog(page).getByRole('checkbox', { name: 'notepad' })).not.toBeChecked();
  expect(await paths(page)).toEqual([]);
  await field.fill(shop!.path);
  await expect(primary).toHaveText('Find projects');
  await expect(dialog(page).getByRole('checkbox')).toHaveCount(0);
  await primary.click();
  await expect(primary).toHaveText('Add 1 project');
  await primary.click();
  await expect(primary).toHaveText('Next');
  expect(await paths(page)).toEqual([shop!.path]);
});

test('the guide can pick a folder as well', async ({ page, world, ui }) => {
  world.repo('shop');
  await inWindow(page, [world.projects]);
  await open(page, world, []);
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), guide_done: false });
  await page.reload();
  // Without a project, adding one comes next, also for whoever skips the film.
  await button(page, 'Skip').click();
  await choose(page).click();
  await expect(answer(page, 'Selected 1 / 1')).toBeVisible();
  await check(page, `${ui}-pick-guide`);
  await button(page, 'Add 1 project').click();
  await expect(success(page)).toContainText('Added shop');
  await dialog(page).getByRole('textbox', { name: 'Folder' }).fill(world.projects);
  await button(page, 'Find projects').click();
  // It would open behind the guide, where nobody sees it.
  await expect(warning(page, '“shop” is on the list already')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Open it' })).toHaveCount(0);
});

test('a slow search does not take the place of a later one', async ({ page, world }) => {
  const [shop, blog] = [world.repo('group/shop'), world.repo('blog')];
  world.sublimeMerge([shop.path]);
  await open(page, world, [world.repo('other')]);
  let release = () => {};
  const held = new Promise<void>((done) => (release = done));
  await page.route('**/discover/folder', async (route) => {
    await held;
    await route.continue();
  });
  await openAdd(page);
  await search(page, world.projects);
  await button(page, 'Take over from Sublime Merge').click();
  const words = 'Selected 1 / 1';
  await expect(answer(page, words)).toBeVisible();
  const late = page.waitForResponse('**/discover/folder');
  release();
  await (await late).finished();
  await page.waitForTimeout(300);
  await expect(answer(page, words)).toBeVisible();
  await expect(dialog(page).getByRole('checkbox', { name: 'shop', exact: true })).toBeChecked();
  await expect(dialog(page).getByTitle(blog.path)).toHaveCount(0);
});

for (const [where, picks] of [['a browser', undefined], ['an older window', null]] as const) {
  test(`there is no button to pick a folder in ${where}`, async ({ page, world }) => {
    if (picks === null) await inWindow(page, picks);
    await open(page, world, [world.repo('shop')]);
    await openAdd(page);
    await expect(button(page, 'Search')).toBeVisible();
    await expect(choose(page)).toHaveCount(0);
  });
}

for (const look of [
  { name: 'phone', width: 320, height: 640, scheme: 'dark', language: 'de', choose: 'Ordner wählen', search: 'Suchen', add: 'Projekte hinzufügen' },
  { name: 'half', width: 860, height: 700, scheme: 'dark', language: 'zh-CN', choose: '选择文件夹', search: '查找', add: '添加项目' },
] as const) {
  test(`adding fits on a ${look.name} screen`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: look.scheme });
    await inWindow(page, []);
    await open(page, world, [world.repo('shop')]);
    await speak(page, look.language);
    // On a phone, the list of projects is behind another button. That is not the point here.
    await page.getByRole('button', { name: look.add }).first().click();
    await page.setViewportSize(look);
    await dialog(page).getByRole('textbox').first().fill(join(world.projects, 'shop'));
    await dialog(page).getByRole('button', { name: look.search, exact: true }).click();
    await expect(page.locator('.on-top')).toContainText('shop');
    await expect(dialog(page).getByRole('button', { name: look.choose })).toBeVisible();
    await check(page, `${ui}-add-${look.name}`);
  });
}
