import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { check, colourOf } from './checks';
import { codexTalk, talk } from './talks';
import { call, expect, open, openBoardPart, openView, speak, test as base, type World } from './world';
import { pickModel } from './taskBox';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');
const test = base.extend({
  world: async ({ world }, use) => {
    world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
    await use(world);
  },
});

const lane = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const card = (place: Locator, title: string) => place.getByRole('listitem').filter({ hasText: title });
const titles = (place: Locator) => place.locator('.card-open');
const groups = (place: Locator) => place.locator('.card-group > h3');
const grouping = (page: Page) => page.getByRole('combobox', { name: 'Groups' });
const picker = (page: Page) => page.getByRole('dialog', { name: 'Which conversation works on it?' });
const LIST = '# To do\n\n- [ ] Export as a spreadsheet\n- [ ] Paging\n- [ ] Print\n';

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('TODO.md', LIST);
  repo.commit('docs: list');
  talk(world, repo, 'a', {
    title: '[WIP] Single sign-on',
    request: 'Let customers sign in with their own accounts',
    reply: 'The endpoint is there.',
    model: 'claude-opus-5-6',
    day: '2026-12-12',
  });
  talk(world, repo, 'b', { title: '[TODO] Mail service', request: 'Send mails through a queue', reply: 'Planned.', model: 'claude-haiku-5-5' });
  codexTalk(world, repo, 'c', { request: 'Sort the user list', reply: 'Which column comes first?', model: 'gpt-5-codex' });
  return repo;
}

async function board(page: Page, world: World) {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await expect(card(lane(page, 'Planned'), 'Paging')).toBeVisible();
  return repo;
}

async function menu(page: Page, place: Locator, entry: string) {
  await place.locator('.card-open').click({ button: 'right' });
  await page.getByRole('menuitem', { name: entry }).click();
}

test('a card says who works on it, and can be given to a conversation', async ({ page, world, ui }) => {
  const repo = await board(page, world);
  const planned = lane(page, 'Planned');
  const signOn = card(lane(page, 'In progress'), 'Single sign-on');
  await expect(signOn).toContainText('Claude Code – Opus 5.6');
  // Its own name is not there twice.
  await expect(signOn).not.toContainText('Opus 5.6 – Single sign-on');
  const paging = card(planned, 'Paging');
  await expect(paging).not.toContainText('Claude Code');

  await menu(page, paging, 'Give to a conversation…');
  const window = picker(page);
  await expect(window.getByRole('listitem')).toHaveCount(3);
  await expect(window.getByRole('listitem').first()).toContainText('Single sign-on');
  await expect(window.getByRole('button', { name: 'Give', exact: true })).toBeDisabled();
  // Nothing is chosen yet, and it must not look so.
  expect(await colourOf(window.getByRole('radio').first())).toBe('grey');
  await check(page, `${ui}-claims-window`);
  await window.getByRole('textbox', { name: 'Find a conversation' }).fill('codex user');
  await expect(window.getByRole('listitem')).toHaveCount(1);
  await window.getByRole('textbox', { name: 'Find a conversation' }).fill('opus');
  await window.getByRole('radio', { name: /Single sign-on/ }).check();
  await window.getByRole('button', { name: 'Give', exact: true }).click();
  await expect(window).toBeHidden();
  await expect(page.getByText('“Paging” belongs to Claude Code – Opus 5.6 – Single sign-on now')).toBeVisible();
  await expect(paging).toContainText('Claude Code – Opus 5.6 – Single sign-on');
  expect(repo.read('TODO.md')).toBe(LIST);

  // It is still there after the next reading, and in the window of the card.
  await page.getByRole('button', { name: 'Read again' }).click();
  await page.reload();
  await openView(page, 'Board');
  await expect(paging).toContainText('Claude Code – Opus 5.6 – Single sign-on');
  await paging.locator('.card-open').click();
  const dialog = page.getByRole('dialog').last();
  await expect(dialog.locator('.card-workers')).toContainText('Given by you');
  await check(page, `${ui}-claims-card`);
  // A second one, from here. The first cannot be picked again.
  await dialog.getByRole('button', { name: 'Give to a conversation…' }).click();
  await expect(window.getByRole('radio', { name: /Single sign-on/ })).toBeDisabled();
  await window.getByRole('radio', { name: /Mail service/ }).check();
  await window.getByRole('button', { name: 'Give', exact: true }).click();
  await expect(dialog.locator('.card-workers > li')).toHaveCount(2);
  await dialog.locator('.card-workers > li').filter({ hasText: 'Mail service' }).getByRole('button', { name: 'Take back' }).click();
  await expect(dialog.locator('.card-workers > li')).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(paging).not.toContainText('more conversation');

  // Taking it back can be undone.
  await paging.locator('.card-open').click();
  await dialog.getByRole('button', { name: 'Take back' }).click();
  await expect(dialog).toContainText('Not given to a conversation yet.');
  await page.keyboard.press('Escape');
  await expect(paging).not.toContainText('Claude Code');
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(paging).toContainText('Single sign-on');
});

test('cards are found by model and stand in groups', async ({ page, world, ui }) => {
  await board(page, world);
  const planned = lane(page, 'Planned');
  await menu(page, card(planned, 'Print'), 'Give to a conversation…');
  await picker(page).getByRole('radio', { name: /Single sign-on/ }).check();
  await picker(page).getByRole('button', { name: 'Give', exact: true }).click();
  await expect(card(planned, 'Print')).toContainText('Opus 5.6');

  const find = page.getByRole('combobox', { name: 'Find cards' });
  await find.fill('opus');
  await page.getByRole('option', { name: /Model/ }).click();
  await expect(page.locator('.card-open')).toHaveCount(2);
  await page.getByRole('button', { name: 'Clear the search' }).click();

  await expect(groups(planned)).toHaveCount(0);
  const before = await titles(planned).count();
  await grouping(page).selectOption('By model');
  await expect(groups(planned).first()).toHaveText('Opus 5.6');
  await expect(groups(planned).last()).toHaveText('Nobody yet');
  await expect(titles(planned)).toHaveCount(before);
  await expect(planned.getByRole('region', { name: 'Opus 5.6' }).locator('.card-open')).toHaveText(['Print']);
  await check(page, `${ui}-claims-groups`);

  // Moving stays inside of a group.
  const nobody = planned.getByRole('region', { name: 'Nobody yet' });
  await expect(titles(nobody)).toHaveText(['Export as a spreadsheet', 'Paging']);
  const moves: string[] = [];
  page.on('request', (request) => request.url().endsWith('/place') && moves.push(request.postData() ?? ''));
  await titles(nobody).first().focus();
  await page.keyboard.press('Alt+ArrowUp');
  await page.keyboard.press('Alt+ArrowDown');
  await expect(titles(nobody)).toHaveText(['Paging', 'Export as a spreadsheet']);
  // Up would have led into the group above, so nothing was asked for.
  expect(moves).toHaveLength(1);

  // Remembered for the project.
  await page.reload();
  await openView(page, 'Board');
  await expect(grouping(page)).toHaveValue('model');
  await grouping(page).selectOption('By agent');
  await expect(groups(planned).first()).toHaveText('Claude Code');
  await grouping(page).selectOption('None');
  await expect(groups(planned)).toHaveCount(0);
});

test('a task that begins from a card is on the card', async ({ page, world, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], agent_policy: 'allow' });
  await page.reload();
  await page.setViewportSize({ width: 860, height: 720 });
  const give = async (title: string) => {
    await openBoardPart(page, 'cards');
    await menu(page, card(lane(page, 'Planned'), title), 'Give to an agent');
  };
  const draft = page.getByRole('textbox', { name: 'What should be done?' });
  await give('Paging');
  await expect(draft).toHaveValue('Paging');
  await draft.fill('Paging, ten rows at once');
  await give('Export as a spreadsheet');
  await expect(draft).toHaveValue('Export as a spreadsheet');
  await draft.fill('Export as a spreadsheet\nInclude the headers');
  await give('Paging');
  await expect(draft).toHaveValue('Paging, ten rows at once');
  await give('Export as a spreadsheet');
  await expect(draft).toHaveValue('Export as a spreadsheet\nInclude the headers');
  await pickModel(page, 'Claude Code');
  await page.getByRole('button', { name: 'Start task', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Export as a spreadsheet' })).toBeVisible();

  await openBoardPart(page, 'cards');
  await menu(page, card(lane(page, 'Planned'), 'Paging'), 'Give to an agent');
  await expect(draft).toBeInViewport();
  await expect(draft).toHaveValue('Paging, ten rows at once');
  await page.setViewportSize({ width: 1360, height: 900 });
  await openBoardPart(page, 'cards');
  const doing = card(lane(page, 'In progress'), 'Export as a spreadsheet');
  await expect(doing).toContainText('Claude Code');
  await doing.locator('.card-open').click();
  const dialog = page.getByRole('dialog').last();
  await expect(dialog.locator('.card-workers')).toContainText('A task that began here');
  await check(page, `${ui}-claims-task`);
  await dialog.getByRole('button', { name: 'Show the task' }).click();
  await expect(page.getByRole('heading', { name: 'Export as a spreadsheet' })).toBeVisible();
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360, tab: 'Board', claim: 'Give to a conversation…' },
  { language: 'zh-CN', scheme: 'dark', width: 1360, tab: '看板', claim: '指定给对话……' },
  { language: 'de', scheme: 'light', width: 860, tab: 'Board', claim: 'Einem Gespräch zuordnen …' },
  { language: 'en', scheme: 'dark', width: 860, tab: 'Board', claim: 'Give to a conversation…' },
  { language: 'zh-CN', scheme: 'light', width: 320, tab: '看板', claim: '指定给对话……' },
  { language: 'de', scheme: 'dark', width: 320, tab: 'Board', claim: 'Einem Gespräch zuordnen …' },
] as const;

for (const { language, scheme, width, tab, claim } of LOOKS) {
  test(`who works on a card looks right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    await open(page, world, [repo]);
    const { projects } = await call(page, 'GET', '/projects');
    const { cards } = await call(page, 'POST', `/projects/${projects[0].id}/board/scan`, {});
    const { id } = cards.find(({ title }: { title: string }) => title === 'Paging');
    for (const wish of [{ agent: 'claude', talk: 'a' }, { agent: 'codex', talk: 'c' }]) {
      await call(page, 'PUT', `/projects/${projects[0].id}/board/cards/${id}/claim`, { ...wish, claimed: true });
    }
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, tab);
    await page.locator('.finder__order select').last().selectOption('talk');
    await expect(page.locator('.card-group').first()).toBeVisible();
    const name = `${ui}-claims-${language}-${scheme}-${width}`;
    await check(page, `${name}-1`);
    await page.locator('.card-open').filter({ hasText: 'Paging' }).click();
    await page.locator('.card-workers').scrollIntoViewIfNeeded();
    await check(page, `${name}-2`);
    await page.getByRole('button', { name: claim }).click();
    await expect(page.locator('.card-picks')).toBeVisible();
    await check(page, `${name}-3`);
  });
}
