import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, openView, test, type World } from './world';

const LIST = '# To do\n\n- [ ] Export as a spreadsheet\n  - [ ] choose the columns\n- [ ] [WIP-api] Paging\n- [x] Sort by name\n';

function planned(world: World) {
  const repo = world.repo('shop');
  repo.write('docs/TODO.md', LIST);
  repo.write('PLAN.md', '# Next year\n\nFaster and nicer.\n');
  repo.write('docs/plans/window.md', '# A window of its own\n\n- [x] Draw it\n- [x] Move it\n- [ ] Close it\n');
  repo.commit('docs: plans');
  return repo;
}

const lane = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const card = (place: Locator, title: string) => place.getByRole('listitem').filter({ hasText: title });

test('shows plans and lists of the project, and ticks a box when asked to', async ({ page, world, ui }) => {
  const repo = planned(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await expect(card(lane(page, 'Planned'), 'Export as a spreadsheet')).toContainText('Project file · 1 step open · TODO.md');
  await expect(card(lane(page, 'In progress'), 'Paging')).toContainText('api');
  await expect(card(lane(page, 'Done'), 'Sort by name')).toBeVisible();
  // Nobody can tell how far a plan without boxes is, so the user says it.
  const waiting = lane(page, 'To be sorted');
  await expect(card(waiting, 'Next year')).toBeVisible();
  await expect(page.getByText('A window of its own')).toHaveCount(0);
  await check(page, `${ui}-papers`);
  await card(waiting, 'Next year').dragTo(lane(page, 'In progress'));
  await expect(card(lane(page, 'In progress'), 'Next year')).toBeVisible();
  // It can go back, by dragging and from the menu. Empty, the place is narrow.
  await expect(waiting).toContainText('Drag it back here');
  await check(page, `${ui}-papers-sorted`);
  await card(lane(page, 'In progress'), 'Next year').dragTo(waiting);
  await expect(card(waiting, 'Next year')).toBeVisible();
  await card(waiting, 'Next year').dragTo(lane(page, 'In progress'));
  await card(lane(page, 'In progress'), 'Next year').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to “To be sorted”' }).click();
  await expect(card(waiting, 'Next year')).toBeVisible();
  await page.reload();
  await openView(page, 'Board');
  await expect(card(waiting, 'Next year')).toBeVisible();
  // Only plans in files belong there.
  await page.getByRole('textbox', { name: 'Note an idea' }).fill('By hand');
  await page.keyboard.press('Enter');
  const byHand = card(lane(page, 'Ideas'), 'By hand');
  await expect(byHand).toBeVisible();
  await byHand.dragTo(waiting);
  await expect(byHand).toBeVisible();
  expect(repo.read('PLAN.md')).toBe('# Next year\n\nFaster and nicer.\n');

  await page.getByRole('button', { name: 'Plan files' }).click();
  await page.getByRole('checkbox', { name: 'docs/plans/window.md' }).check();
  await check(page, `${ui}-papers-choice`);
  await page.keyboard.press('Escape');
  const plan = card(lane(page, 'In progress'), 'A window of its own');
  await expect(plan).toContainText('2 of 3 steps done · window.md');
  await expect(plan.getByRole('meter')).toHaveAttribute('aria-valuenow', '2');

  // Moving a card changes no file by itself.
  const exported = card(lane(page, 'Planned'), 'Export as a spreadsheet');
  await exported.dragTo(lane(page, 'Done'));
  const question = page.getByRole('dialog').filter({ hasText: 'Tick the box in the file, too?' });
  await expect(question).toContainText('docs/TODO.md, line 3');
  await check(page, `${ui}-papers-tick`);
  await question.getByRole('button', { name: 'Cancel' }).click();
  await expect(exported).toBeVisible();
  expect(repo.read('docs/TODO.md')).toBe(LIST);

  await exported.dragTo(lane(page, 'Done'));
  await question.getByRole('button', { name: 'Move', exact: true }).click();
  await expect(card(lane(page, 'Done'), 'Export as a spreadsheet')).toBeVisible();
  expect(repo.read('docs/TODO.md')).toBe(LIST.replace('- [ ] Export', '- [x] Export'));
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(exported).toBeVisible();
  expect(repo.read('docs/TODO.md')).toBe(LIST);

  await exported.dragTo(lane(page, 'Done'));
  await question.getByRole('radio', { name: 'Only move the card' }).check();
  await question.getByRole('button', { name: 'Move', exact: true }).click();
  await expect(card(lane(page, 'Done'), 'Export as a spreadsheet')).toBeVisible();
  expect(repo.read('docs/TODO.md')).toBe(LIST);

  // The card says where it comes from, and leads there.
  await plan.getByRole('button').click();
  const details = page.getByRole('dialog').filter({ hasText: 'Where it is kept' });
  await expect(details).toContainText('Close it');
  await check(page, `${ui}-papers-card`);
  await details.getByRole('button', { name: 'Open the file' }).click();
  await expect(page.getByRole('heading', { name: /window\.md/ }).first()).toBeVisible();
});

test('undo means the same line, also if it got another mark meanwhile', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('TODO.md', '- [ ] Tests\n- [ ] Tests\n');
  repo.commit('docs: plans');
  await open(page, world, [repo]);
  await openView(page, 'Board');
  const planned = card(lane(page, 'Planned'), 'Tests');
  await expect(planned).toHaveCount(2);
  // The second line has the id of the first card now, and the board does not know it yet.
  repo.write('TODO.md', '- [ ] [WIP] Tests\n- [ ] Tests\n');
  await planned.first().dragTo(lane(page, 'Done'));
  const question = page.getByRole('dialog').filter({ hasText: 'Tick the box in the file, too?' });
  await expect(question).toContainText('TODO.md, line 1');
  await question.getByRole('button', { name: 'Move', exact: true }).click();
  await expect(card(lane(page, 'Done'), 'Tests')).toHaveCount(1);
  expect(repo.read('TODO.md')).toBe('- [x] [WIP] Tests\n- [ ] Tests\n');
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(card(lane(page, 'Done'), 'Tests')).toHaveCount(0);
  expect(repo.read('TODO.md')).toBe('- [ ] [WIP] Tests\n- [ ] Tests\n');

  // Another window has read two other marks. This one cannot say any more which line it means.
  const { projects } = await call(page, 'GET', '/projects');
  for (const text of ['- [ ] [review] Tests\n- [ ] Tests\n', '- [ ] [review] Tests\n- [ ] [api] Tests\n']) {
    repo.write('TODO.md', text);
    await call(page, 'POST', `/projects/${projects[0].id}/board/scan`, { above: null, files: null });
  }
  await card(lane(page, 'In progress'), 'Tests').dragTo(lane(page, 'Done'));
  await question.getByRole('button', { name: 'Move', exact: true }).click();
  await expect(page.getByText('The file changed in the meantime').first()).toBeVisible();
  // The board is a new one, and the user decides again.
  await expect(card(lane(page, 'In progress'), 'Tests')).toHaveCount(0);
  await expect(card(lane(page, 'Planned'), 'Tests')).toContainText('api');
  expect(repo.read('TODO.md')).toBe('- [ ] [review] Tests\n- [ ] [api] Tests\n');
});

test('saving in the window of a card means the line that it shows', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('TODO.md', '- [ ] Tests\n- [ ] Tests\n');
  repo.commit('docs: plans');
  await open(page, world, [repo]);
  await openView(page, 'Board');
  const planned = card(lane(page, 'Planned'), 'Tests');
  await expect(planned).toHaveCount(2);
  await planned.first().getByRole('button', { name: 'Tests' }).first().click();
  const details = page.getByRole('dialog').filter({ hasText: 'Where it is kept' });
  await details.getByRole('textbox', { name: 'Title' }).fill('The first tests');
  // Another window has read the mark. Saving means the line that this window shows.
  repo.write('TODO.md', '- [ ] [WIP] Tests\n- [ ] Tests\n');
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'POST', `/projects/${projects[0].id}/board/scan`, { above: null, files: null });
  await details.getByRole('button', { name: 'Save' }).click();
  await expect(details).toHaveCount(0);
  const board = await call(page, 'GET', `/projects/${projects[0].id}/board`);
  const renamed = board.cards.find((one: { title: string }) => one.title === 'The first tests');
  expect(renamed.file.line).toBe(1);
});

test('a plan never goes to a model', async ({ page, world, model }) => {
  const repo = planned(world);
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', '/providers/custom', { base_url: model.url, model: 'large', key: null });
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), default_provider: 'custom', read_claude: true });
  const board = await call(page, 'POST', `/projects/${projects[0].id}/board/scan`, { above: null, files: null });
  const mine = board.cards.find((one: { title: string }) => one.title === 'Paging');
  await call(page, 'PUT', `/projects/${projects[0].id}/board/cards/${mine.id}`, { title: 'Paging', note: 'by hand', stage: 'planned' });
  await call(page, 'POST', `/projects/${projects[0].id}/assist/board`, { language: 'en' }).catch(() => undefined);
  expect(model.requests.join('\n')).not.toMatch(/Paging|spreadsheet|Next year/);
});

test('the empty place to put plans back fits into a narrow window', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('TODO.md', '- [ ] Export as a spreadsheet\n');
  repo.commit('docs: list');
  await page.setViewportSize({ width: 320, height: 720 });
  await open(page, world, [repo]);
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language: 'de' });
  await page.reload();
  await openView(page, 'Board');
  await expect(lane(page, 'Noch einzuordnen')).toContainText('Zieh ihn hierher zurück');
  // The field for a new idea keeps its own line.
  const field = await page.getByRole('textbox', { name: 'Idee notieren' }).boundingBox();
  expect(field!.width).toBeGreaterThan(200);
  await check(page, `${ui}-papers-narrow`);
});
