import type { Locator } from '@playwright/test';
import { check, colourOf } from './checks';
import { DAY, dayAgo, earlier, openUsage, start, write } from './spent';
import { call, expect, test, useModel } from './world';

const now = () => Math.floor(Date.now() / 1000);

/** Local models with their times, failures, and agents that are paid in different ways. */
function several(project: string) {
  const line = (days: number, provider: string, model: string, more: object) => ({
    at: now() - days * DAY,
    project,
    provider,
    model,
    local: provider === 'ollama',
    feature: 'chat',
    tokens: { input: 4000, cached: 0, cache_write: 0, output: 1200 },
    cost: 0,
    ...more,
  });
  const failed = (days: number, provider: string, model: string, code: string) =>
    line(days, provider, model, { tokens: null, failed: code, reached: false });
  const task = (provider: string, model: string, more: object) => line(1, provider, model, { feature: 'task', ...more });
  return [
    line(1, 'ollama', 'gpt-oss:20b-with-a-name-that-is-rather-long', { time: 75_000, writing: 30_000 }),
    line(2, 'ollama', 'gpt-oss:20b-with-a-name-that-is-rather-long', { time: 50_000, writing: 18_000 }),
    line(1, 'ollama', 'half-known', { time: 3_000, writing: 24_000 }),
    line(3, 'ollama', 'half-known', {}),
    failed(1, 'ollama', 'qwen3:8b', 'ai_unreachable'),
    failed(1, 'ollama', 'qwen3:8b', 'ai_unreachable'),
    failed(4, 'anthropic', 'claude-sonnet-5-6', 'ai_key_rejected'),
    task('claude-code', 'claude-opus-5-6', { paid: 'plan' }),
    line(6, 'claude-code', 'claude-opus-5-6', { feature: 'task', paid: 'plan' }),
    task('claude-code', 'claude-sonnet-5-6', { paid: 'key', cost: 1_240_000_000 }),
    task('codex', 'gpt-5.5', { paid: 'key', cost: 310_000_000 }),
  ];
}

test('local models and failures have groups of their own', async ({ page, world, ui }) => {
  const id = await start(page, world);
  await openUsage(page);
  await expect(page.getByText('No AI was used in this period')).toBeVisible();
  earlier(world, id, several(id));
  await page.reload();
  await openUsage(page);

  const local = page.getByRole('list', { name: 'Local models' });
  const long = local.getByRole('listitem').filter({ hasText: 'gpt-oss' });
  await expect(long).toContainText('2 requests · 8K tokens sent, 2.4K received');
  await expect(long).toContainText('2 min 5 sec in total · 50 tokens per second');
  // An earlier version did not look at the clock.
  await expect(local.getByRole('listitem').filter({ hasText: 'qwen3:8b' })).toContainText('The time was not recorded');
  // Only some of them were measured: the time does not belong to all.
  await expect(local.getByRole('listitem').filter({ hasText: 'half-known' })).toContainText('1 of them took 3 sec · 50 tokens per second');
  await expect(page.getByRole('list', { name: 'By model' })).not.toContainText('gpt-oss');

  const failures = page.getByRole('list', { name: 'Failed requests' });
  await expect(failures.getByRole('listitem')).toHaveCount(2);
  await expect(failures.getByRole('listitem').first()).toContainText('The model cannot be reached');
  await expect(failures.getByRole('listitem').first()).toContainText('2 times');
  await expect(failures.getByRole('listitem').last()).toContainText('does not accept the API key');
  // They are in none of the numbers: 39 from before, and four local ones.
  await expect(page.locator('.usage-total')).toContainText('Requests43');
  await local.scrollIntoViewIfNeeded();
  await check(page, `${ui}-usage-local`);
  await failures.scrollIntoViewIfNeeded();
  await check(page, `${ui}-usage-failed`);
});

test('says that no local model was used', async ({ page, world, ui }) => {
  const id = await start(page, world);
  const tokens = { input: 4000, cached: 0, cache_write: 0, output: 1200 };
  const line = { project: id, feature: 'chat', tokens };
  const cloud = { ...line, at: now() - DAY, provider: 'anthropic', model: 'claude-sonnet-5-6', local: false, cost: 20_000_000 };
  write(world, [cloud]);
  await page.reload();
  await openUsage(page);
  await expect(page.getByText('Not used yet')).toBeVisible();
  await expect(page.getByRole('list', { name: 'Failed requests' })).toHaveCount(0);
  await check(page, `${ui}-usage-no-local`);

  // Used before, though not lately.
  write(world, [cloud, { ...line, at: now() - 200 * DAY, provider: 'ollama', model: 'qwen3:8b', local: true, cost: 0 }]);
  await page.reload();
  await openUsage(page);
  await expect(page.getByText('Not used in this period')).toBeVisible();
});

test('a request that fails is written down', async ({ page, world, model }) => {
  await start(page, world);
  await useModel(page, model);
  model.reply = 'An answer';
  const ask = async (question: string) => {
    await page.getByLabel('Your question').fill(question);
    await page.getByRole('button', { name: 'Send' }).click();
  };
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await ask('Why?');
  await expect(page.locator('.source-line')).toBeVisible();
  // Now nobody is there any more.
  await call(page, 'PUT', '/providers/custom', { base_url: 'http://127.0.0.1:9', model: 'large', key: null });
  await ask('And now?');
  await expect(page.getByText('The model cannot be reached').first()).toBeVisible();
  await openUsage(page);
  const failures = page.getByRole('list', { name: 'Failed requests' });
  await expect(failures).toContainText('1 time');
  await expect(page.locator('.usage-total')).toContainText('Requests1');
  await expect(page.getByRole('list', { name: 'Local models' })).toContainText('large');
});

test('tells a subscription from a key', async ({ page, world, ui }) => {
  const id = await start(page, world);
  earlier(world, id, several(id));
  await page.reload();
  await openUsage(page);
  await page.getByRole('group', { name: 'Source' }).getByRole('button', { name: 'Tasks from here' }).click();
  const agents = page.getByRole('list', { name: 'By agent' });
  await expect(agents.getByRole('listitem')).toHaveCount(5);
  const row = (text: string) => agents.getByRole('listitem').filter({ hasText: text });
  await expect(row('Subscription')).toContainText('10.4K tokens');
  await expect(row('claude-sonnet-5-6')).toContainText('API key');
  await expect(row('claude-sonnet-5-6')).toContainText('$1.24');
  await expect(row('Payment unknown')).toHaveCount(2);
  await expect(row('Payment unknown').first()).toContainText('Cost unknown');
  expect(await colourOf(agents.getByText('Payment unknown').first())).toBe('grey');
  await expect(page.locator('.usage-total')).toContainText('at least $1.55');
  await expect(page.getByText(/^The cost of 2 entries is unknown/)).toBeVisible();
  // There is a price now, so the calendar can show it.
  await expect(page.getByRole('application', { name: /^Tokens per day/ })).toBeVisible();
  await page.getByRole('group', { name: 'What is counted' }).getByRole('button', { name: 'Cost' }).click();
  await expect(page.getByRole('application', { name: /^Cost per day/ })).toBeVisible();
  // A day whose price is missing is different from a day paid by a plan.
  const unknown = page.locator(`[data-day="${dayAgo(2)}"]`);
  await expect(unknown.locator('i')).toHaveCSS('border-top-style', 'dashed');
  await expect(page.locator('.heat__legend')).toContainText('Cost unknown');
  await unknown.hover();
  await expect(page.locator('.heat').getByRole('status')).toContainText('Cost unknown');
  await expect(page.locator(`[data-day="${dayAgo(6)}"] i`)).toHaveCSS('border-top-style', 'solid');
  // Only the subscription was used on that day.
  await page.locator(`[data-day="${dayAgo(6)}"]`).hover();
  await expect(page.locator('.heat').getByRole('status')).toContainText('Part of your subscription');
  await page.mouse.move(0, 0);
  await agents.scrollIntoViewIfNeeded();
  await check(page, `${ui}-usage-paid`);
});

/** Costs that lie on the name or on the tag of their row. Nothing scrolls or is cut then, so `check` does not see it. */
const covered = (list: Locator) =>
  list.locator('li').evaluateAll((rows) =>
    rows.flatMap((row) => {
      const cost = row.querySelector('.usage-list__cost')!;
      const its = cost.getBoundingClientRect();
      const on = [...row.querySelectorAll('.usage-list__name > *')].some((part) => {
        const box = part.getBoundingClientRect();
        return box.right > its.left && box.left < its.right && box.bottom > its.top && box.top < its.bottom;
      });
      return on ? [row.textContent] : [];
    }),
  );

test('the groups fit everywhere', async ({ page, world, ui }) => {
  test.slow();
  const id = await start(page, world);
  earlier(world, id, several(id));
  for (const look of [
    { language: 'de', scheme: 'dark', width: 1360, settings: 'Einstellungen', usage: 'Nutzung', agents: 'Aufgaben von hier', failed: 'Fehlgeschlagene Anfragen', local: 'Lokale Modelle', by: 'Nach Agent' },
    { language: 'zh-CN', scheme: 'light', width: 860, settings: '设置', usage: '用量', agents: '派出的任务', failed: '失败的请求', local: '本地模型', by: '按智能体' },
    { language: 'de', scheme: 'light', width: 320, settings: 'Einstellungen', usage: 'Nutzung', agents: 'Aufgaben von hier', failed: 'Fehlgeschlagene Anfragen', local: 'Lokale Modelle', by: 'Nach Agent' },
    { language: 'zh-CN', scheme: 'dark', width: 320, settings: '设置', usage: '用量', agents: '派出的任务', failed: '失败的请求', local: '本地模型', by: '按智能体' },
  ] as const) {
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: 1360, height: 860 });
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language: look.language });
    await page.reload();
    await page.getByRole('button', { name: look.settings }).first().click();
    await page.getByRole('tab', { name: look.usage }).click();
    await page.setViewportSize({ width: look.width, height: 860 });
    const name = `${look.language}-${look.width}`;
    await page.getByRole('list', { name: look.local }).scrollIntoViewIfNeeded();
    await check(page, `${ui}-usage-local-${name}`);
    await page.getByRole('list', { name: look.failed }).scrollIntoViewIfNeeded();
    await check(page, `${ui}-usage-failed-${name}`);
    await page.getByRole('button', { name: look.agents, exact: true }).click();
    // It may come to rest on the calendar, which then describes a day.
    await page.mouse.move(0, 0);
    await page.getByRole('list', { name: look.by }).scrollIntoViewIfNeeded();
    await check(page, `${ui}-usage-paid-${name}`);
    expect(await covered(page.getByRole('list', { name: look.by }))).toEqual([]);
  }
});
