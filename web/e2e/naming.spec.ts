import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { talk } from './talks';
import { expect, open, openView, speak, test, useModel, type World } from './world';

const card = (page: Page, title: string) => page.locator('.board').getByRole('listitem').filter({ hasText: title });
const row = (place: Locator, text: string) => place.getByRole('listitem').filter({ hasText: text });

function shop(world: World) {
  const repo = world.repo('shop');
  talk(world, repo, 'a', {
    title: '[done] Orders',
    request: 'Split the list of orders into pages',
    reply: 'Works now.\n\n## Not done yet\n- the thing from before\n- check it in the other place too\n',
  });
  return repo;
}

/** Answers for the open points only: the card of the conversation is good as it is. */
const names = (...titles: string[]) =>
  JSON.stringify({ names: titles.map((title, index) => ({ card: index + 1, title, note: 'Asked for with the order list.' })) });

test('a model proposes titles, and only what the user agrees to is taken over', async ({ page, world, model, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await useModel(page, model);
  await openView(page, 'Board');
  // What the user wrote is not picked by itself.
  await card(page, 'check it in').locator('.card-open').click();
  const editor = page.getByRole('dialog').last();
  await editor.getByRole('textbox', { name: 'Title' }).fill('Check the invoices too');
  await editor.getByRole('button', { name: 'Save' }).click();
  await expect(editor).toBeHidden();

  await page.getByRole('button', { name: 'Titles by AI' }).click();
  const window = page.getByRole('dialog', { name: 'Titles by AI' });
  await expect(row(window, 'Check the invoices too').getByRole('checkbox')).not.toBeChecked();
  await expect(row(window, 'Check the invoices too')).toContainText('Changed before');
  await expect(row(window, 'the thing from before').getByRole('checkbox')).toBeChecked();
  await row(window, 'Orders').getByRole('checkbox').uncheck();
  // Before anything is sent, it says where it would go.
  await expect(window.getByRole('status')).toContainText('nothing goes to the internet');
  await check(page, `${ui}-naming-pick`);
  expect(model.requests).toHaveLength(0);

  model.reply = names('Remember the page size');
  await window.getByRole('button', { name: 'Suggest titles for 1' }).click();
  const title = window.getByRole('textbox', { name: /^New title/ });
  await expect(title).toHaveValue('Remember the page size');
  await expect(window).toContainText('the thing from before');
  expect(model.requests).toHaveLength(1);
  expect(model.requests[0]).not.toContain('invoices');
  // Nothing has changed yet, and a click beside it does not throw the answer away.
  await expect(card(page, 'the thing from before')).toHaveCount(1);
  await page.mouse.click(4, 450);
  await expect(window).toBeVisible();
  await check(page, `${ui}-naming-compare`);

  await title.fill('Remember the number of orders on a page');
  await window.getByRole('button', { name: 'Change 1', exact: true }).click();
  await expect(window).toBeHidden();
  const named = card(page, 'Remember the number of orders on a page');
  await expect(named).toContainText('Asked for with the order list.');
  await page.getByRole('button', { name: 'Read again' }).click();
  await expect(page.getByText(/^1 conversation/)).toBeVisible();
  await expect(named).toHaveCount(1);

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(card(page, 'the thing from before')).toHaveCount(1);
  await expect(named).toHaveCount(0);
});

const LOOKS = [
  { language: 'zh-CN', scheme: 'light', width: 320, tab: '看板', button: '用 AI 起标题', ask: '给 3 张起标题' },
  { language: 'de', scheme: 'dark', width: 860, tab: 'Board', button: 'Titel von der KI', ask: 'Titel für 3 vorschlagen' },
  { language: 'en', scheme: 'dark', width: 1360, tab: 'Board', button: 'Titles by AI', ask: 'Suggest titles for 3' },
] as const;

for (const { language, scheme, width, tab, button, ask } of LOOKS) {
  test(`naming looks right: ${language}, ${scheme}, ${width}`, async ({ page, world, model, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    await open(page, world, [repo]);
    await useModel(page, model);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, tab);
    await page.getByRole('button', { name: button }).click();
    const window = page.getByRole('dialog', { name: button });
    await expect(window.getByRole('status')).toContainText('large');
    await check(page, `${ui}-naming-${language}-pick`);
    model.reply = names('Remember the page size', 'Check the invoices', 'Pages for the list of orders');
    await window.getByRole('button', { name: ask }).click();
    await expect(window.getByRole('textbox')).toHaveCount(6);
    await check(page, `${ui}-naming-${language}-compare`);
  });
}
