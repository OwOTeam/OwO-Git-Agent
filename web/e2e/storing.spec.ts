import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { hosted, signedIn } from './hub';
import { test, type Outside } from './outside';
import { call, expect, open, openView, speak, type Repo, type World } from './world';

const lane = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const card = (place: Locator, title: string) => place.getByRole('listitem').filter({ hasText: title });
const field = (page: Page) => page.getByRole('textbox', { name: 'Note an idea' });
const add = (page: Page) => page.getByRole('button', { name: 'Add', exact: true });
const panel = (page: Page) => page.getByRole('region', { name: 'Project file' });
const where = (page: Page) => page.getByRole('combobox', { name: 'Keep it in' });

const LIST = '# To do\n\n## Next\n\n- [ ] Export as a spreadsheet\n- [x] Sort by name\n';

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('TODO.md', LIST);
  repo.write('shop.txt', 'open\n');
  repo.commit('docs: list');
  return repo;
}

async function board(page: Page, world: World, repo: Repo) {
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await expect(field(page)).toBeVisible();
}

/** Notes cards that only the program has. */
async function note(page: Page, ...titles: [title: string, note?: string][]) {
  const { projects } = await call(page, 'GET', '/projects');
  for (const [title, words = ''] of titles) {
    await call(page, 'POST', `/projects/${projects[0].id}/board/cards`, { title, note: words, stage: 'doing' });
  }
  await page.reload();
  await openView(page, 'Board');
  await expect(card(lane(page, 'In progress'), titles[0]![0])).toBeVisible();
}

test('a new task goes into the file of the project if the user wants it there', async ({ page, world, ui }) => {
  const repo = shop(world);
  repo.write('shop.txt', 'closed\n');
  repo.git('add', 'shop.txt');
  await board(page, world, repo);
  // At first, everything stays in the program, and nothing about files is in the way.
  await expect(where(page)).toHaveValue('program');
  await expect(panel(page)).toHaveCount(0);
  await field(page).fill('Only for me');
  await add(page).click();
  await expect(card(lane(page, 'Ideas'), 'Only for me')).toContainText('This program');
  expect(repo.read('TODO.md')).toBe(LIST);

  await where(page).selectOption('Project file');
  const now = panel(page).getByRole('checkbox', { name: 'Commit right after adding' });
  await expect(now).not.toBeChecked();
  await expect(panel(page)).toContainText('Branch main');
  await field(page).fill('[!api] Import');
  await expect(panel(page)).toContainText('Line 6, below “Next”');
  await expect(panel(page).getByLabel('What is added')).toHaveText('- [ ] [!api] Import');
  await check(page, `${ui}-storing`);
  await add(page).click();
  await expect(page.getByText('Written into TODO.md')).toBeVisible();
  const first = LIST.replace('- [x] Sort', '- [ ] [!api] Import\n- [x] Sort');
  expect(repo.read('TODO.md')).toBe(first);
  await expect(card(lane(page, 'Ideas'), 'Import')).toContainText('Project file');

  // The same thing again: it leads to the card instead.
  await field(page).fill('import');
  await expect(panel(page)).toContainText('Line 6 already has “Import”');
  await expect(add(page)).toBeDisabled();
  await panel(page).getByRole('button', { name: 'Open' }).click();
  await expect(page.getByRole('dialog')).toContainText('Line 6');
  await page.keyboard.press('Escape');

  // Committing: what else is in the file is shown, and cancelling keeps what is written.
  await now.check();
  await field(page).fill('Print');
  await expect(panel(page)).toContainText('They will be committed, too.');
  await panel(page).getByText('Show these changes').click();
  await expect(panel(page)).toContainText('[!api] Import');
  await check(page, `${ui}-storing-commit`);
  await panel(page).getByRole('textbox', { name: 'Commit message' }).fill('docs: two tasks');
  await add(page).click();
  const question = page.getByRole('dialog', { name: 'Commit TODO.md?' });
  await expect(question).toContainText('docs: two tasks');
  await check(page, `${ui}-storing-question`);
  await question.getByRole('button', { name: 'Cancel' }).click();
  const waiting = page.getByText('Written into TODO.md, not committed yet');
  await expect(waiting).toBeVisible();
  const both = first.replace('- [x] Sort', '- [ ] Print\n- [x] Sort');
  expect(repo.read('TODO.md')).toBe(both);
  expect(repo.git('log', '-1', '--format=%s')).toBe('docs: list');
  await page.getByRole('button', { name: 'Commit', exact: true }).last().click();
  await question.getByRole('button', { name: 'Commit', exact: true }).click();
  await expect(page.getByText('TODO.md is committed')).toBeVisible();
  expect(repo.git('show', '--format=%s', '--name-only').split('\n').filter(Boolean)).toEqual(['docs: two tasks', 'TODO.md']);
  expect(repo.git('status', '--porcelain')).toBe('M  shop.txt');

  // Remembered for this project.
  await page.reload();
  await openView(page, 'Board');
  await expect(where(page)).toHaveValue('file');
  await expect(now).toBeChecked();
  await expect(card(lane(page, 'Ideas'), 'Print')).toHaveCount(1);
});

test('own cards move into the file, and nothing is there twice', async ({ page, world, ui }) => {
  const repo = shop(world);
  await board(page, world, repo);
  await note(page, ['Import', 'From two places'], ['export as a spreadsheet', 'With totals'], ['Clean up']);
  const doing = lane(page, 'In progress');
  await card(doing, 'Import').locator('.card-open').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to a project file…' }).click();
  const window = page.getByRole('dialog', { name: 'Move to a project file' });
  const row = (title: string) => window.getByRole('listitem').filter({ hasText: title });
  await expect(row('Import').getByRole('checkbox')).toBeChecked();
  await row('export as').getByRole('checkbox').check();
  await expect(row('export as')).toContainText('Line 5 already has “Export as a spreadsheet”');
  await expect(row('export as')).toContainText('Merging loses the note');
  // Merging is up to the user.
  await expect(window.getByRole('button', { name: 'Move 1 card' })).toBeEnabled();
  await check(page, `${ui}-storing-move`);
  await row('export as').getByRole('checkbox', { name: 'Merge it into that one' }).check();
  await window.getByRole('button', { name: 'Move 2 cards' }).click();
  await expect(window).toBeHidden();
  const list = LIST.replace('- [x] Sort', '- [ ] **Import**: From two places\n- [x] Sort');
  expect(repo.read('TODO.md')).toBe(list);
  for (const title of ['Import', 'Export as a spreadsheet']) {
    await expect(card(doing, title)).toHaveCount(1);
    await expect(card(doing, title)).toContainText('Project file');
  }
  await page.getByRole('button', { name: 'Read again' }).click();
  await expect(page.getByRole('button', { name: 'Read again' })).toBeEnabled();
  await expect(doing.locator('.card-open')).toHaveCount(3);
  await expect(card(lane(page, 'Planned'), 'Export')).toHaveCount(0);

  // The one that stays says where it is.
  await card(doing, 'Clean up').locator('.card-open').click();
  const details = page.getByRole('dialog');
  await expect(details).toContainText(/boards.[\w-]+\.json/);
  await check(page, `${ui}-storing-card`);
  await details.getByRole('button', { name: 'Move to a project file…' }).click();
  await expect(row('Clean up').getByRole('checkbox')).toBeChecked();
});

test('a task on another branch is not lost', async ({ page, world, ui }) => {
  const repo = shop(world);
  repo.git('switch', '-q', '-c', 'work');
  await board(page, world, repo);
  await where(page).selectOption('Project file');
  await field(page).fill('Import');
  await expect(panel(page)).toContainText('Branch work');
  await add(page).click();
  const written = card(lane(page, 'Ideas'), 'Import');
  await expect(written).toBeVisible();
  repo.commit('docs: import');
  repo.git('switch', '-q', 'main');
  await page.getByRole('button', { name: 'Read again' }).click();
  await expect(page.getByText('1 more task is in TODO.md on the branch work.')).toBeVisible();
  await expect(written).toHaveCount(0);
  await check(page, `${ui}-storing-away`);
  repo.git('switch', '-q', 'work');
  await page.getByRole('button', { name: 'Read again' }).click();
  await expect(written).toBeVisible();
  await expect(page.getByText('1 more task is in')).toHaveCount(0);
});

function publicShop(world: World, outside: Outside) {
  signedIn(world);
  outside.standings['ann/shop'] = { isPrivate: false, owner: { __typename: 'User', login: 'ann' } };
  hosted(world, 'shop');
  const repo = world.repo('shop');
  repo.write('.gitignore', '/TODO.md\n');
  repo.commit('chore: ignore');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  return repo;
}

test('the user says where a new file goes, and is told who can read it', async ({ page, world, outside, ui }) => {
  const repo = publicShop(world, outside);
  await board(page, world, repo);
  await where(page).selectOption('Project file');
  await field(page).fill('Import');
  await expect(panel(page)).toContainText('A new one will be created');
  await expect(panel(page)).toContainText('Public repository');
  await expect(add(page)).toBeDisabled();
  await check(page, `${ui}-storing-new`);
  const file = panel(page).getByRole('combobox', { name: 'Where to create it' });
  // Git ignores this one, so it cannot be committed.
  await file.selectOption('TODO.md');
  await expect(panel(page)).toContainText('Git ignores this file');
  await file.selectOption('docs/TODO.md');
  await expect(panel(page).getByLabel('What is added')).toHaveText('# TODO\n\n- [ ] Import');
  await add(page).click();
  await expect(card(lane(page, 'Ideas'), 'Import')).toContainText('Project file');
  expect(repo.read('docs/TODO.md')).toBe('# TODO\n\n- [ ] Import\n');
});

const LOOKS = [
  { language: 'zh-CN', scheme: 'light', width: 320, tab: '看板', option: '写进项目文件', field: '记下一个想法', move: '移到项目文件…' },
  { language: 'de', scheme: 'dark', width: 860, tab: 'Board', option: 'Projektdatei', field: 'Idee notieren', move: 'In eine Projektdatei verschieben…' },
  { language: 'en', scheme: 'dark', width: 1360, tab: 'Board', option: 'Project file', field: 'Note an idea', move: 'Move to a project file…' },
] as const;

for (const look of LOOKS) {
  const { language, scheme, width, tab } = look;
  test(`storing looks right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    repo.write('docs/TODO.md', '- [ ] Something else\n');
    repo.commit('docs: more');
    repo.write('TODO.md', `${LIST}- [ ] Not committed yet\n`);
    await board(page, world, repo);
    await note(page, ['Import', 'From two places'], ['Export as a spreadsheet', 'With totals']);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, tab);
    await page.locator('.capture-line select').last().selectOption(look.option);
    await page.getByRole('textbox', { name: look.field }).fill('Give customers a list of everything they have ordered this year');
    await page.locator('.store input[type=checkbox]').check();
    await expect(page.locator('.store__lines')).toBeVisible();
    await check(page, `${ui}-storing-${language}`);
    await page.locator('.card-open').filter({ hasText: 'Import' }).click({ button: 'right' });
    await page.getByRole('menuitem', { name: look.move }).click();
    const window = page.getByRole('dialog');
    await window.getByRole('checkbox', { name: /Export/ }).check();
    await expect(window.locator('.store__merge')).toBeVisible();
    await check(page, `${ui}-storing-${language}-move`);
  });
}
