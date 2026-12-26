import type { Locator, Page } from '@playwright/test';
import { check, settled } from './checks';
import { call, expect, open, speak, test, useModel } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();
/** Nobody can ever own such an address, so nothing is sent anywhere. */
const CLOUD = 'https://cloud.invalid/v1';
const LONG = 'A provider with a name that is far too long for the window of a phone';

/** The label ends the line of the name, and all of it can be read. */
async function endsTheLine(name: Locator, label: Locator) {
  await settled(name.page());
  const [first, last] = [(await name.boundingBox())!, (await label.boundingBox())!];
  const middle = last.y + last.height / 2;
  expect(middle).toBeGreaterThan(first.y);
  expect(middle).toBeLessThan(first.y + first.height);
  expect(last.x).toBeGreaterThanOrEqual(first.x + first.width);
  expect(await label.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(true);
}

/** The label stands between the name and the button, on the same height as the button. */
async function besideTheButton(row: Locator, label: string) {
  await settled(row.page());
  const [name, tag, button] = await Promise.all(
    [row.locator('strong'), row.getByText(label, { exact: true }), row.getByRole('button')].map(async (one) => (await one.boundingBox())!),
  );
  const middle = (box: { y: number; height: number }) => box.y + box.height / 2;
  expect(Math.abs(middle(tag!) - middle(button!))).toBeLessThanOrEqual(1);
  expect(tag!.x).toBeGreaterThanOrEqual(name!.x + name!.width);
  expect(button!.x).toBeGreaterThanOrEqual(tag!.x + tag!.width);
}

test('says beside the name whether a provider is local or in the cloud', async ({ page, world, model, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await useModel(page, model);
  await call(page, 'PUT', '/providers/ollama', { base_url: model.url, model: 'small', key: null });
  await call(page, 'PUT', '/providers/deepseek', { base_url: CLOUD, model: 'large', key: 'test-only' });
  const [project] = (await call(page, 'GET', '/projects')).projects;
  await call(page, 'PUT', `/projects/${project.id}`, { ...project, ai_policy: 'local_only' });
  // No provider of the list has such a name, but its own server may get one.
  await page.route('**/api/v1/providers', async (route) => {
    const response = await route.fetch();
    const providers = await response.json();
    for (const provider of providers) if (provider.id === 'custom') Object.assign(provider, { name: LONG, named: true, local: false });
    await route.fulfill({ response, json: providers });
  });

  const looks = [
    { language: 'en', scheme: 'light', width: 1360, cloud: 'Cloud', local: 'Local', ask: 'Ask AI', button: /^Model that/ },
    { language: 'zh-CN', scheme: 'dark', width: 860, cloud: '云端', local: '本地', ask: '问 AI', button: /^回答问题的模型/ },
    { language: 'de', scheme: 'light', width: 320, cloud: 'Cloud', local: 'Lokal', ask: 'KI fragen', button: /^Antwortendes/ },
    { language: 'zh-CN', scheme: 'dark', width: 320, cloud: '云端', local: '本地', ask: '问 AI', button: /^回答问题的模型/ },
  ] as const;
  for (const look of looks) {
    await page.setViewportSize({ width: look.width, height: 860 });
    await page.emulateMedia({ colorScheme: look.scheme });
    await speak(page, look.language);
    await page.getByRole('button', { name: look.ask }).first().click();
    await page.getByRole('button', { name: look.button }).click();
    const card = (name: string) => dialog(page).locator('section').filter({ has: page.getByRole('heading', { name }) });
    await expect(card('Ollama').getByRole('radio')).not.toHaveCount(0);
    await endsTheLine(card('Ollama').getByRole('heading'), card('Ollama').getByText(look.local, { exact: true }));
    // A long name gives way. The reason stays below.
    await endsTheLine(card(LONG).getByRole('heading'), card(LONG).getByText(look.cloud, { exact: true }));
    if (look.width === 320) {
      expect(await card(LONG).getByRole('heading').evaluate((name) => name.scrollWidth > name.clientWidth)).toBe(true);
    }
    await check(page, `${ui}-provider-kind-${look.language}-${look.width}`);
    await page.keyboard.press('Escape');
  }
});

test('says the same in the settings', async ({ page, world, model, ui }) => {
  await open(page, world, []);
  await useModel(page, model);
  await call(page, 'PUT', '/providers/deepseek', { base_url: CLOUD, model: 'large', key: 'test-only' });
  // Only the settings are looked at, so nobody is asked at this address.
  await call(page, 'PUT', '/providers/ollama', { base_url: 'http://192.168.77.77:9/v1', model: 'large', key: null });
  await page.reload();
  for (const [width, scheme] of [[1360, 'light'], [860, 'dark'], [320, 'light']] as const) {
    await page.setViewportSize({ width, height: 860 });
    await page.emulateMedia({ colorScheme: scheme });
    await page.reload();
    if (width < 1000) await page.getByRole('button', { name: 'Show projects' }).click();
    await page.getByRole('button', { name: 'Settings' }).first().click();
    await page.getByRole('tab', { name: 'AI services' }).click();
    const row = (name: string) => page.getByRole('list', { name: 'API keys' }).getByRole('listitem').filter({ hasText: name });
    await besideTheButton(row('DeepSeek'), 'Cloud');
    // The longest name, and the mark that it is in use.
    await besideTheButton(row('Custom gateway'), 'Local');
    await besideTheButton(row('Ollama'), 'LAN');
    await row('DeepSeek').scrollIntoViewIfNeeded();
    await check(page, `${ui}-services-kind-${width}`);

    await row('DeepSeek').getByRole('button', { name: 'Set up DeepSeek' }).click();
    await endsTheLine(dialog(page).getByRole('heading', { name: 'DeepSeek' }), dialog(page).getByText('Cloud', { exact: true }));
    await check(page, `${ui}-service-window-${width}`);
    await dialog(page).getByRole('button', { name: 'Close' }).click();

    await page.getByRole('button', { name: 'Add a provider' }).click();
    const provider = dialog(page).getByRole('combobox', { name: 'Provider' });
    await provider.selectOption('ollama');
    await endsTheLine(provider, dialog(page).getByText('LAN', { exact: true }));
    await check(page, `${ui}-service-add-${width}`);
    // Of those without an account of the owner, one's own gateway comes first.
    await expect(provider.locator('optgroup').last().locator('option').first()).toHaveText('Custom gateway (OpenAI-compatible)');
    await provider.selectOption('custom');
    await expect(dialog(page).getByLabel('Name', { exact: true })).toBeVisible();
    await check(page, `${ui}-service-gateway-${width}`);
    await dialog(page).getByRole('button', { name: 'Close' }).click();
    await page.keyboard.press('Escape');
  }
});
