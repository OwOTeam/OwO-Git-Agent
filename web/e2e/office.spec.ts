import type { Page } from '@playwright/test';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check } from './checks';
import { hostile, slides, word, workbook } from './office-samples';
import { call, expect, open, test, type Repo } from './world';

const put = (repo: Repo, file: string, content: Buffer) => writeFileSync(join(repo.path, file), content);
const row = (page: Page, type: string) => page.locator(`.md-row[data-type=${type}]`);

const OLD_WORD = { port: '7421', steps: ['Download', 'Start'], count: '7' };
const NEW_WORD = { port: '8080', steps: ['Download', 'Check the signature', 'Start'], count: '9' };
const OLD_SLIDES = [
  { id: 256, title: 'Review' },
  { id: 257, title: 'Sales', points: ['Plus 12 percent'], note: 'Start with the numbers' },
  { id: 258, title: 'Team', points: ['Ann', 'Ben'] },
  { id: 259, title: 'Risks', points: ['Late deliveries'] },
];
const NEW_SLIDES = [
  { id: 256, title: 'Review' },
  { id: 260, title: 'Agenda', points: ['Numbers', 'Plans'] },
  { id: 257, title: 'Sales', points: ['Plus 15 percent'], note: 'Start with the reasons' },
  { id: 259, title: 'Risks', points: ['Late deliveries'], x: 5000 },
  { id: 258, title: 'Team', points: ['Ann', 'Ben'] },
];
const HEAD = ['Item', 'Count', 'Price', 'Sum'];
const OLD_BOOK = {
  Orders: [HEAD, ['Apple', 2, 3, '=B2*C2|6'], ['Pear', 4, 5, '=B3*C3|20'], ['Plum', 1, 9, '=B4*C4|9'], ['Total', '', '', '=SUM(D2:D4)|35']],
  Rates: [['Tax', 0.19]],
};
/** One row more, which moves everything below, and one number changed. */
const NEW_BOOK = {
  Orders: [
    HEAD,
    ['Apple', 2, 3, '=B2*C2|6'],
    ['Fig', 1, 1, '=B3*C3|1'],
    ['Pear', 6, 5, '=B4*C4|30'],
    ['Plum', 1, 9, '=B5*C5|9'],
    ['Total', '', '', '=SUM(D2:D5)|46'],
  ],
  Rates: [['Tax', 0.19]],
};

test('compares what Word documents say', async ({ page, world }) => {
  const repo = world.repo('papers');
  put(repo, 'manual.docx', word(OLD_WORD));
  put(repo, 'red.docx', word(OLD_WORD));
  repo.commit('docs: manual');
  put(repo, 'manual.docx', word({ ...NEW_WORD, extra: hostile }));
  put(repo, 'red.docx', word({ ...OLD_WORD, colour: 'FF0000' }));
  await open(page, world, [repo]);
  await expect(page.getByText('4 changes')).toBeVisible();
  // Only the 7 in the table, and not the 12 in the next cell.
  await expect(page.locator('.md-cell--before mark')).toHaveText(['7421', '7']);
  await expect(page.locator('.md-cell--after mark')).toHaveText(['8080', '9']);
  // A new step shifts the numbers below it, which is no change.
  await expect(row(page, 'added').filter({ hasText: 'Check the signature' })).toContainText('2.');
  await expect(row(page, 'same').filter({ hasText: 'Start' })).toContainText('3.');
  await expect(row(page, 'added').filter({ hasText: '<img src=x' })).toBeVisible();
  expect(await page.evaluate(() => 'broken' in window)).toBe(false);
  await expect.poll(() => page.locator('.md-cell--after img').evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(40);
  await page.locator('summary').filter({ hasText: 'Footnotes' }).click();
  await expect(page.locator('.md-cell--after').getByText('Only on this computer.')).toBeVisible();

  await page.getByRole('button', { name: 'red.docx' }).first().click();
  await expect(page.getByText('The content is the same. Only the formatting is different.')).toBeVisible();
});

test('finds out which slides changed, came, went and moved', async ({ page, world }) => {
  const repo = world.repo('talks');
  put(repo, 'review.pptx', slides(OLD_SLIDES));
  repo.commit('docs: review');
  put(repo, 'review.pptx', slides(NEW_SLIDES));
  await open(page, world, [repo]);
  await expect(page.getByText('3 slides changed')).toBeVisible();
  await expect(page.locator('summary')).toHaveText([
    'Slide 1',
    'Slide 2New',
    'Slide 3Changed',
    /^Slide 4(Only the look changed|Moved, was slide 4)$/,
    /^Slide 5/,
  ]);
  const sales = page.locator('details').filter({ hasText: 'Slide 3' });
  await expect(sales.locator('mark')).toHaveText(['12', '15', 'numbers', 'reasons']);
  await expect(page.getByText(/Moved, was slide [34]/)).toBeVisible();
});

test('compares workbooks by cell, and knows when only the place changed', async ({ page, world }) => {
  const repo = world.repo('books');
  put(repo, 'orders.xlsx', workbook(OLD_BOOK));
  repo.commit('docs: orders');
  put(repo, 'orders.xlsx', workbook(NEW_BOOK));
  await open(page, world, [repo]);
  await expect(page.getByText('1 sheet changed')).toBeVisible();
  const list = page.locator('.cell-changes li');
  await expect(list).toHaveText([
    'Row 3 is new: Fig · 1 · 1 · 1',
    'B4 4 → 6',
    'D4 20 → 30 · calculated',
    'D6 35 → 46 · calculated',
  ]);
  const table = page.getByRole('region', { name: 'Table Orders' });
  await expect(table.locator('tr[data-type=added]')).toContainText('Fig');
  await expect(table.locator('td[data-type=changed]')).toHaveCount(3);
  await page.getByRole('button', { name: 'Next change' }).click();
  await expect(table.locator('tr[data-type=added]')).toBeFocused();
});

test('says what is wrong with a file it cannot read', async ({ page, world }) => {
  const repo = world.repo('broken');
  put(repo, 'cut.xlsx', workbook(OLD_BOOK).subarray(0, 300));
  // Files with a password are wrapped in the format of the nineties.
  put(repo, 'secret.docx', Buffer.concat([Buffer.from('d0cf11e0a1b11ae1', 'hex'), Buffer.alloc(600)]));
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'cut.xlsx' }).first().click();
  await expect(page.getByText('This file cannot be shown')).toBeVisible();
  await page.getByRole('button', { name: 'secret.docx' }).first().click();
  await expect(page.getByText('protected by a password')).toBeVisible();
});

const LOOKS = [
  { language: 'zh-CN', scheme: 'light', width: 1920 },
  { language: 'en', scheme: 'dark', width: 1360 },
  { language: 'de', scheme: 'light', width: 390 },
] as const;

for (const look of LOOKS) {
  test(`Office files look right: ${look.language}, ${look.scheme}, ${look.width}px`, async ({ page, world, ui }) => {
    test.slow();
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: look.width, height: 860 });
    const repo = world.repo('office');
    put(repo, 'a.docx', word(OLD_WORD));
    put(repo, 'b.pptx', slides(OLD_SLIDES));
    put(repo, 'c.xlsx', workbook(OLD_BOOK));
    repo.commit('docs: office');
    put(repo, 'a.docx', word(NEW_WORD));
    put(repo, 'b.pptx', slides(NEW_SLIDES));
    put(repo, 'c.xlsx', workbook(NEW_BOOK));
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language: look.language });
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('lang', look.language);
    const narrow = ui === 'glass' && look.width < 1024;
    for (const [name, content] of Object.entries({ a: '.md mark', b: '.section mark', c: '.cell-changes' })) {
      if (narrow && name !== 'a') await page.locator('.top .icon-btn:visible').first().click();
      await page.getByRole('button', { name: new RegExp(`\\b${name}\\.\\w+$`) }).first().click();
      await expect(page.locator(content).last()).toBeVisible({ timeout: 20_000 });
      await page.waitForLoadState('networkidle');
      await check(page, `${ui}-${look.language}-${look.scheme}-${look.width}-office-${name}`);
    }
  });
}
