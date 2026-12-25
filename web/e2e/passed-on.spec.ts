import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, test } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();

test('a model that Ollama runs on its own servers is not called local', async ({ page, world, model, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  model.names = ['small', 'gemma4:cloud'];
  await call(page, 'PUT', '/providers/ollama', { base_url: model.url, model: 'gemma4:cloud', key: null });
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, default_provider: 'ollama' });
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], ai_policy: 'local_only' });
  await page.reload();

  await page.getByRole('button', { name: 'Ask AI' }).click();
  await page.getByLabel('Your question').fill('Why?');
  await page.getByRole('button', { name: 'Send' }).click();
  const said = page.getByRole('alert').filter({ hasText: 'This project allows only local models.' });
  await expect(said).toBeVisible();
  await said.getByRole('button', { name: 'Dismiss message' }).click();
  expect(model.requests).toEqual([]);

  // Only the one that stays here can be chosen.
  await page.getByRole('button', { name: /^Model that answers/ }).click();
  const ollama = dialog(page).getByRole('radiogroup', { name: 'Ollama' });
  await expect(ollama.getByRole('radio', { name: 'gemma4:cloud Runs on Ollama’s servers, not on this computer' })).toBeDisabled();
  await check(page, `${ui}-passed-on-choice`);
  await ollama.getByRole('radio', { name: 'small' }).check();
  await dialog(page).getByRole('button', { name: 'Use this model' }).click();
  model.reply = 'Because.';
  await page.getByLabel('Your question').fill('And now?');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.locator('.source-line')).toHaveText('small · 1,210 tokens · Free');

  await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  await expect(dialog(page).getByRole('listitem').filter({ hasText: 'gemma4:cloud' })).toContainText('Cloud');
  await check(page, `${ui}-passed-on-services`);
});
