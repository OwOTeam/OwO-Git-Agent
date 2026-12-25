import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { talk } from './talks';
import { expect, open, openView, speak, test, type World } from './world';

const lane = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const card = (place: Locator, title: string) => place.getByRole('listitem').filter({ hasText: title });

const REPLY = [
  'The orders have pages now, and the page size is kept.',
  '',
  '## Not done yet',
  '',
  '- **What you have to decide:**',
  '  - Which format the export uses',
  '    - CSV is the simplest',
  '- **Dark icons (for later):** the design is missing',
  '- There is an overview at the top of the plan',
  '- OK',
  '',
  '## Noch offen',
  '',
  '- **Was du entscheiden musst:**',
  '  - Das Format für den Export',
  '- **Dunkle Symbole (für später):** der Entwurf fehlt noch',
].join('\n');

function shop(world: World) {
  const repo = world.repo('shop');
  talk(world, repo, 'a', { title: '[done] Orders', request: 'Hello. Please split the list of orders into pages!', reply: REPLY });
  return repo;
}

test('a card says what it is about, how far it got and which words it comes from', async ({ page, world, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  const orders = card(lane(page, 'Done'), 'Orders');
  await expect(orders).toContainText('Please split the list of orders into pages');
  await expect(orders).toContainText('→ The orders have pages now, and the page size is kept');
  // Neither headings nor explanations, and nothing twice.
  const ideas = lane(page, 'Ideas');
  await expect(ideas.locator('.card-open')).toHaveCount(2);
  await expect(card(ideas, 'Which format the export uses')).toContainText('CSV is the simplest');
  const icons = card(ideas, 'Dark icons');
  await expect(icons.locator('.card-open')).toHaveText('Dark icons');
  await expect(icons).toContainText('for later): the design is missing');

  // To the words themselves, and not only to the card.
  await icons.getByRole('button', { name: 'From “Orders”' }).click();
  const reader = page.getByRole('dialog', { name: '[done] Orders' });
  await expect(reader.locator('[aria-current]')).toContainText('the design is missing');
  await expect(reader.locator('[aria-current]')).toBeInViewport();
  await check(page, `${ui}-titles-words`);
  await page.keyboard.press('Escape');

  // Moving a card keeps its words up to date, and changing them does not.
  await card(ideas, 'Which format').locator('.card-open').click();
  const dialog = page.getByRole('dialog').last();
  await dialog.getByRole('textbox', { name: 'Title' }).fill('Export format');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog).toBeHidden();
  // A new conversation shows when the board has really been read again.
  talk(world, repo, 'b', { title: '[done] Vouchers', request: 'Add vouchers', reply: 'Done.' });
  await page.getByRole('button', { name: 'Read again' }).click();
  await expect(card(lane(page, 'Done'), 'Vouchers')).toBeVisible();
  await expect(card(ideas, 'Export format')).toContainText('CSV is the simplest');
  await expect(ideas.locator('.card-open')).toHaveCount(2);
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360, tab: 'Board' },
  { language: 'zh-CN', scheme: 'dark', width: 860, tab: '看板' },
  { language: 'de', scheme: 'light', width: 320, tab: 'Board' },
] as const;

for (const { language, scheme, width, tab } of LOOKS) {
  test(`cards with descriptions look right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    await open(page, world, [repo]);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, tab);
    await expect(page.locator('.card-source').first()).toBeVisible();
    await check(page, `${ui}-titles-${language}-${scheme}-${width}`);
  });
}
