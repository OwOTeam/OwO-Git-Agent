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

test('says below the name whether a provider is local or in the cloud', async ({ page, world, model, ui }) => {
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
    { language: 'en', scheme: 'light', width: 1360, local: 'Local', ask: 'Ask AI', button: /^Model that/ },
    { language: 'zh-CN', scheme: 'dark', width: 860, local: '本地', ask: '问 AI', button: /^回答问题的模型/ },
    { language: 'de', scheme: 'light', width: 320, local: 'Lokal', ask: 'KI fragen', button: /^Antwortendes/ },
    { language: 'zh-CN', scheme: 'dark', width: 320, local: '本地', ask: '问 AI', button: /^回答问题的模型/ },
  ] as const;
  for (const look of looks) {
    await page.setViewportSize({ width: look.width, height: 860 });
    await page.emulateMedia({ colorScheme: look.scheme });
    await speak(page, look.language);
    await page.getByRole('button', { name: look.ask }).first().click();
    await page.getByRole('button', { name: look.button }).click();
    const provider = dialog(page).locator('select');
    await provider.selectOption({ label: 'Ollama' });
    await expect(dialog(page).locator('.field').first()).toContainText(look.local);
    // The project must not leave this computer. The list says which ones would.
    await expect(provider.locator('optgroup option', { hasText: LONG })).toBeDisabled();
    await expect(provider.locator('optgroup option', { hasText: 'DeepSeek' })).toBeDisabled();
    await check(page, `${ui}-provider-kind-${look.language}-${look.width}`);
    await page.keyboard.press('Escape');
  }
});

test('the name of a model can be typed when nobody says which ones there are', async ({ page, world, model, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await useModel(page, model);
  await call(page, 'PUT', '/providers/deepseek', { base_url: CLOUD, model: 'large', key: 'test-only' });
  await page.reload();
  await page.getByRole('button', { name: 'Ask AI' }).first().click();
  await page.getByRole('button', { name: /^Model that/ }).click();
  await dialog(page).locator('select').selectOption({ label: 'DeepSeek' });
  await expect(dialog(page)).toContainText('Cloud · API key');
  await expect(dialog(page)).toContainText('The list could not be loaded');
  await dialog(page).getByRole('combobox', { name: 'Model' }).fill('one-of-my-own');
  const use = dialog(page).getByRole('button', { name: 'Use this model' });
  await expect(use).toBeEnabled();
  await check(page, `${ui}-provider-kind-unlisted`);
  await use.click();
  await expect(page.getByRole('button', { name: /^Model that/ })).toContainText('DeepSeek · one-of-my-own');
});

test('a provider without a key cannot replace the default', async ({ page, world, model }) => {
  await open(page, world, []);
  await useModel(page, model);
  await page.reload();
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  await page.getByRole('button', { name: 'Add a provider' }).click();
  const box = dialog(page);
  await box.getByRole('combobox', { name: 'Provider' }).selectOption('deepseek');
  const save = box.getByRole('button', { name: 'Save and use' });
  await expect(save).toBeDisabled();
  await expect(box).toContainText('Enter an API key to switch from Custom gateway.');
  const key = box.getByLabel(/^API key/);
  await key.fill('   ');
  await key.press('Enter');
  await expect(save).toBeDisabled();
  expect((await call(page, 'GET', '/settings')).default_provider).toBe('custom');
  await key.fill('test-only');
  await expect(save).toBeEnabled();
  await box.getByRole('combobox', { name: 'Provider' }).selectOption('openai');
  await expect(key).toHaveValue('');
  await expect(save).toBeDisabled();
  await expect(box.locator('footer').getByRole('button', { name: 'Save and use' })).toBeInViewport();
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
    await expect(dialog(page).getByRole('button', { name: 'Save and use' })).toBeEnabled();
    await endsTheLine(dialog(page).getByRole('heading', { name: 'DeepSeek' }), dialog(page).getByText('Cloud', { exact: true }));
    await check(page, `${ui}-service-window-${width}`);
    await dialog(page).getByRole('button', { name: 'Close' }).click();

    await page.getByRole('button', { name: 'Add a provider' }).click();
    const provider = dialog(page).getByRole('combobox', { name: 'Provider' });
    await provider.selectOption('ollama');
    await endsTheLine(provider, dialog(page).getByText('LAN', { exact: true }));
    await check(page, `${ui}-service-add-${width}`);
    // Of those without an account of the owner, one's own gateway comes first.
    await expect(provider.locator('optgroup').last().locator('option').first()).toHaveText('Custom gateway');
    await provider.selectOption('custom');
    await expect(dialog(page).getByLabel(/^Name/)).toBeVisible();
    await check(page, `${ui}-service-gateway-${width}`);
    await dialog(page).getByRole('button', { name: 'Close' }).click();
    await page.keyboard.press('Escape');
  }
});

test('OpenAI and ChatGPT stand apart by who pays', async ({ page, world, model, ui }) => {
  await open(page, world, []);
  await useModel(page, model);
  for (const id of ['openai', 'deepseek']) await call(page, 'PUT', `/providers/${id}`, { base_url: CLOUD, model: 'large', key: 'test-only' });
  // As after a sign-in.
  await page.route('**/api/v1/providers', async (route) => {
    const response = await route.fetch();
    const providers = await response.json();
    for (const provider of providers) if (provider.id === 'chatgpt') provider.ready = true;
    await route.fulfill({ response, json: providers });
  });
  const looks = [
    { language: 'en', width: 1360, label: 'Questions and commit messages', groups: ['Subscriptions', 'API keys', 'Your own machines'], hint: 'A subscription does not cover it.' },
    { language: 'zh-CN', width: 860, label: '问 AI、写提交说明', groups: ['订阅账号', 'API 密钥', '自己的设备'], hint: '和订阅是两回事' },
    { language: 'de', width: 320, label: 'Fragen und Commit-Nachrichten', groups: ['Abos', 'API-Schlüssel', 'Eigene Geräte'], hint: 'Ein Abo deckt das nicht ab.' },
  ] as const;
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), default_provider: 'openai' });
  for (const look of looks) {
    await page.setViewportSize({ width: look.width, height: 860 });
    await speak(page, look.language);
    if (look.width < 1000) await page.getByRole('button', { name: /^(Show projects|显示项目列表|Projekte anzeigen)/ }).first().click();
    await page.getByRole('button', { name: /^(Settings|设置|Einstellungen)$/ }).first().click();
    await page.getByRole('tab', { name: /^(AI services|AI 服务|KI-Dienste)$/ }).click();
    const list = page.getByRole('combobox', { name: look.label });
    await expect(list.locator('optgroup')).toHaveCount(look.groups.length);
    expect(await list.locator('optgroup').evaluateAll((groups) => groups.map((group) => (group as HTMLOptGroupElement).label))).toEqual(look.groups);
    await expect(list.locator('optgroup').nth(0).locator('option')).toHaveText(['ChatGPT']);
    await expect(list.locator('optgroup').nth(1).locator('option')).toContainText(['OpenAI API', 'DeepSeek']);
    await expect(dialog(page).getByText(look.hint)).toBeVisible();
    await check(page, `${ui}-services-paid-${look.language}-${look.width}`);
    await page.keyboard.press('Escape');
  }
});
