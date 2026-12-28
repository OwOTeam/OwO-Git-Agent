import type { Locator, Page } from '@playwright/test';
import { settled } from './checks';
import { talk } from './talks';
import { call, expect, open, openView, test, useModel, type Repo, type World } from './world';

/** Nothing that somebody typed, chose or put in order may get lost on the way. */

const lane = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const card = (place: Locator, title: string) => place.getByRole('listitem').filter({ hasText: title });
const titles = (place: Locator) => place.locator('.card-open');
const find = (page: Page) => page.getByRole('combobox', { name: 'Find cards' });
const field = (page: Page) => page.getByRole('textbox', { name: 'Note an idea' });

const LIST = '# To do\n\n- [ ] [api] Export\n- [ ] [!web] Paging\n- [ ] [api-web] Sort\n';

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('TODO.md', LIST);
  repo.commit('docs: list');
  return repo;
}

async function board(page: Page, world: World, repo: Repo = shop(world)) {
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await expect(field(page)).toBeVisible();
  const { projects } = await call(page, 'GET', '/projects');
  return `/projects/${projects[0].id}/board`;
}

test('the first idea starts below the explanation with just one row for all five stages', async ({ page, world }) => {
  const repo = world.repo('empty');
  repo.write('README.md', 'Shop');
  repo.commit('docs: start');
  await page.setViewportSize({ width: 860, height: 720 });
  await board(page, world, repo);
  const explanation = page.getByText('The board is empty');
  await expect(explanation).toBeVisible();
  const stages = page.locator('[data-tour=board-lanes] > span');
  await expect(stages).toHaveText(['Ideas', 'Planned', 'In progress', 'To review', 'Done']);
  await settled(page);
  expect(new Set(await stages.evaluateAll((items) => items.map((item) => item.getBoundingClientRect().top))).size).toBe(1);
  const heading = (await explanation.boundingBox())!;
  expect((await field(page).boundingBox())!.y).toBeGreaterThan(heading.y + heading.height);
  await expect(page.getByText('Nothing here', { exact: true })).toHaveCount(0);
  await field(page).fill('Gift vouchers');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(card(lane(page, 'Ideas'), 'Gift vouchers')).toBeVisible();
  await expect(stages).toHaveCount(0);
  await expect(page.locator('.lane-title')).toHaveCount(5);
});

test('a narrow board keeps the same places while dragging and the same columns after the drop', async ({ page, world }) => {
  await page.setViewportSize({ width: 860, height: 960 });
  await board(page, world);
  const planned = lane(page, 'Planned');
  await expect(titles(planned)).toHaveCount(3);
  const places = () => page.locator('[data-tour=board-lanes] > * > section').evaluateAll((lanes) =>
    lanes.map((lane) => {
      const { left, top } = lane.getBoundingClientRect();
      return { left, top: top - lane.parentElement!.getBoundingClientRect().top };
    }),
  );
  await settled(page);
  const before = await places();
  const tracks = before.map(({ left }) => left);
  expect(new Set(tracks).size).toBe(3);
  // The next two lanes fit beneath Ideas and In progress, beside the tall Planned lane.
  expect(tracks.slice(3)).toEqual([tracks[0], tracks[2]]);
  await card(planned, 'Export').hover();
  await page.mouse.down();
  const ideas = lane(page, 'Ideas');
  const drop = (await ideas.boundingBox())!;
  await page.mouse.move(drop.x + 24, drop.y + 24, { steps: 6 });
  await page.mouse.move(drop.x + 28, drop.y + 24);
  await expect(lane(page, 'Archive')).toHaveAttribute('data-held', 'true');
  await settled(page);
  expect(await places()).toEqual(before);
  await page.mouse.up();
  await expect(card(ideas, 'Export')).toBeVisible();
  await settled(page);
  expect((await places()).map(({ left }) => left)).toEqual(tracks);
  await page.setViewportSize({ width: 1920, height: 960 });
  await settled(page);
  expect(new Set((await places()).map(({ left }) => left)).size).toBe(5);
});

test('the name, count and add button stay in sight down a long lane', async ({ page, world }) => {
  const repo = shop(world);
  repo.write('TODO.md', Array.from({ length: 15 }, (_, at) => `- [ ] Task ${String.fromCharCode(65 + at)}\n`).join(''));
  repo.commit('docs: more');
  await page.setViewportSize({ width: 860, height: 720 });
  await board(page, world, repo);
  const planned = lane(page, 'Planned');
  await expect(titles(planned)).toHaveCount(12);
  await titles(planned).nth(10).evaluate((title) => title.scrollIntoView({ block: 'center' }));
  await settled(page);
  expect((await planned.boundingBox())!.y).toBeLessThan(0);
  await expect(planned.getByRole('heading', { name: 'Planned 15' })).toBeInViewport({ ratio: 1 });
  const gap = await planned.locator('.lane-title').evaluate((heading) => {
    const pane = heading.closest('.pane, .content')!;
    return heading.getBoundingClientRect().top - pane.getBoundingClientRect().top;
  });
  expect(Math.abs(gap)).toBeLessThanOrEqual(1);
  const add = planned.getByRole('button', { name: 'Add to “Planned”' });
  await expect(add).toBeInViewport({ ratio: 1 });
  await add.click();
  await expect(field(page)).toBeFocused();
  await expect(page.getByLabel('Column', { exact: true })).toHaveValue('planned');
});

test('what was typed into a card is saved before it moves into a file', async ({ page, world }) => {
  const base = await board(page, world);
  await call(page, 'POST', `${base}/cards`, { title: 'Import', note: '', stage: 'doing' });
  await page.reload();
  await openView(page, 'Board');
  await card(lane(page, 'In progress'), 'Import').locator('.card-open').click();
  const window = page.getByRole('dialog', { name: 'Card' });
  await window.getByRole('textbox', { name: 'Title' }).fill('Import from a file');
  await window.getByRole('button', { name: 'Move to a project file…' }).click();
  const move = page.getByRole('dialog', { name: 'Move to a project file' });
  await expect(move.getByRole('listitem').filter({ hasText: 'Import from a file' }).getByRole('checkbox')).toBeChecked();
  await page.keyboard.press('Escape');
  await expect(card(lane(page, 'In progress'), 'Import from a file')).toBeVisible();
});

test('deciding against a card keeps its new labels, and saving nothing changes nothing', async ({ page, world }) => {
  const base = await board(page, world);
  await card(lane(page, 'Planned'), 'Export').locator('.card-open').click();
  const window = page.getByRole('dialog', { name: 'Card' });
  await window.getByRole('button', { name: 'Save' }).click();
  await expect(window).toBeHidden();
  const edited = async () => (await call(page, 'GET', base)).cards.filter((one: { edited: boolean }) => one.edited).length;
  expect(await edited()).toBe(0);

  await card(lane(page, 'Planned'), 'Export').locator('.card-open').click();
  await window.getByLabel('Add a label').fill('money');
  await window.getByLabel('Add a label').press('Enter');
  await window.getByRole('button', { name: 'Decide against it' }).click();
  // The card is from a file, so it asks where the label belongs.
  const where = page.getByRole('dialog').filter({ hasText: 'Write the labels into the file, too?' });
  await where.getByRole('radio', { name: 'Only keep them on the board' }).check();
  await where.getByRole('button', { name: 'Save' }).click();
  await expect(window).toBeHidden();
  const { cards } = await call(page, 'GET', base);
  const found = cards.find(({ title }: { title: string }) => title === 'Export');
  expect([found.stage, found.labels]).toEqual(['dropped', ['api', 'money']]);
});

test('Enter before the preview still commits, if the user wants that', async ({ page, world }) => {
  const repo = shop(world);
  await board(page, world, repo);
  await page.getByRole('combobox', { name: 'Keep it in' }).selectOption('Project file');
  await page.getByRole('checkbox', { name: 'Commit right after adding' }).check();
  await expect(page.getByRole('region', { name: 'Project file' })).toContainText('Branch main');
  await page.route('**/board/tasks/preview', async (route) => {
    await new Promise((done) => setTimeout(done, 800));
    await route.continue();
  });
  await field(page).fill('Import');
  await field(page).press('Enter');
  await page.getByRole('dialog', { name: 'Commit TODO.md?' }).getByRole('button', { name: 'Commit' }).click();
  await expect.poll(() => repo.git('log', '--format=%s', '-1', '--', 'TODO.md')).toContain('Import');
});

test('the board beside a conversation can do the same', async ({ page, world, model }) => {
  const repo = shop(world);
  talk(world, repo, 'a', { title: 'Broken off', request: 'Add the vouchers', refused: 'rate_limit', rested: true });
  await page.setViewportSize({ width: 1360, height: 860 });
  await board(page, world, repo);
  await useModel(page, model);
  await openView(page, 'Board');
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(page.getByLabel('Your question')).toBeInViewport();
  await find(page).fill('vouchers');
  await page.getByRole('button', { name: '1 more in the trash' }).click();
  await expect(page.getByRole('dialog', { name: 'Trash' })).toContainText('Add the vouchers');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Note it as a new card' }).click();
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveValue('vouchers');
});

test('typed conditions go one by one, and a search that fails ends', async ({ page, world }) => {
  const repo = shop(world);
  talk(world, repo, 'a', { title: 'Vouchers', request: 'Add the vouchers', reply: 'Done.' });
  await board(page, world, repo);
  const planned = lane(page, 'Planned');
  await find(page).fill('label:api label:web');
  await expect(titles(planned)).toHaveText(['Sort']);
  // The label on the card takes away its own condition, and leaves the other.
  await card(planned, 'Sort').getByRole('button', { name: /api/ }).click();
  await expect(find(page)).toHaveValue('label:web');
  await expect(titles(planned)).toHaveCount(2);
  await page.getByRole('button', { name: 'Remove “Label: web”' }).click();
  await expect(titles(planned)).toHaveCount(3);

  await page.route('**/board/mentions**', (route) => route.abort());
  await find(page).fill('sort');
  await page.getByRole('checkbox', { name: 'Search what was said, too' }).check();
  await expect(page.getByText('Searching the conversations…')).toBeVisible();
  await expect(page.getByText('Searching the conversations…')).toHaveCount(0);
});

test('an own order that a move replaces can be brought back', async ({ page, world }) => {
  const base = await board(page, world);
  const planned = lane(page, 'Planned');
  const order = page.getByRole('combobox', { name: 'Order' });
  await order.selectOption('mine');
  await titles(planned).filter({ hasText: 'Sort' }).focus();
  await page.keyboard.press('Alt+ArrowUp');
  await expect(titles(planned).nth(1)).toHaveText('Sort');
  const own = await titles(planned).allTextContents();

  await order.selectOption('weight');
  // “Paging” is the first in both orders, so it does not say whether the board has followed.
  await expect(order).toHaveValue('weight');
  await expect(titles(planned).first()).toHaveText('Paging');
  await titles(planned).first().focus();
  await page.keyboard.press('Alt+ArrowDown');
  await expect(page.getByText('It replaces the one you made earlier')).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(order).toHaveValue('weight');
  await order.selectOption('mine');
  await expect(titles(planned)).toHaveText(own);

  // A move that did not work is not read out as one. The words from before stay.
  await page.route(`**${base}/cards/*/place`, (route) => route.abort());
  await titles(planned).nth(1).focus();
  await page.keyboard.press('Alt+ArrowDown');
  await expect(page.getByRole('alert').first()).toBeVisible();
  await expect(page.getByText(/is now 3 of 3/)).toHaveCount(0);
});

test('a card that leaves the visible part of its column stays in sight', async ({ page, world }) => {
  const repo = shop(world);
  repo.write('TODO.md', Array.from({ length: 15 }, (_, at) => `- [ ] Task ${String.fromCharCode(65 + at)}\n`).join(''));
  repo.commit('docs: more');
  await board(page, world, repo);
  const planned = lane(page, 'Planned');
  await expect(titles(planned)).toHaveCount(12);
  const last = titles(planned).filter({ hasText: 'Task L' });
  await last.focus();
  await page.keyboard.press('Alt+ArrowDown');
  await expect(titles(planned).nth(12)).toHaveText('Task L');
  await expect(last).toBeFocused();
});
