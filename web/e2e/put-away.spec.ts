import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { ago, list, parts } from './atWork';
import { check } from './checks';
import { talk, talkFile, type Turn } from './talks';
import { expect, open, openView, speak, test, type World } from './world';

/** The list shows the last seven days, so the day must not be a fixed one. */
const day = ago(2 * 24 * 60).slice(0, 10);
const turn = (id: string, hour: string, request: string, reply: string): Turn => ({ id, hour: `${day}T${hour}`, request, reply });

/** What the desktop app of Claude would keep about a conversation. Never the real folder. */
function app(world: World, id: string, before: string[] = []) {
  const folder = join(world.folder, 'home/agents/claude-app/claude-code-sessions/account/organisation');
  mkdirSync(folder, { recursive: true });
  const file = join(folder, `local_${id}.json`);
  writeFileSync(file, JSON.stringify({ cliSessionId: id, priorCliSessionIds: before, isArchived: true, title: 'Only in the app' }));
  return file;
}

/** Two with a card, one in two files that the desktop app has archived, one that is open, and one that nobody answered. */
function shop(world: World) {
  const repo = world.repo('shop');
  const said = { reply: 'Done.', day, rested: true };
  const files = {
    export: talk(world, repo, 'export', { ...said, title: 'Export the invoices', request: 'Export the invoices as a table' }),
    paging: talk(world, repo, 'paging', { ...said, title: 'Paging', request: 'Show ten on a page' }),
    silent: talk(world, repo, 'silent', { request: 'Is anybody there', day, rested: true }),
  };
  talk(world, repo, 'going', { title: 'Import the customers', request: 'Import the list of customers', reply: 'Done.', day });
  const labels = [turn('l1', '08', 'Print labels', 'On which paper?'), turn('l2', '09', 'On sheets', 'Ready.'), turn('l3', '10', 'Larger letters', 'Larger.')];
  talkFile(world, repo, 'labels-1', 'Labels for parcels', labels.slice(0, 2));
  talkFile(world, repo, 'labels-2', 'Labels for parcels', labels.slice(1));
  return { repo, files, archived: app(world, 'labels-2', ['labels-1']) };
}

const card = (page: Page, title: string) => page.locator('.card-open').filter({ hasText: title });
const entry = (page: Page, name: string) => page.getByRole('menuitem', { name });
const trash = (page: Page) => page.getByRole('dialog', { name: 'Trash' });
const group = (page: Page, name: string) => trash(page).getByRole('region', { name });
const archive = (page: Page) => page.getByRole('region', { name: 'Archived conversations' });
const undo = (page: Page) => page.getByRole('button', { name: 'Undo' }).last();
const talks = (page: Page) => list(page, 'Claude Code').getByRole('listitem');
const more = (page: Page, name: string) => page.getByRole('button', { name: `More actions for ${name}` });

test('a card goes to the trash and comes back, and each group is selected by itself', async ({ page, world }) => {
  const { repo, files } = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await page.getByRole('button', { name: 'Not now' }).click();
  await card(page, 'Export the invoices').click({ button: 'right' });
  await entry(page, 'Move to the trash').click();
  await expect(page.getByText('“Export the invoices” is in the trash')).toBeVisible();
  await expect(card(page, 'Export the invoices')).toHaveCount(0);
  await undo(page).click();
  await expect(card(page, 'Export the invoices')).toBeVisible();

  for (const title of ['Export the invoices', 'Paging']) {
    await card(page, title).click({ button: 'right' });
    await entry(page, 'Move to the trash').click();
    await expect(card(page, title)).toHaveCount(0);
  }
  await page.getByRole('button', { name: 'Trash 3' }).click();
  const [mine, rules] = [group(page, 'Moved here by you'), group(page, 'Sorted out by the program')];
  await expect(mine.getByRole('heading')).toHaveText('Moved here by you 2');
  await expect(rules.getByRole('heading')).toHaveText('Sorted out by the program 1');
  await mine.getByRole('checkbox', { name: 'Select all (2)' }).check();
  await expect(rules.getByRole('checkbox', { checked: true })).toHaveCount(0);
  await expect(mine.getByRole('checkbox', { checked: true })).toHaveCount(3);

  // One goes back, and the undo puts it into the same group again.
  await mine.getByRole('listitem').filter({ hasText: 'Paging' }).getByRole('checkbox').uncheck();
  await trash(page).getByRole('button', { name: 'Put back on the board' }).click();
  await expect(mine.getByRole('listitem')).toHaveCount(1);
  await undo(page).click();
  await expect(mine.getByRole('listitem')).toHaveCount(2);

  // Nothing was deleted until here, and then only what was picked.
  expect(Object.values(files).map((file) => existsSync(file))).toEqual([true, true, true]);
  await mine.getByRole('checkbox', { name: 'Select all (2)' }).check();
  await trash(page).getByRole('button', { name: 'Delete for good…' }).click();
  const question = page.getByRole('dialog', { name: 'Delete 2 conversations for good?' });
  await expect(question).toContainText('This cannot be undone.');
  await question.getByRole('button', { name: 'Delete for good' }).click();
  await expect(mine).toHaveCount(0);
  await expect(rules.getByRole('listitem')).toHaveCount(1);
  expect(Object.values(files).map((file) => existsSync(file))).toEqual([false, false, true]);
});

test('one that somebody goes on with is back on the board, and one that is open stays there', async ({ page, world }) => {
  const { repo } = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await page.getByRole('button', { name: 'Not now' }).click();
  const moves: string[] = [];
  page.on('request', (request) => { if (request.url().endsWith('/trash/move')) moves.push(request.url()); });
  await card(page, 'Import the customers').click({ button: 'right' });
  await entry(page, 'Move to the trash').click();
  await expect(page.getByText('The file changed recently, so try again an hour after its last change.')).toBeVisible();
  expect(moves).toHaveLength(0);
  await expect(card(page, 'Import the customers')).toBeVisible();

  await card(page, 'Paging').click({ button: 'right' });
  await entry(page, 'Move to the trash').click();
  await expect(card(page, 'Paging')).toHaveCount(0);
  talk(world, repo, 'paging', { title: 'Paging', request: 'Show ten on a page', reply: 'Twenty now.', day: ago(0).slice(0, 10) });
  await page.getByRole('button', { name: 'Read again' }).click();
  await expect(card(page, 'Paging')).toBeVisible();
  const line = page.locator('.trash-news');
  await expect(line).toContainText('Somebody went on with “Paging”');
  await line.getByRole('button', { name: 'Got it' }).click();
  await expect(line).toHaveCount(0);
});

test('archived conversations have a place of their own, and nothing there can be deleted', async ({ page, world }) => {
  const { repo, archived } = shop(world);
  const before = readFileSync(archived, 'utf8');
  await open(page, world, [repo]);
  await openView(page, 'Board');
  // Its card stays where it is.
  await expect(card(page, 'Labels for parcels')).toBeVisible();
  await parts(page).getByRole('button', { name: 'Conversations' }).click();
  await expect(talks(page)).toHaveCount(3);
  await expect(archive(page)).toContainText('Archived conversations 1');
  await expect(archive(page).getByText('archived in the desktop app')).toBeHidden();

  await more(page, 'Paging').click();
  await entry(page, 'Archive').click();
  await expect(talks(page)).toHaveCount(2);
  await archive(page).getByText('Archived conversations 2').click();
  await expect(archive(page).getByRole('listitem')).toHaveCount(2);
  await expect(archive(page).getByRole('checkbox')).toHaveCount(0);

  // Reading and taking out, but not the trash.
  await archive(page).getByRole('button', { name: 'Labels for parcels', exact: true }).click();
  const window = page.getByRole('dialog', { name: 'Labels for parcels' });
  await expect(window).toContainText('Print labels');
  // The menu is in the window, or nobody could click it. Escape only closes the menu.
  await more(page, 'Labels for parcels').click();
  await expect(entry(page, 'Take out of the archive')).toBeVisible();
  await expect(entry(page, 'Move to the trash')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(window).toBeVisible();
  await more(page, 'Labels for parcels').click();
  await entry(page, 'Take out of the archive').click();
  await expect(window).toBeHidden();
  await expect(talks(page).filter({ hasText: 'Labels for parcels' })).toHaveCount(1);
  await expect(archive(page).getByRole('listitem')).toHaveCount(1);
  // Only this program knows that.
  expect(readFileSync(archived, 'utf8')).toBe(before);

  await archive(page).getByRole('button', { name: 'Take “Paging” out of the archive' }).click();
  await expect(archive(page)).toHaveCount(0);
  await undo(page).click();
  await expect(archive(page)).toContainText('Archived conversations 1');

  // From the list to the trash.
  await talks(page).filter({ hasText: 'Export the invoices' }).click({ button: 'right' });
  await entry(page, 'Move to the trash').click();
  await expect(talks(page).filter({ hasText: 'Export the invoices' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Trash 2' })).toBeVisible();
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360, tab: 'Board', part: 'Conversations', move: 'Move to the trash', keep: 'Not now', trash: 'Trash 2' },
  { language: 'zh-CN', scheme: 'dark', width: 860, tab: '看板', part: '对话', move: '移到垃圾桶', keep: '先不管', trash: '垃圾桶 2' },
  { language: 'de', scheme: 'light', width: 320, tab: 'Board', part: 'Gespräche', move: 'In den Papierkorb', keep: 'Nicht jetzt', trash: 'Papierkorb 2' },
  { language: 'zh-CN', scheme: 'light', width: 320, tab: '看板', part: '对话', move: '移到垃圾桶', keep: '先不管', trash: '垃圾桶 2' },
] as const;

for (const look of LOOKS) {
  const { language, scheme, width } = look;
  test(`the archive and both groups of the trash look right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const { repo } = shop(world);
    await open(page, world, [repo]);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, look.tab);
    await page.getByRole('button', { name: look.keep }).click();
    await page.locator('.board-parts').getByRole('button', { name: look.part }).click();
    const shot = `${ui}-put-away-${language}-${scheme}-${width}`;
    const row = page.locator('.actor').filter({ hasText: 'Export the invoices' });
    await row.locator('.actor__more').getByRole('button').click();
    await expect(entry(page, look.move)).toBeVisible();
    await check(page, `${shot}-1-menu`);
    await entry(page, look.move).click();
    await expect(row).toHaveCount(0);
    await page.locator('.talk-archive summary').click();
    await expect(page.locator('.archived-talk')).toBeVisible();
    await page.locator('.talk-archive').scrollIntoViewIfNeeded();
    await check(page, `${shot}-2-archive`);
    await page.locator('.archived-talk').click();
    await page.getByRole('dialog').locator('.actor__more').getByRole('button').click();
    await expect(page.getByRole('dialog').getByRole('menu')).toBeVisible();
    await check(page, `${shot}-3-window`);
    await page.keyboard.press('Escape');
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await page.getByRole('button', { name: look.trash }).click();
    await expect(page.locator('.trash-group')).toHaveCount(2);
    await check(page, `${shot}-4-trash`);
  });
}
