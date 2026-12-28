import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { DEMO, demo, runners } from './directory';
import { test as base } from './outside';
import { call, expect, open, speak, type World } from './world';

type Runners = ReturnType<typeof runners>;

const test = base.extend<{ programs: Runners }>({
  programs: async ({ world }, use) => use(runners(world)),
});

const WIDTHS = [
  [860, 860],
  [1360, 860],
] as const;

/** On a tablet, and on a desk. */
async function checkAll(page: Page, name: string) {
  for (const [width, height] of WIDTHS) {
    await page.setViewportSize({ width, height });
    await check(page, `${name}-${width}`);
  }
}

async function start(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
}

async function openMcp(page: Page) {
  await page.locator('[data-tour="settings"]').filter({ visible: true }).first().click();
  await page.getByRole('tab', { name: 'MCP' }).click();
}

/** Adds the server for databases without the page. */
async function add(page: Page, run: boolean) {
  await call(page, 'PUT', '/mcp-market', { agreed: true });
  const { hash } = await call(page, 'GET', `/mcp-market/detail?name=${encodeURIComponent(DEMO)}`);
  const wish = { hash, way: 'program', answers: { 'variable.SECRET_WORD': 'please' } };
  const { seen } = await call(page, 'POST', '/mcp-market/shown', wish);
  const { id } = await call(page, 'POST', '/mcp-market/add', { ...wish, name: DEMO, title: 'Demo SQL', seen });
  if (run) await call(page, 'POST', `/mcp-servers/${id}/test`);
  return id as string;
}

const dialog = (page: Page) => page.getByRole('dialog').last();
/** The page behind the settings has fields to search in, too. */
const searchField = (page: Page) => page.getByRole('search').getByRole('searchbox');
const found = (page: Page) => page.getByRole('list', { name: 'Servers that were found' }).locator(':scope > li');

test('the address error belongs to the URL field and clears when the kind changes', async ({ page, world }) => {
  await start(page, world);
  await openMcp(page);
  await page.getByRole('button', { name: 'Add a server' }).click();
  const box = dialog(page);
  await box.getByRole('textbox', { name: 'Name' }).fill('Example');
  await box.getByRole('button', { name: 'Address', exact: true }).click();
  const address = box.getByRole('textbox', { name: 'Address' });
  await address.fill('docs');
  await box.getByRole('button', { name: 'Save and connect' }).click();
  await expect(address).toHaveAccessibleDescription('Enter a full URL such as https://example.com/mcp');
  await expect(box.getByRole('alert')).not.toContainText(/command/i);
  await box.getByRole('button', { name: 'Program', exact: true }).click();
  await expect(box.getByRole('alert')).toHaveCount(0);
  expect(await call(page, 'GET', '/mcp-servers')).toEqual([]);
});

test('a server is found, looked at, added, and run once', async ({ page, world, outside, programs, ui }) => {
  test.slow();
  await start(page, world);
  await openMcp(page);
  await expect(page.getByText('No servers added yet.')).toBeVisible();
  await page.getByRole('button', { name: 'Find more' }).click();
  await expect(page.getByRole('heading', { name: 'The market needs the internet' })).toBeVisible();
  await checkAll(page, `${ui}-mcp-asks`);
  expect(outside.directory.asked).toEqual([]);
  await page.getByRole('button', { name: 'Open the market' }).click();

  const field = page.getByRole('searchbox', { name: 'Search MCP servers' });
  await expect(field).toBeFocused();
  await field.fill('db');
  await expect(page.getByText('Enter at least 3 characters')).toBeVisible();
  expect(outside.directory.asked).toEqual([]);
  await field.fill('database');
  await field.press('Enter');
  await expect(found(page)).toHaveCount(4);
  // Nothing but the words, and only once, although the pause ends a moment later.
  expect(outside.directory.asked).toEqual(['?search=database&version=latest&limit=20']);
  await expect(page.getByText('1 entry could not be read and is not shown')).toBeVisible();
  await expect(found(page).filter({ hasText: 'Dotnet Database' })).toContainText('Its kind of package is not supported here yet.');
  await expect(found(page).filter({ hasText: 'Dotnet Database' }).getByRole('button')).toHaveCount(0);
  await expect(found(page).filter({ hasText: 'Charts' })).toContainText('Sign-in: unknown');
  await expect(found(page).filter({ hasText: 'Demo SQL' })).toContainText('Needs 1 key');
  // The name is what one looks for, so it is stronger than what stands below it.
  const card = found(page).first();
  const size = (part: Locator) => part.evaluate((element) => parseFloat(getComputedStyle(element).fontSize));
  expect(await size(card.getByRole('heading'))).toBeGreaterThan(await size(card.getByText('Runs queries in a database')));
  await checkAll(page, `${ui}-mcp-found`);
  await page.getByRole('button', { name: 'Online 2' }).click();
  await expect(found(page)).toHaveCount(2);
  await page.getByRole('button', { name: 'All 4' }).click();

  await page.getByRole('button', { name: 'Add Demo SQL' }).click();
  await expect(dialog(page)).toContainText('npx -y @example/demo-sql@2.4.1 --read-only');
  await expect(dialog(page)).toContainText('It can do what you can do');
  // Whoever only presses Enter adds nothing.
  await expect(dialog(page).getByRole('button', { name: 'Cancel' })).toBeFocused();
  const adding = dialog(page).getByRole('button', { name: 'Add', exact: true });
  await expect(adding).toBeDisabled();
  // Everything that goes along is shown, also what nobody has typed.
  const goes = dialog(page).getByLabel('What goes with it');
  await expect(goes).toHaveText('SECRET_WORD={SECRET_WORD}\nZONE=eu');
  await dialog(page).getByLabel('SECRET_WORD (required)').fill('please');
  await expect(goes).toHaveText('SECRET_WORD=•••\nZONE=eu');
  await expect(dialog(page).getByLabel('ZONE (optional)')).toHaveValue('eu');
  await dialog(page).getByLabel('ZONE (optional)').fill('');
  await expect(goes).toHaveText('SECRET_WORD=•••');
  await dialog(page).getByLabel('ZONE (optional)').fill('us');
  await expect(goes).toHaveText('SECRET_WORD=•••\nZONE=•••');
  await checkAll(page, `${ui}-mcp-add`);
  await adding.click();
  await expect(dialog(page).getByRole('heading', { name: 'Demo SQL has been added' })).toBeVisible();
  await checkAll(page, `${ui}-mcp-added`);
  expect(programs.calls()).toEqual([]);
  await dialog(page).getByRole('button', { name: 'Later' }).click();
  await expect(found(page).filter({ hasText: 'Demo SQL' }).getByText('Added', { exact: true })).toBeVisible();

  // Its switch comes after the first run.
  await page.getByRole('button', { name: 'Added 1' }).click();
  await expect(page.getByText('Has not run yet')).toBeVisible();
  await expect(page.getByRole('switch', { name: 'Use Demo SQL' })).toHaveCount(0);
  await checkAll(page, `${ui}-mcp-list`);
  await page.getByRole('button', { name: 'Run once: Demo SQL' }).click();
  await dialog(page).getByRole('button', { name: 'Run once' }).click();
  await expect(dialog(page).getByText('Connected, 2 tools')).toBeVisible();
  await expect(dialog(page)).not.toContainText('It has not run yet');
  await checkAll(page, `${ui}-mcp-ran`);
  expect(programs.calls().map(({ words }) => words)).toEqual([['npx', '-y', '@example/demo-sql@2.4.1', '--read-only']]);
  await dialog(page).getByRole('button', { name: 'Close' }).last().click();
  await expect(page.getByRole('switch', { name: 'Use Demo SQL' })).toBeChecked();
});

test('the first run can be stopped, also from the list', async ({ page, world, outside, programs, ui }) => {
  void outside;
  await start(page, world);
  await add(page, false);
  programs.hold();
  await openMcp(page);
  const running = page.getByText('Running for the first time');
  await page.getByRole('button', { name: 'Run once: Demo SQL' }).click();
  await dialog(page).getByRole('button', { name: 'Run once' }).click();
  await expect.poll(() => programs.calls().length).toBe(1);
  await checkAll(page, `${ui}-mcp-running`);
  await dialog(page).getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(dialog(page).getByText('Stopped. It is still off.')).toBeVisible();
  await expect(dialog(page).getByRole('alert')).toHaveCount(0);

  // It goes on when the window is closed, and the list knows it.
  await dialog(page).getByRole('button', { name: 'Run once' }).click();
  await expect.poll(() => programs.calls().length).toBe(2);
  await dialog(page).getByRole('button', { name: 'Go on in the background' }).click();
  await expect(running).toBeVisible();
  await checkAll(page, `${ui}-mcp-runs-in-list`);
  await page.getByRole('button', { name: 'Stop: Demo SQL' }).click();
  await expect(page.getByText('Has not run yet')).toBeVisible();
  await expect(running).toHaveCount(0);
});

test('a switch in an old window changes nothing else', async ({ page, world, outside, programs }) => {
  void outside, programs;
  await start(page, world);
  const id = await add(page, true);
  await openMcp(page);
  const knob = page.getByRole('switch', { name: 'Use Demo SQL' });
  await expect(knob).toBeChecked();
  await call(page, 'PUT', `/mcp-servers/${id}`, { name: 'Renamed elsewhere' });
  const sent = page.waitForRequest((request) => request.method() === 'PUT' && request.url().endsWith(`/mcp-servers/${id}`));
  await knob.click();
  expect((await sent).postDataJSON()).toEqual({ on: false });
  await expect(page.getByRole('switch', { name: 'Use Renamed elsewhere' })).not.toBeChecked();
});

test('one that runs here and online lets the user choose', async ({ page, world, outside, programs, ui }) => {
  void outside;
  await start(page, world);
  await call(page, 'PUT', '/mcp-market', { agreed: true });
  await openMcp(page);
  await page.getByRole('button', { name: 'Find more' }).click();
  await searchField(page).fill('copies');
  await page.getByRole('button', { name: /^Add A Server With a Very Long Name/ }).click();
  const optional = dialog(page).getByText('5 more optional settings');
  await optional.click();
  await expect(dialog(page).getByLabel('OPTION_NUMBER_5 (optional)')).toBeVisible();
  await checkAll(page, `${ui}-mcp-long`);
  await dialog(page).getByRole('button', { name: 'Online service' }).click();
  await expect(dialog(page)).toContainText('https://copier.example.com/mcp');
  await expect(dialog(page)).toContainText('leaves this computer');
  await expect(dialog(page).getByRole('button', { name: 'Add', exact: true })).toBeDisabled();
  await dialog(page).getByLabel('X-API-Key (required)').fill('hush');
  await checkAll(page, `${ui}-mcp-online`);
  await dialog(page).getByRole('button', { name: 'Add', exact: true }).click();
  await expect(dialog(page).getByRole('button', { name: 'Connect once' })).toBeVisible();
  const [server] = await call(page, 'GET', '/mcp-servers');
  expect(server).toMatchObject({ on: false, reach: { kind: 'address', url: 'https://copier.example.com/mcp' } });
  expect(JSON.stringify(server)).not.toContain('hush');
  expect(programs.calls()).toEqual([]);
});

test('a missing program is named, with the place to get it', async ({ page, world, outside }) => {
  void outside;
  await start(page, world);
  await call(page, 'PUT', '/mcp-market', { agreed: true });
  // Which programs there are depends on the computer that runs the tests.
  await page.route('**/api/v1/mcp-market?q=*', async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), missing: ['npx'] } });
  });
  await openMcp(page);
  await page.getByRole('button', { name: 'Find more' }).click();
  await searchField(page).fill('queries');
  await expect(found(page)).toContainText('It needs Node.js (npx), which is not on this computer.');
  await expect(found(page).getByRole('link', { name: 'Website of Node.js' })).toHaveAttribute('href', 'https://nodejs.org/en/download');
  await expect(found(page).getByRole('button')).toHaveCount(0);
});

test('a new version is shown before it is used', async ({ page, world, outside, programs, ui }) => {
  await start(page, world);
  await add(page, true);
  // Tools are only allowed where they are asked about, so it is only said here.
  const list = '**/api/v1/mcp-servers';
  await page.route(list, async (route) => {
    const response = await route.fetch();
    const [server] = await response.json();
    await route.fulfill({ response, json: [{ ...server, allowed: ['weather.now'] }] });
  });
  const before = outside.directory.asked.length;
  await openMcp(page);
  await expect(page.getByText('From the market, stays at 2.4.1')).toBeVisible();
  // It does not look by itself.
  expect(outside.directory.asked).toHaveLength(before);
  const look = page.getByRole('button', { name: 'Look for new versions' });
  await look.click();
  await expect(page.getByText('All servers from the market are up to date')).toBeVisible();

  outside.directory.entries = [demo('2.5.0', [{ name: 'TEAM', description: 'Who uses it.', isRequired: true }])];
  await look.click();
  await expect(page.getByText('New version 2.5.0')).toBeVisible();
  await checkAll(page, `${ui}-mcp-news`);
  await page.getByRole('button', { name: 'View the new version of Demo SQL' }).click();
  await expect(dialog(page).getByLabel('Now', { exact: true })).toHaveText('npx -y @example/demo-sql@2.4.1 --read-only');
  await expect(dialog(page).getByLabel('After the update')).toHaveText('npx -y @example/demo-sql@2.5.0 --read-only');
  await expect(dialog(page).getByLabel('What goes with it').last()).toHaveText('SECRET_WORD=•••\nTEAM={TEAM}');
  await expect(dialog(page)).toContainText('The 1 tool you always allow will ask again');
  await expect(dialog(page).getByLabel(/^SECRET_WORD/)).toHaveCount(0);
  await dialog(page).getByLabel('TEAM (required)').fill('blue');
  await checkAll(page, `${ui}-mcp-update`);
  const runs = programs.calls().length;
  await dialog(page).getByRole('button', { name: 'Update', exact: true }).click();
  await expect(page.getByText('Demo SQL is now at 2.5.0')).toBeVisible();
  expect(programs.calls()).toHaveLength(runs);
  await page.unroute(list);
  expect((await call(page, 'GET', '/mcp-servers'))[0]).toMatchObject({ on: true, allowed: [], origin: { version: '2.5.0' } });

  outside.directory.entries = [];
  await look.click();
  await expect(page.getByText('No longer in the directory')).toBeVisible();
});

test('the command of a server from the market stays, and its key can change', async ({ page, world, outside, programs, ui }) => {
  void outside;
  await start(page, world);
  await add(page, false);
  await openMcp(page);
  await page.getByRole('button', { name: 'Set up Demo SQL' }).click();
  await expect(dialog(page).getByRole('group', { name: 'Command' })).toHaveText('npx -y @example/demo-sql@2.4.1 --read-only');
  await expect(dialog(page).getByRole('textbox', { name: 'Command' })).toHaveCount(0);
  await dialog(page).getByLabel('Name').fill('My database');
  await dialog(page).getByLabel('SECRET_WORD').fill('another');
  // A project without cloud models lets it in by itself.
  await dialog(page).getByRole('checkbox', { name: 'shop' }).check();
  await checkAll(page, `${ui}-mcp-settings`);
  await dialog(page).getByRole('button', { name: 'Save server settings', exact: true }).click();
  await expect(page.getByRole('list', { name: 'MCP servers' })).toContainText('My database');
  const { projects } = await call(page, 'GET', '/projects');
  const [server] = await call(page, 'GET', '/mcp-servers');
  expect(server).toMatchObject({ name: 'My database', on: false, origin: { ran: false, projects: [projects[0].id] } });
  // Saving is not running.
  expect(programs.calls()).toEqual([]);
});

test('without the directory, everything that was added goes on', async ({ page, world, outside, programs, ui }) => {
  void programs;
  await start(page, world);
  await add(page, true);
  outside.directory.broken = true;
  await openMcp(page);
  await expect(page.getByRole('switch', { name: 'Use Demo SQL' })).toBeChecked();
  await page.getByRole('button', { name: 'Find more' }).click();
  await searchField(page).fill('database');
  await expect(page.getByRole('heading', { name: 'The market cannot be reached' })).toBeVisible();
  await checkAll(page, `${ui}-mcp-gone`);
  outside.directory.broken = false;
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(found(page)).toHaveCount(4);

  const access = page.getByRole('switch', { name: 'Allow online MCP market searches' });
  await expect(access).toBeChecked();
  await access.click();
  await expect(page.getByRole('heading', { name: 'The market needs the internet' })).toBeVisible();
  await page.getByRole('button', { name: 'Not now' }).click();
  await expect(page.getByRole('button', { name: 'Look for new versions' })).toBeDisabled();
  await expect(page.getByRole('switch', { name: 'Use Demo SQL' })).toBeChecked();
});

const WORDS = {
  de: { find: 'Weitere finden', open: 'Markt öffnen', typed: 'datenbank', says: 'gesucht wird nach „database“', add: 'Demo SQL hinzufügen' },
  'zh-CN': { find: '市场', open: '打开市场', typed: '数据库', says: '实际搜的是“database”', add: '添加 Demo SQL' },
} as const;

for (const language of ['de', 'zh-CN'] as const) {
  test(`fits and finds things in ${language}`, async ({ page, world, outside, programs, ui }) => {
    void programs;
    const words = WORDS[language];
    await start(page, world);
    await speak(page, language);
    await openMcp(page);
    await page.getByRole('button', { name: words.find, exact: true }).click();
    await checkAll(page, `${ui}-mcp-asks-${language}`);
    await page.getByRole('button', { name: words.open }).click();
    await searchField(page).fill(words.typed);
    await expect(page.getByText(words.says)).toBeVisible();
    expect(outside.directory.asked).toEqual(['?search=database&version=latest&limit=20']);
    await checkAll(page, `${ui}-mcp-found-${language}`);
    await page.getByRole('button', { name: words.add }).click();
    await expect(dialog(page)).toContainText('npx -y @example/demo-sql@2.4.1 --read-only');
    await checkAll(page, `${ui}-mcp-add-${language}`);
  });
}
