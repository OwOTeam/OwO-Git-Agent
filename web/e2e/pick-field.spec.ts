import type { Page } from '@playwright/test';
import { check } from './checks';
import { expect, open, test } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();

test('a long list of models can be scrolled to its end', async ({ page, world, model, ui }) => {
  model.names = Array.from({ length: 90 }, (_, at) => `maker-${at % 6}/model-${String(at + 1).padStart(2, '0')}`);
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.git('add', '--all');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Write with AI' }).click();
  await page.getByRole('button', { name: 'Open AI settings' }).click();
  await page.getByRole('button', { name: 'Add a provider' }).click();
  await dialog(page).getByLabel('Provider').selectOption({ label: 'Custom gateway' });
  await dialog(page).getByLabel('Address').fill(model.url);
  await dialog(page).getByRole('button', { name: 'Save and load models' }).click();
  await expect(dialog(page).getByText('90 models available')).toBeVisible();

  const field = dialog(page).getByRole('combobox', { name: 'Model' });
  const list = page.getByRole('listbox', { name: 'Choices' });
  const last = list.getByRole('option', { name: 'maker-5/model-90' });
  for (const height of [860, 520]) {
    await page.setViewportSize({ width: 1360, height });
    await field.scrollIntoViewIfNeeded();
    await field.click();
    // All of them, although a name stands in the field already.
    await expect(list.getByRole('option')).toHaveCount(90);
    const box = (await list.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    await expect(last).not.toBeInViewport();
    await check(page, `${ui}-models-long-${height}`);
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.wheel(0, 9000);
    await expect(last).toBeInViewport({ ratio: 1 });
    // Escape closes the list, not the window around it.
    await page.keyboard.press('Escape');
    await expect(list).toHaveCount(0);
    await expect(field).toBeVisible();
  }

  // So does a click beside the window.
  await field.click();
  await expect(list).toBeVisible();
  await page.mouse.click(4, 400);
  await expect(list).toHaveCount(0);
  await expect(field).toBeVisible();

  await field.click();
  await last.click();
  await expect(field).toHaveValue('maker-5/model-90');
  await expect(list).toHaveCount(0);
  await expect(field).toBeFocused();

  // Typing looks for it, in any order. Enter takes it and saves nothing yet.
  await field.fill('42 maker');
  await expect(list.getByRole('option')).toHaveText(['maker-5/model-42']);
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(field).toHaveValue('maker-5/model-42');
  await expect(list).toHaveCount(0);
  await expect(field).toBeVisible();
  // The keys alone reach the last one, too: up from the field.
  await field.fill('');
  await page.keyboard.press('Escape');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowUp');
  await expect(last).toBeInViewport({ ratio: 1 });
  await page.keyboard.press('Enter');
  await expect(field).toHaveValue('maker-5/model-90');
  // One may also write what is not in the list.
  await field.fill('my-own');
  await expect(list).toHaveCount(0);
  await expect(field).toHaveValue('my-own');
});

test('a project joins a group from the list', async ({ page, world, ui }) => {
  const repos = ['one', 'two', 'three'].map((name) => {
    const repo = world.repo(name);
    repo.write('a.txt', '1\n');
    repo.commit('first');
    return repo;
  });
  await open(page, world, repos);
  const settingsOf = async (name: string) => {
    const row = page.getByRole('navigation').getByRole('listitem').filter({ hasText: name });
    await row.hover();
    await row.getByRole('button', { name: `Settings for ${name}` }).click();
  };
  for (const [name, group] of [['one', 'Tools'], ['two', 'Customers']] as const) {
    await settingsOf(name);
    await page.getByLabel('Group').fill(group);
    await page.getByRole('button', { name: 'Save' }).click();
    await expect(page.getByRole('button', { name: new RegExp(group) })).toBeVisible();
  }
  await settingsOf('three');
  const field = page.getByRole('combobox', { name: 'Group' });
  await field.click();
  const list = page.getByRole('listbox', { name: 'Choices' });
  // In the order of the sidebar, its own group too.
  await expect(list.getByRole('option')).toHaveText(['Tools', 'Customers', 'projects']);
  await check(page, `${ui}-group-list`);
  await list.getByRole('option', { name: 'Tools' }).click();
  await expect(field).toHaveValue('Tools');
  await expect(list).toHaveCount(0);
});
