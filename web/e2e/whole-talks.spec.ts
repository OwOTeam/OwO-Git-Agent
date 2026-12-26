import { existsSync } from 'node:fs';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { talk, talkFile, type Turn } from './talks';
import { expect, open, openView, speak, test, type World } from './world';

const turn = (id: string, hour: string, request: string, reply: string): Turn => ({ id, hour: `2026-12-02T${hour}`, request, reply });

const customers = [
  turn('c1', '08', 'Import the list of customers', 'It reads the table now.'),
  turn('c2', '09', 'Leave out those without an address', 'They are left out, and counted.'),
  turn('c3', '10', 'Show the number at the end', 'It says how many were left out.'),
];
const prices = [
  turn('p1', '08', 'Round the prices', 'To which step?'),
  turn('p2', '09', 'To five cents', 'What about the sums?'),
  turn('p3', '10', 'Leave them alone', 'Then they do not fit the rows.'),
  turn('p4', '14', 'Round the sums, and not the prices', 'The sums are rounded.'),
];
const offers = [
  turn('o1', '08', 'Write an offer', 'For whom?'),
  turn('o2', '09', 'For the school', ''),
  turn('o3', '11', 'For the school, with a discount', 'The offer is written.'),
];
const labels = [
  turn('l1', '08', 'Print labels for the parcels', 'On which paper?'),
  turn('l2', '09', 'On the small rolls', 'A sample is ready.'),
  turn('l3', '10', 'On sheets, with three in a row', 'The sheet is ready.'),
  turn('l4', '15', 'Make the letters larger', 'They are larger now.'),
];

/**
 * One that went on in a second file, one that was sent again in other words before anybody answered, and two that
 * parted. The first of these has the beginning of the other one, which only copied its last messages.
 */
function shop(world: World) {
  const repo = world.repo('shop');
  talkFile(world, repo, 'customers-1', 'Import customers', customers.slice(0, 2));
  talkFile(world, repo, 'customers-2', '[WIP] Import customers', customers.slice(1));
  const old = [
    talkFile(world, repo, 'prices-1', 'Prices', prices.slice(0, 2)),
    talkFile(world, repo, 'prices-2', 'Prices', prices.slice(1, 3)),
  ];
  const asked = talkFile(world, repo, 'offer-1', 'Offer', offers.slice(0, 2));
  talkFile(world, repo, 'offer-2', 'Offer with a discount', [offers[0]!, offers[2]!]);
  talkFile(world, repo, 'sums', 'Round the sums', [prices[1]!, prices[3]!]);
  talkFile(world, repo, 'rolls', 'Labels', [labels[0]!, labels[1]!, labels[3]!]);
  talkFile(world, repo, 'sheets', 'Labels on sheets', [labels[0]!, labels[2]!]);
  return { repo, old, asked };
}

const titles = (page: Page) => page.locator('.card-open');
const opener = (page: Page, title: string) => page.getByRole('button', { name: title, exact: true });
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name });
const words = (page: Page, text: string) => page.locator('.talk').getByText(text, { exact: true });
const news = (page: Page) => page.locator('.trash-news');

test('a conversation in two files is one card and one text', async ({ page, world }) => {
  const { repo } = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await expect(titles(page).filter({ hasText: 'Import customers' })).toHaveCount(1);
  await opener(page, 'Import customers').click();
  await page.getByRole('dialog').getByRole('button', { name: 'Conversation…' }).first().click();
  // Whoever goes on with it gets the newest file.
  await expect(page.getByText('claude --resume customers-2')).toBeVisible();
  await page.getByText('Read it here').click();
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  // From the first word to the last, and what was copied is there once.
  for (const { request, reply } of customers) {
    await expect(words(page, request)).toHaveCount(1);
    await expect(words(page, reply)).toHaveCount(1);
  }
  const seam = page.locator('.talk > .talk__seam');
  await expect(seam).toHaveText('Continued in a new file from here');
  await expect(seam.locator('+ li')).toContainText(customers[2]!.request);
});

test('one that parted stays, and leads to the other one', async ({ page, world }) => {
  const { repo } = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await expect(opener(page, 'Labels')).toBeVisible();
  await expect(opener(page, 'Labels on sheets')).toBeVisible();
  const fork = page.locator('.card-fork').getByRole('button');
  await expect(fork).toHaveCount(2);
  await expect(fork.filter({ hasText: '“Round the sums” branched off from here' })).toBeVisible();
  await fork.filter({ hasText: '“Labels on sheets” branched off from here' }).click();
  await expect(words(page, labels[2]!.request)).toBeVisible();
  await expect(words(page, labels[1]!.request)).toHaveCount(0);
});

test('whoever deletes one hears first which other one loses its beginning, and all files go together', async ({ page, world }) => {
  const { repo, old } = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await news(page).getByRole('button', { name: 'Keep for now' }).click();
  await opener(page, 'Prices').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to the trash' }).click();
  await expect(opener(page, 'Prices')).toHaveCount(0);
  await page.getByRole('button', { name: 'Trash 2' }).click();
  const mine = dialog(page, 'Trash').getByRole('region', { name: 'Moved here by you' });
  await expect(mine.getByRole('listitem')).toContainText('2 files, ');
  await mine.getByRole('checkbox', { name: 'Select all (1)' }).check();
  await dialog(page, 'Trash').getByRole('button', { name: 'Delete for good…' }).click();
  const question = dialog(page, 'Delete this conversation for good?');
  await expect(question).toContainText(/Prices · .* · 2 files \(.+ \+ .+\)/);
  await expect(question).toContainText('These lose their beginning');
  await expect(question).toContainText('Round the sums');
  expect(old.map((file) => existsSync(file))).toEqual([true, true]);
  await question.getByRole('button', { name: 'Delete for good' }).click();
  await expect(question).toBeHidden();
  await expect.poll(() => old.map((file) => existsSync(file))).toEqual([false, false]);
  await expect(mine).toHaveCount(0);
});

test('the board says once what is new in the trash, and it leads to the newer one', async ({ page, world }) => {
  const { repo, asked } = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await expect(news(page)).toContainText(/^1 conversation is no longer needed and takes up /);
  await news(page).getByRole('button', { name: 'Have a look' }).click();
  const trash = dialog(page, 'Trash');
  const row = trash.getByRole('listitem');
  await expect(row).toHaveCount(1);
  await expect(row).toContainText('Reworded and sent again');
  await row.getByRole('button', { name: 'Open the newer conversation that replaced “Offer”' }).click();
  await expect(words(page, offers[2]!.request)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(trash).toBeVisible();

  await trash.getByRole('checkbox', { name: 'Select all (1)' }).check();
  await trash.getByRole('button', { name: 'Delete for good…' }).click();
  const question = dialog(page, 'Delete this conversation for good?');
  await expect(question).toContainText('Offer · ');
  await expect(question).not.toContainText('These lose their beginning');
  await question.getByRole('button', { name: 'Delete for good' }).click();
  await expect(question).toBeHidden();
  await expect.poll(() => existsSync(asked)).toBe(false);
  await page.keyboard.press('Escape');
  await expect(news(page)).toHaveCount(0);

  // The next one is said again, and only until the user answers.
  talk(world, repo, 'silent', { request: 'Is anybody there', day: '2026-12-02', rested: true });
  await page.getByRole('button', { name: 'Read again' }).click();
  await news(page).getByRole('button', { name: 'Keep for now' }).click();
  await expect(news(page)).toHaveCount(0);
  await page.reload();
  await openView(page, 'Board');
  await expect(page.getByRole('button', { name: 'Trash 1' })).toBeVisible();
  await expect(news(page)).toHaveCount(0);
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360, tab: 'Board', trash: 'Trash', open: 'Conversation…', read: 'Read it here', next: 'Next' },
  { language: 'zh-CN', scheme: 'dark', width: 860, tab: '看板', trash: '垃圾桶', open: '打开对话……', read: '在这里阅读', next: '下一步' },
  { language: 'de', scheme: 'dark', width: 1000, tab: 'Board', trash: 'Papierkorb', open: 'Gespräch …', read: 'Hier lesen', next: 'Weiter' },
] as const;

for (const look of LOOKS) {
  const { language, scheme, width } = look;
  test(`whole conversations look right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const { repo } = shop(world);
    await open(page, world, [repo]);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, look.tab);
    await expect(news(page)).toBeVisible();
    await expect(page.locator('.card-fork').first()).toBeVisible();
    const shot = `${ui}-whole-talks-${language}-${scheme}-${width}`;
    await check(page, `${shot}-1-board`);
    await news(page).getByRole('button').first().click();
    await expect(dialog(page, look.trash)).toBeVisible();
    await check(page, `${shot}-2-trash`);
    await page.keyboard.press('Escape');
    await opener(page, 'Import customers').click();
    await page.getByRole('dialog').getByRole('button', { name: look.open }).first().click();
    await page.getByText(look.read).click();
    await page.getByRole('button', { name: look.next, exact: true }).click();
    await page.locator('.talk__seam').scrollIntoViewIfNeeded();
    await check(page, `${shot}-3-talk`);
  });
}
