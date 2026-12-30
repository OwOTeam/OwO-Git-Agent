import { chmodSync, existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { test as outsideTest } from './outside';
import { talk } from './talks';
import { call, expect, open, test, type World } from './world';

const dialog = (page: Page) => page.getByRole('dialog');

function small(world: World, name = 'shop') {
  const repo = world.repo(name);
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  return repo;
}

/** What the rules of the page refused. Nothing should ever be. */
function refusals(page: Page) {
  const found: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error' && message.text().includes('Content Security Policy')) found.push(message.text());
  });
  return found;
}

test.describe('terminal', () => {
  test.skip(process.platform === 'win32', 'uses commands of a Unix shell');

  test('runs commands in the folder of the project and survives a reload', async ({ page, world, ui }) => {
    world.env.SHELL = '/bin/sh';
    const repo = small(world);
    await open(page, world, [repo]);
    const refused = refusals(page);
    await page.keyboard.press('Control+`');
    const screen = page.getByRole('application', { name: 'Terminal · shop' });
    await expect(screen).toBeVisible();
    await page.keyboard.type("pwd; printf '\\033[38;2;200;30;30mred\\033[0m\\n'; touch made.txt\n");
    await expect(screen).toContainText('projects/shop');
    await expect.poll(() => existsSync(join(repo.path, 'made.txt'))).toBe(true);
    // The window notices what was done here.
    await expect(page.getByRole('list', { name: 'Not staged' })).toContainText('made.txt');
    // Colours arrive although the rules of the page forbid what the library does.
    const red = screen.locator('span', { hasText: /^red$/ }).last();
    const color = await red.evaluate((element) => getComputedStyle(element).color);
    expect(color).not.toBe(await screen.evaluate((element) => getComputedStyle(element).color));
    // One empty style at the start of the library is refused, and nothing depends on it.
    expect(refused.length).toBeLessThanOrEqual(2);
    await check(page, `${ui}-terminal`);

    await page.reload();
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await page.keyboard.press('Control+`');
    await expect(screen).toContainText('projects/shop');
    await page.getByRole('button', { name: 'Close terminal', exact: true }).click();
    await expect(screen).toBeHidden();
    await page.waitForTimeout(500);
    await expect(page.getByRole('alert')).toHaveCount(0);
    // What is typed is nobody's business.
    const logs = join(world.folder, 'home/logs');
    const written = readdirSync(logs).map((name) => readFileSync(join(logs, name), 'utf8'));
    expect(written.join('')).not.toContain('made.txt');
  });

  test('has room for several and can be resized with the keyboard', async ({ page, world }) => {
    world.env.SHELL = '/bin/sh';
    await open(page, world, [small(world)]);
    await page.keyboard.press('Control+`');
    const panel = page.getByRole('region', { name: 'Terminal', exact: true });
    await panel.getByRole('button', { name: 'New terminal' }).click();
    await expect(panel.getByRole('tab')).toHaveCount(2);
    const height = async () => (await panel.boundingBox())!.height;
    const before = await height();
    await panel.getByRole('separator').focus();
    await page.keyboard.press('ArrowUp');
    expect(await height()).toBeGreaterThan(before);
    // Leaving the shell ends the terminal.
    await panel.getByRole('application').click();
    await page.keyboard.type('exit\n');
    await expect(panel.getByRole('tab')).toHaveCount(1);
  });
});

test('the first start leads through everything and is over afterwards', async ({ page, world, ui }) => {
  const repo = small(world);
  await open(page, world, []);
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, guide_done: false });
  await page.reload();
  await expect(dialog(page)).toContainText('Welcome to OwO! Git Agent');
  await check(page, `${ui}-guide-1`);
  await dialog(page).getByRole('button', { name: 'Watch it, about' }).click();
  await expect(dialog(page)).toContainText('Choose a folder, use “Find projects”');
  await dialog(page).getByRole('button', { name: 'Skip', exact: true }).click();

  await expect(dialog(page)).toContainText('1 of 2');
  await dialog(page).getByLabel('Folder').fill(world.projects);
  await dialog(page).getByRole('button', { name: 'Find projects' }).click();
  await expect(dialog(page)).toContainText('Selected 1 / 1');
  await dialog(page).getByRole('button', { name: 'Add 1 project' }).click();
  await expect(dialog(page)).toContainText('1 project is in the list already');
  // It is not offered a second time.
  await expect(dialog(page).getByRole('button', { name: /^Add \d/ })).toHaveCount(0);
  await check(page, `${ui}-guide-2`);
  await dialog(page).getByRole('button', { name: 'Next' }).click();

  await expect(dialog(page)).toContainText('Almost ready');
  await expect(dialog(page)).toContainText('2 of 2');
  // The tour shows the real window, and nothing below it can be clicked.
  await dialog(page).getByRole('button', { name: 'Show me around' }).click();
  const tour = page.getByRole('dialog', { name: 'Tour' });
  await expect(tour).toContainText('Your projects');
  await expect(tour).toContainText('1 of 17');
  await check(page, `${ui}-guide-3`);
  const next = tour.getByRole('button', { name: 'Next' });
  for (let at = 0; at < 10; at++) await next.click();
  await expect(tour.getByRole('heading', { name: 'Tasks' })).toBeVisible();
  await expect(tour).toContainText('Start tasks here and decide whether agents can read your code.');
  await expect(page.locator('[data-tour="board-part-tasks"]')).toHaveAttribute('aria-pressed', 'true');
  for (let at = 0; at < 6; at++) await next.click();
  await expect(tour).toContainText('17 of 17');
  await tour.getByRole('button', { name: 'Done' }).click();
  await expect(dialog(page)).toContainText('Almost ready');
  await expect(dialog(page)).toContainText('Ann <ann@example.com>');
  // Pictures from the internet are off, and can be switched on right here.
  const pictures = dialog(page).getByRole('switch', { name: 'Show pictures from the internet' });
  await expect(pictures).not.toBeChecked();
  await check(page, `${ui}-guide-4`);
  await pictures.click();
  await expect(pictures).toBeChecked();
  await dialog(page).getByRole('button', { name: 'Start' }).click();
  await expect(dialog(page)).toHaveCount(0);
  // It does not end where the tour was last, but where it began.
  await expect(page.getByRole('tab', { name: /^Changes/ })).toHaveAttribute('aria-selected', 'true');
  await expect
    .poll(() => call(page, 'GET', '/settings'))
    .toMatchObject({ guide_done: true, online_pictures: true });
  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('shop');
  await expect(dialog(page)).toHaveCount(0);
  expect(repo.git('status', '--porcelain')).toBe('');

  await page.keyboard.press('Control+,');
  await page.getByRole('button', { name: 'Start the introduction' }).click();
  const film = page.getByRole('dialog', { name: 'Introduction', exact: true });
  await expect(film).toContainText('Choose a folder, use “Find projects”');
  await page.keyboard.press('Escape');
  await expect(film).toHaveCount(0);
});

test('a conversation can be read here or opened in Claude', async ({ page, world, ui }) => {
  const repo = small(world);
  // Writes down how it was started.
  const claude = join(world.folder, 'claude');
  const started = join(world.folder, 'started');
  writeFileSync(claude, `#!/bin/sh\necho "$PWD $*" > '${started}'\n`);
  chmodSync(claude, 0o755);
  world.env.OWO_GIT_AGENT_CLAUDE = claude;
  const reply =
    '## Result\n\nSorted by **last login**.\n\n<img src=x onerror="document.title=1">\n\n```rust\nfn main() {}\n```\n';
  talk(world, repo, 'a', { title: '[WIP] User list', request: 'Sort the user list\nby last login', reply });
  await open(page, world, [repo]);
  await page.getByRole('tab', { name: 'Board' }).click();
  const card = page.locator('.board').getByRole('button', { name: /^User list/ });
  await card.click();
  await dialog(page).getByRole('button', { name: 'Go on talking…' }).click();
  await dialog(page).last().getByText('Read it here').click();
  await dialog(page).last().getByRole('button', { name: 'Next' }).click();
  const talkWindow = dialog(page).last();
  await expect(talkWindow).toContainText('Only for reading');
  await expect(talkWindow.getByRole('heading', { name: 'Result' })).toBeVisible();
  await expect(talkWindow.locator('strong', { hasText: 'last login' })).toBeVisible();
  await expect(talkWindow.locator('pre .code-keyword')).toHaveText('fn');
  // There is nothing to write into, and nothing in it runs.
  await expect(talkWindow.locator('textarea, input, [contenteditable]')).toHaveCount(0);
  await expect(page).toHaveTitle(/^shop/);
  await check(page, `${ui}-talk`);

  test.skip(process.platform === 'win32', 'the stand-in is a shell script');
  await talkWindow.getByRole('button', { name: 'Go on talking…' }).click();
  await dialog(page).last().getByText('Go on in the Claude app').click();
  await dialog(page).last().getByRole('button', { name: 'Next' }).click();
  await expect
    .poll(() => existsSync(started) && readFileSync(started, 'utf8').trim())
    .toMatch(/projects\/shop --desktop --resume a$/);
});

test('contributors are counted from the history', async ({ page, world, ui }) => {
  const repo = small(world, 'team');
  for (const [name, email] of [
    ['Bob', 'bob@example.com'],
    ['Bob', 'bob@home'],
    ['Bob', 'bob@home'],
  ] as const) {
    repo.write(`${Math.random()}.txt`, '1\n2\n3\n');
    repo.git('add', '--all');
    repo.git('-c', `user.name=${name}`, '-c', `user.email=${email}`, 'commit', '-q', '-m', 'feat: part');
  }
  await open(page, world, [repo]);
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: 'Contributors' }).click();
  const people = page.getByRole('list', { name: 'Contributors' }).getByRole('listitem');
  await expect(people).toHaveCount(2);
  await expect(people.first()).toContainText('Bob');
  await expect(people.first()).toContainText('3 commits');
  await expect(people.first()).toContainText('+9');
  await expect(people.first()).toContainText('and 1 more');
  // Single values can be read with the keyboard as well as with the mouse.
  const chart = page.getByRole('application', { name: /^Commits over time/ });
  await chart.focus();
  await page.keyboard.press('End');
  await expect(chart.getByRole('status')).toContainText('4 commits');
  // No half commits, and no day twice.
  await expect(page.locator('.bars__scale').first().locator('span')).toHaveText(['4', '2', '0']);
  const dates = (await page.locator('.bars__days').first().locator('span').allTextContents()).filter(Boolean);
  expect(new Set(dates).size).toBe(dates.length);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Added lines' }).click();
  await page.getByRole('button', { name: '3 months' }).click();
  await expect(page.getByRole('application', { name: /^Added lines over time/ })).toBeVisible();
  await check(page, `${ui}-people`);
});

test('text that is cut runs through under the mouse, or says itself without motion', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  const subject = `feat: ${'a very long subject that no column can hold '.repeat(5)}`.trim();
  repo.commit(subject);
  await open(page, world, [repo]);
  await page.getByRole('tab', { name: 'History' }).click();
  const text = page.getByRole('list', { name: 'History' }).getByText(subject);
  const style = await text.evaluate((element) => ({
    end: getComputedStyle(element).textOverflow,
    cut: element.scrollWidth > element.clientWidth,
  }));
  expect(style).toEqual({ end: 'ellipsis', cut: true });
  await text.hover();
  await expect.poll(() => text.evaluate((element) => element.scrollLeft)).toBeGreaterThan(20);
  await page.mouse.move(0, 0);
  await expect.poll(() => text.evaluate((element) => element.scrollLeft)).toBe(0);

  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.reload();
  await page.getByRole('tab', { name: 'History' }).click();
  await text.hover();
  await expect(text).toHaveAttribute('title', subject);
  expect(await text.evaluate((element) => element.scrollLeft)).toBe(0);
});

test('parts of the board move up into free places', async ({ page, world }) => {
  const repo = small(world);
  await open(page, world, [repo]);
  const { id } = (await call(page, 'GET', '/projects')).projects[0];
  // A long first column, short ones beside it.
  for (let at = 1; at <= 6; at++) {
    await call(page, 'POST', `/projects/${id}/board/cards`, { title: `Idea ${at}`, note: '', stage: 'idea' });
  }
  await call(page, 'POST', `/projects/${id}/board/cards`, { title: 'Under way', note: '', stage: 'doing' });
  await page.setViewportSize({ width: 1120, height: 860 });
  await page.getByRole('tab', { name: 'Board' }).click();
  const box = async (name: string) => (await page.getByRole('region', { name, exact: true }).boundingBox())!;
  await expect(page.getByRole('region', { name: 'Ideas', exact: true })).toBeVisible();
  await expect.poll(async () => (await box('In progress')).x).toBeGreaterThan(0);
  const [ideas, planned, doing] = [await box('Ideas'), await box('Planned'), await box('In progress')];
  if (planned.y === doing.y) return; // All four fit next to each other.
  // Right below the short one, and not below the end of the long one.
  expect(doing.y).toBeLessThan(ideas.y + ideas.height);
  expect(doing.y - (planned.y + planned.height)).toBeLessThan(24);
});

outsideTest('says whose a repository is and who can see it', async ({ page, world, outside, ui }) => {
  const own = small(world, 'mine');
  own.git('remote', 'add', 'origin', 'https://github.com/OwOTeam/mine.git');
  const other = small(world, 'theirs');
  other.git('remote', 'add', 'origin', 'https://github.com/bob/theirs.git');
  const local = small(world, 'local');
  outside.standings = {
    'OwOTeam/mine': {
      isPrivate: true,
      owner: { __typename: 'Organization', login: 'OwOTeam', viewerCanAdminister: true, viewerIsAMember: true },
    },
    'bob/theirs': {
      isPrivate: false,
      owner: { __typename: 'User', login: 'bob' },
      parent: { nameWithOwner: 'cid/theirs' },
    },
  };
  await open(page, world, [own, other, local]);
  const row = (name: string) => page.getByRole('navigation').getByRole('listitem').filter({ hasText: name });
  await expect(row('mine').getByRole('img', { name: 'Private' })).toHaveCount(0);

  await call(page, 'PUT', '/github/token', { token: 'token' });
  await page.reload();
  await expect(row('mine').getByRole('img', { name: 'Private' })).toBeVisible();
  await expect(row('theirs').getByRole('img', { name: 'Public' })).toBeVisible();
  await expect(row('theirs')).toContainText('External');
  await expect(row('local').getByRole('img', { name: /Private|Public/ })).toHaveCount(0);
  const title = page.locator('.standing');
  await row('mine').getByRole('button').first().click();
  await expect(title).toHaveText(/Private\s*Mine/);
  await row('theirs').getByRole('button').first().click();
  await expect(title).toHaveText(/Public\s*External/);
  // As words, or as a small sign where the window has no room for them.
  await expect(page.locator(':is(.title, .topbar) [title*="Copied from cid/theirs"]:visible').first()).toBeVisible();
  await check(page, `${ui}-standing`);
});

test('code keeps its colours while it is edited', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  const long = `    let text = "${'a long line that needs more room than there is '.repeat(5)}"; // end`;
  repo.write('main.rs', `fn main() {\n${long}\n}\n`);
  repo.write('notes.xyz', 'fn main() {}\n');
  repo.commit('init');
  repo.write('main.rs', `fn main() {\n${long}\n    let count = 42;\n}\n`);
  repo.write('notes.xyz', 'fn other() {}\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'main.rs', exact: false }).first().click();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  const editor = page.locator('.editor');
  await expect(editor.locator('.code-keyword').first()).toHaveText('fn');
  await expect(editor.locator('.code-number')).toHaveText('42');
  // The letters of both layers lie exactly on top of each other.
  const layers = await editor.evaluate((element) => {
    const box = (name: string) => {
      const layer = element.querySelector(name)!;
      const { x, y, width } = layer.getBoundingClientRect();
      const { font, letterSpacing, tabSize, paddingLeft, paddingTop } = getComputedStyle(layer);
      return { x, y, width, font, letterSpacing, tabSize, paddingLeft, paddingTop };
    };
    const field = element.querySelector('textarea')!;
    return {
      colors: box('.editor__colors'),
      field: box('textarea'),
      scrolls: field.scrollWidth > field.clientWidth + 1,
    };
  });
  expect(layers.field).toEqual(layers.colors);
  expect(layers.scrolls).toBe(false);
  await check(page, `${ui}-editor`);

  const field = editor.getByLabel('Lines of the file');
  await field.press('Control+End');
  await field.pressSequentially('// more');
  await expect(editor.locator('.code-comment').last()).toContainText('// more');
  await editor.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => repo.read('main.rs')).toContain('// more');

  // Nobody knows this ending, so it stays plain text.
  await page.getByRole('button', { name: 'notes.xyz' }).first().click();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await expect(editor.locator('.editor__colors')).toContainText('fn other');
  await expect(editor.locator('[class^=code-]')).toHaveCount(0);
});
