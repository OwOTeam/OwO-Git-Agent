import type { Page } from '@playwright/test';
import { check } from './checks';
import { talk } from './talks';
import { throughFilm } from './guide';
import { call, expect, open, test, useModel, type Repo, type World, openView } from './world';

const lane = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
/** What opens a card. The rest of it stands beside this, because labels are buttons, too. */
const title = (page: Page, words: string) => page.getByRole('button', { name: new RegExp(`^${words}`) });
const opener = (page: Page, name: string, words: string) => lane(page, name).getByRole('button', { name: new RegExp(`^${words}`) });
const card = (page: Page, name: string, words: string) => lane(page, name).getByRole('listitem').filter({ has: title(page, words) });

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
    reply: 'Sorted.\n\n## Not done yet\n- **Export the user list as a spreadsheet**: needs a decision about the columns. Try \x60git status\x60.\n- Remember the chosen order\n',
  });
  talk(world, repo, 'b', {
    title: '[WIP-backend-SSO-security] Single sign-on for customers',
    request: 'Let customers sign in with their own accounts',
    steps: { 'Write the endpoint': true, 'Build the form': false, 'Test it with two providers': false },
    day: '2026-12-12',
  });
  talk(world, repo, 'c', { title: '[paused-undone] Mail service', request: 'Send mails through a queue', reply: 'Here is a plan.' });
}

async function openBoard(page: Page, name = 'Board') {
  await openView(page, name);
  await expect(page.locator('[data-tour=board-lanes]')).toBeVisible();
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
  await expect(card(page, 'Ideas', 'Remember the chosen order')).toContainText('From “User list”');

  // The source is one click away, with the words it is based on.
  await opener(page, 'Ideas', 'Export the user list as a spreadsheet').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('needs a decision about the columns');
  await expect(dialog.locator('code .code-title')).toHaveText(['git', 'status']);
  await expect(dialog.getByText('[done] User list')).toBeVisible();
  await dialog.getByRole('combobox', { name: 'Status' }).selectOption('planned');
  await dialog.getByLabel('Notes').fill('Name and last login are enough');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog).toBeHidden();
  await expect(card(page, 'Planned', 'Export the user list')).toContainText('Name and last login');

  // Decided against, with a way back.
  await opener(page, 'Ideas', 'Remember the chosen order').click();
  await dialog.getByRole('button', { name: 'Decide against it' }).click();
  await expect(card(page, 'Ideas', 'Remember the chosen order')).toBeHidden();
  await expect(page.getByText('Decided against 1')).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(card(page, 'Ideas', 'Remember the chosen order')).toBeVisible();

  // Reading again keeps the decision, and new work moves the rest.
  talk(world, repo, 'd', { title: '[done] Order', request: 'Remember the chosen order of the list', reply: 'Done.', day: '2026-12-20' });
  await page.getByRole('button', { name: 'Read again' }).click();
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
  await input.fill('[paper] Print shipping labels');
  await expect(page.getByText('Something like this came up before')).toBeHidden();
  await input.press('Enter');
  await expect(card(page, 'Ideas', 'Print shipping labels')).toContainText('This program');
  await expect(input).toHaveValue('');

  // With the mouse it can be dragged, otherwise the dialog moves it.
  await card(page, 'Ideas', 'Print shipping labels').dragTo(lane(page, 'In progress'));
  await expect(card(page, 'In progress', 'Print shipping labels')).toBeVisible();
  await opener(page, 'In progress', 'Print shipping labels').click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: /Delete/ })).toContainText('Skips the trash');
  await page.keyboard.press('Escape');
  await opener(page, 'In progress', 'Print shipping labels').click();
  await expect(page.getByRole('dialog')).toContainText('Deleted local cards skip the trash');
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(card(page, 'In progress', 'Print shipping labels')).toBeHidden();
  await expect(page.getByText('Deleted local cards skip the trash.')).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(card(page, 'In progress', 'Print shipping labels')).toContainText('paper');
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
  // It takes the whole width, like the columns below it.
  const width = (element: Element) => element.getBoundingClientRect().width;
  const above = page.locator('.claim').filter({ hasText: 'Sign-in is under way.' });
  await expect.poll(async () => Math.round((await above.evaluate(width)) - (await page.locator('.finder').evaluate(width)))).toBe(0);
  await expect(card(page, 'Planned', 'Finish the user list')).toContainText('AI, please check');
  expect(model.requests.at(-1)).toContain('Sort the user list by last login');
  await page.getByRole('button', { name: 'Clear AI changes' }).click();
  await expect(page.getByText('Finish the user list')).toBeHidden();
  await expect(page.locator('.board').getByRole('listitem')).toHaveCount(5);
});

test('without conversations it explains itself', async ({ page, world, ui }) => {
  await open(page, world, [shop(world)]);
  await openBoard(page);
  await expect(page.getByText('The board is empty')).toBeVisible();
  await expect(page.locator('.lane-preview > span')).toHaveText(['Ideas', 'Planned', 'In progress', 'To review', 'Done']);
  await expect(page.locator('.lane-title')).toHaveCount(0);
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
    await page.getByRole('button', { name: 'Finish the user list', exact: true }).click();
    await expect(page.getByRole('dialog')).toBeVisible();
    await check(page, `${ui}-board-${name}-3-card`);
  });
}

/** As after the installation: nobody has been asked yet. */
async function notAsked(page: Page) {
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, read_claude: null, read_codex: null });
  await page.reload();
}
const QUESTION = 'May this program read the AI conversations on this computer?';

test('asks once for all projects before it reads conversations', async ({ page, world, ui }) => {
  const repo = shop(world);
  talks(world, repo);
  const other = world.repo('other');
  await open(page, world, [repo, other]);
  await notAsked(page);
  await openView(page, 'Board');
  const question = page.getByRole('dialog', { name: QUESTION });
  await expect(question).toContainText('Holds for all projects');
  await expect(question.locator('.talk-sources')).toContainText('3 conversations');
  await expect(question.locator('.talk-sources')).toContainText('agents/claude/projects');
  await check(page, `${ui}-board-question`);
  // Closing it is no permission: nothing is read, and there are no columns.
  await page.keyboard.press('Escape');
  await expect(question).toHaveCount(0);
  await expect(page.getByText('The board needs your permission first')).toBeVisible();
  await expect(page.getByRole('heading', { name: /^Done/ })).toHaveCount(0);
  expect((await call(page, 'GET', '/settings')).read_claude).toBeNull();
  await check(page, `${ui}-board-gate`);

  await page.getByRole('button', { name: 'Decide…' }).click();
  await question.getByRole('button', { name: 'Allow', exact: true }).click();
  await expect(question).toHaveCount(0);
  await expect(page.getByText(/^3 conversations read · \d+ cards? on the board$/)).toBeVisible();
  await expect(card(page, 'Done', 'User list')).toBeVisible();
  await expect(page.getByText('from Claude', { exact: true })).toBeVisible();

  // The answer holds everywhere.
  await page.getByRole('button', { name: /^other/ }).first().click();
  await openBoard(page);
  await expect(page.locator('.lane-preview').getByText('Done', { exact: true })).toBeVisible();
  await expect(question).toHaveCount(0);
});

test('without permission the board has only what the user noted, and can ask again', async ({ page, world, ui }) => {
  const repo = shop(world);
  talks(world, repo);
  await open(page, world, [repo]);
  await notAsked(page);
  await openView(page, 'Board');
  const question = page.getByRole('dialog', { name: QUESTION });
  await question.getByRole('button', { name: 'Do not allow' }).click();
  await expect(page.getByText('No conversations will be read')).toBeVisible();
  await expect(card(page, 'Done', 'User list')).toHaveCount(0);
  await page.getByLabel('Note an idea').fill('Write the manual');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(card(page, 'Ideas', 'Write the manual')).toBeVisible();
  // It does not come back by itself.
  await page.reload();
  await openBoard(page);
  await expect(card(page, 'Ideas', 'Write the manual')).toBeVisible();
  await expect(question).toHaveCount(0);

  // What needs the permission asks for it.
  await page.getByRole('button', { name: 'Read again' }).click();
  await question.getByRole('button', { name: 'Allow', exact: true }).click();
  await expect(card(page, 'Done', 'User list')).toBeVisible();
  await expect(card(page, 'Ideas', 'Write the manual')).toBeVisible();

  // And it can be taken back at any time.
  await page.getByRole('button', { name: 'Change', exact: true }).click();
  const choice = page.getByRole('dialog').getByRole('switch', { name: /Claude/ });
  await expect(choice).toBeChecked();
  await expect(page.getByRole('dialog').getByRole('switch', { name: /Codex/ })).toBeDisabled();
  await check(page, `${ui}-board-sources`);
  await choice.click();
  const stop = page.getByRole('button', { name: 'Stop reading and clear totals' });
  await expect(stop).toBeVisible();
  await expect(page.getByText(/only conversations still on disk/)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(choice).toBeChecked();
  await choice.click();
  await stop.click();
  await expect(choice).not.toBeChecked();
  await expect(page.getByText('Conversations with Claude are no longer read')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(card(page, 'Done', 'User list')).toHaveCount(0);
  await expect(page.getByText('No conversations are read')).toBeVisible();
});

test('the question waits for the introduction, and comes back for a card that stayed', async ({ page, world }) => {
  const repo = shop(world);
  talks(world, repo);
  await open(page, world, [repo]);
  await notAsked(page);
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, guide_done: false });
  await page.reload();
  const question = page.getByRole('dialog', { name: QUESTION });
  const next = page.getByRole('button', { name: 'Next', exact: true });
  await throughFilm(page);
  await next.click();
  await page.getByRole('button', { name: 'Show me around' }).click();
  const tour = page.getByRole('dialog', { name: 'Tour' });
  while (!(await tour.getByRole('heading', { name: 'Board' }).isVisible())) await next.click();
  await expect(page.getByText('The board needs your permission first')).toBeVisible();
  await expect(question).toHaveCount(0);
  await tour.getByRole('button', { name: 'Skip the tour' }).click();
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  // The tour goes back to the view where it began.
  await expect(page.getByRole('tab', { name: /^Changes/ })).toHaveAttribute('aria-selected', 'true');
  await openView(page, 'Board');
  await question.getByRole('button', { name: 'Allow', exact: true }).click();

  // What the user changed stays, but its conversation is closed again.
  await opener(page, 'Done', 'User list').click();
  await page.getByRole('dialog').getByRole('textbox').first().fill('My user list');
  await page.getByRole('button', { name: 'Save' }).click();
  await call(page, 'PUT', '/settings', { ...settings, read_claude: false, read_codex: false });
  await page.reload();
  await openBoard(page);
  await opener(page, 'Done', 'My user list').click({ button: 'right' });
  await page.getByRole('menuitem', { name: /Go on talking|User list/ }).first().click();
  await page.getByText('Read it here').click();
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await expect(question).toBeVisible();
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
  await expect(page.locator('.lane-preview')).toHaveCount(0);
  for (const stage of ['Ideas', 'Planned', 'In progress', 'To review', 'Done']) {
    await expect(lane(page, stage).getByRole('heading', { level: 2, name: new RegExp('^' + stage) })).toBeVisible();
  }
  await lane(page, 'In progress').getByRole('button', { name: 'Add to “In progress”' }).click();
  await expect(field).toBeFocused();
  await page.keyboard.type('Translate it');
  await page.keyboard.press('Enter');
  await expect(card(page, 'In progress', 'Translate it')).toBeVisible();
});

test('a filtered-out addition opens directly without losing the search', async ({ page, world }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openBoard(page);
  await page.getByRole('button', { name: 'Trash 0' }).click();
  await expect(page.getByRole('dialog')).toContainText('You can restore conversations moved here.');
  await page.keyboard.press('Escape');
  const input = page.getByLabel('Note an idea');
  await input.fill('Prices');
  await input.press('Enter');
  const find = page.getByRole('combobox', { name: 'Find cards' });
  await find.fill('Prices');
  await find.press('Enter');
  await input.fill('Check stock');
  await input.press('Enter');
  await expect(page.getByText('Added “Check stock”, hidden by the current filter.')).toBeVisible();
  await page.getByRole('button', { name: 'Open the card' }).click();
  await expect(page.getByRole('dialog').locator('input').first()).toHaveValue('Check stock');
  await page.keyboard.press('Escape');
  await expect(find).toHaveValue('Prices');
  await page.getByRole('button', { name: 'Clear the search' }).click();
  await expect(card(page, 'Ideas', 'Check stock')).toHaveCount(1);
  await expect(page.getByText(/hidden by the current filter/)).toHaveCount(0);
});
