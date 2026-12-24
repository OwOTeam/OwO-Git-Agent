import type { Page } from '@playwright/test';
import { check } from './checks';
import { talk } from './talks';
import { call, expect, open, test, useModel, type Repo, type World, openView } from './world';

const lane = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const card = (page: Page, name: string, title: string) =>
  lane(page, name).getByRole('button', { name: new RegExp(`^${title}`) });

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  return repo;
}

/** A project with some history: finished, under way, resting and left open. */
function talks(world: World, repo: Repo) {
  talk(world, repo, 'a', {
    title: '[done] User list',
    request: 'Sort the user list by last login',
    reply: 'Sorted.\n\n## Not done yet\n- **Export the user list as a spreadsheet**: needs a decision about the columns\n- Remember the chosen order\n',
  });
  talk(world, repo, 'b', {
    title: '[WIP] Single sign-on for customers',
    request: 'Let customers sign in with their own accounts',
    steps: { 'Write the endpoint': true, 'Build the form': false, 'Test it with two providers': false },
    day: '2026-12-12',
  });
  talk(world, repo, 'c', { title: '[paused-undone] Mail service', request: 'Send mails through a queue', reply: 'Here is a plan.' });
}

async function openBoard(page: Page, name = 'Board') {
  await openView(page, name);
  await expect(page.locator('.board')).toBeVisible();
}

test('conversations become a board that remembers what the user decides', async ({ page, world }) => {
  const repo = shop(world);
  talks(world, repo);
  await open(page, world, [repo]);
  await openBoard(page);
  await expect(page.getByText(/^3 conversations read/)).toBeVisible();
  await expect(card(page, 'Done', 'User list')).toBeVisible();
  await expect(card(page, 'In progress', 'Single sign-on for customers')).toContainText('2 steps open');
  await expect(card(page, 'Planned', 'Mail service')).toContainText('Paused');
  await expect(card(page, 'Ideas', 'Remember the chosen order')).toContainText('The agent said this was not done');

  // The source is one click away, with the words it is based on.
  await card(page, 'Ideas', 'Export the user list as a spreadsheet').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('needs a decision about the columns');
  await expect(dialog.getByText('[done] User list')).toBeVisible();
  await dialog.getByLabel('Status').selectOption('planned');
  await dialog.getByLabel('Notes').fill('Name and last login are enough');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog).toBeHidden();
  await expect(card(page, 'Planned', 'Export the user list')).toContainText('Name and last login');

  // Decided against, with a way back.
  await card(page, 'Ideas', 'Remember the chosen order').click();
  await dialog.getByRole('button', { name: 'Decide against it' }).click();
  await expect(card(page, 'Ideas', 'Remember the chosen order')).toBeHidden();
  await expect(page.getByText('Decided against 1')).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(card(page, 'Ideas', 'Remember the chosen order')).toBeVisible();

  // Reading again keeps the decision, and new work moves the rest.
  talk(world, repo, 'd', { title: '[done] Order', request: 'Remember the chosen order of the list', reply: 'Done.', day: '2026-12-20' });
  await page.getByRole('button', { name: 'Read conversations' }).click();
  await expect(card(page, 'Done', 'Order')).toBeVisible();
  await page.reload();
  await openBoard(page);
  await expect(card(page, 'Planned', 'Export the user list')).toBeVisible();
});

test('a new idea says when it is not new', async ({ page, world }) => {
  const repo = shop(world);
  talks(world, repo);
  await open(page, world, [repo]);
  await openBoard(page);
  await expect(card(page, 'Done', 'User list')).toBeVisible();
  const input = page.getByLabel('Note an idea');
  await input.fill('user list sorted by the last login');
  await expect(page.getByText('Something like this came up before')).toBeVisible();
  await expect(page.getByText(/Asked in “\[done\] User list”/)).toBeVisible();
  await input.fill('Print shipping labels');
  await expect(page.getByText('Something like this came up before')).toBeHidden();
  await input.press('Enter');
  await expect(card(page, 'Ideas', 'Print shipping labels')).toContainText('Noted by you');
  await expect(input).toHaveValue('');

  // With the mouse it can be dragged, otherwise the dialog moves it.
  await card(page, 'Ideas', 'Print shipping labels').dragTo(lane(page, 'In progress'));
  await expect(card(page, 'In progress', 'Print shipping labels')).toBeVisible();
  await card(page, 'In progress', 'Print shipping labels').click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(card(page, 'In progress', 'Print shipping labels')).toBeHidden();
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(card(page, 'In progress', 'Print shipping labels')).toBeVisible();
});

test('a model tidies up and can be undone', async ({ page, world, model }) => {
  const repo = shop(world);
  talks(world, repo);
  await open(page, world, [repo]);
  await useModel(page, model);
  await openBoard(page);
  await expect(card(page, 'Done', 'User list')).toBeVisible();
  const board = await call(page, 'GET', `/projects/${(await call(page, 'GET', '/projects')).projects[0].id}/board`);
  expect(board.cards).toHaveLength(5);
  model.reply = JSON.stringify({
    overview: 'Sign-in is under way. The export of the user list still needs a decision.',
    cards: [{ title: 'Finish the user list', note: 'Export and order.', stage: 'planned', conversations: [2], replaces: [1, 2] }],
  });
  await page.getByRole('button', { name: 'Tidy up with AI' }).click();
  await expect(page.getByText('Sign-in is under way.')).toBeVisible();
  await expect(card(page, 'Planned', 'Finish the user list')).toContainText('AI, please check');
  expect(model.requests.at(-1)).toContain('Sort the user list by last login');
  await page.getByRole('button', { name: 'Undo AI changes' }).click();
  await expect(page.getByText('Finish the user list')).toBeHidden();
  await expect(page.locator('.board').getByRole('listitem')).toHaveCount(5);
});

test('without conversations it explains itself', async ({ page, world, ui }) => {
  await open(page, world, [shop(world)]);
  await openBoard(page);
  await expect(page.getByText('No conversations about this project yet')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Tidy up with AI' })).toBeDisabled();
  await check(page, `${ui}-board-empty`);
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360, tab: 'Board', done: 'Done' },
  { language: 'zh-CN', scheme: 'dark', width: 1360, tab: '看板', done: '完成' },
  { language: 'zh-CN', scheme: 'light', width: 1100, tab: '看板', done: '完成' },
  { language: 'de', scheme: 'dark', width: 768, tab: 'Board', done: 'Erledigt' },
  { language: 'de', scheme: 'light', width: 390, tab: 'Board', done: 'Erledigt' },
  { language: 'zh-CN', scheme: 'light', width: 320, tab: '看板', done: '完成' },
] as const;

for (const look of LOOKS) {
  const name = `${look.language}-${look.scheme}-${look.width}`;
  test(`the board looks right: ${name}`, async ({ page, world, model, ui }) => {
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: look.width, height: 860 });
    const repo = shop(world);
    talks(world, repo);
    talk(world, repo, 'e', { title: '[done] Export the user list as a spreadsheet file', request: 'Export the user list', reply: 'Done.', day: '2026-12-08' });
    await open(page, world, [repo]);
    await useModel(page, model);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language: look.language });
    await page.reload();
    await openBoard(page, look.tab);
    await expect(card(page, look.done, 'User list')).toBeVisible();
    await page.locator('form input').first().fill('Sort the user list by last login');
    await expect(page.locator('form [role=status] li').first()).toBeVisible();
    await check(page, `${ui}-board-${name}-1`);
    model.reply = JSON.stringify({
      overview: 'Sign-in is under way and has two open steps. The export of the user list still needs a decision about its columns.',
      cards: [{ title: 'Finish the user list', note: 'Export as a spreadsheet and remember the order.', stage: 'planned', conversations: [1], replaces: [1, 2] }],
    });
    await page.locator('form input').first().fill('');
    await page.getByRole('button', { name: /^(Tidy up with AI|用 AI 归纳|Mit KI ordnen)$/ }).click();
    await expect(page.getByText('Sign-in is under way')).toBeVisible();
    await check(page, `${ui}-board-${name}-2-ai`);
    await page.getByRole('button', { name: 'Finish the user list' }).click();
    await expect(page.getByRole('dialog')).toBeVisible();
    await check(page, `${ui}-board-${name}-3-card`);
  });
}

test('asks before it reads conversations, and says whose they are', async ({ page, world, ui }) => {
  const repo = shop(world);
  talks(world, repo);
  await open(page, world, [repo]);
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, read_claude: null, read_codex: null });
  await page.reload();
  await openBoard(page);
  await expect(page.getByText('Sort your conversations onto the board?')).toBeVisible();
  await expect(page.locator('.talk-sources')).toContainText('3 conversations');
  await expect(page.locator('.talk-sources')).toContainText('agents/claude/projects');
  await expect(card(page, 'Done', 'User list')).toHaveCount(0);
  await check(page, `${ui}-board-question`);
  await page.getByRole('button', { name: 'Allow', exact: true }).click();
  await expect(card(page, 'Done', 'User list')).toBeVisible();
  await expect(page.getByText('from Claude', { exact: true })).toBeVisible();

  // The answer can be changed at any time.
  await page.getByRole('button', { name: 'Change', exact: true }).click();
  const choice = page.getByRole('dialog').getByRole('switch', { name: /Claude/ });
  await expect(choice).toBeChecked();
  await expect(page.getByRole('dialog').getByRole('switch', { name: /Codex/ })).toBeDisabled();
  await check(page, `${ui}-board-sources`);
  await choice.uncheck();
  await page.keyboard.press('Escape');
  await expect(card(page, 'Done', 'User list')).toHaveCount(0);
  await expect(page.getByText('No conversations are read')).toBeVisible();
});

test('explains the marks, and cards go straight into a column', async ({ page, world, ui }) => {
  await open(page, world, [shop(world)]);
  await openBoard(page);
  await page.getByRole('button', { name: 'How it works' }).click();
  const help = page.getByRole('dialog', { name: 'How the board works' });
  await expect(help.getByRole('row').filter({ hasText: '[WIP]' })).toContainText('In progress');
  await expect(help).toContainText('CLAUDE.md');
  await check(page, `${ui}-board-help`);
  await page.keyboard.press('Escape');

  const field = page.getByLabel('Note an idea');
  await field.fill('Write the manual');
  await page.getByLabel('Column').selectOption({ label: 'Planned' });
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(card(page, 'Planned', 'Write the manual')).toBeVisible();
  await lane(page, 'In progress').getByRole('button', { name: 'Add to “In progress”' }).click();
  await expect(field).toBeFocused();
  await page.keyboard.type('Translate it');
  await page.keyboard.press('Enter');
  await expect(card(page, 'In progress', 'Translate it')).toBeVisible();
});
