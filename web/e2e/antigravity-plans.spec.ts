import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, settled } from './checks';
import { mistakes } from './client';
import { CALM, limits, OTHER, paces, line } from './limits';
import { user } from './pack';
import { call, expect, open, test, type World } from './world';
import { desks, showDesks } from './workshop';

const now = () => Math.floor(Date.now() / 1000);

function fakeAntigravity(world: World) {
  const program = join(world.folder, 'fake-agy');
  const reset5h = new Date((now() + 140 * 60) * 1000).toISOString();
  const resetWeek = new Date((now() + 4 * 24 * 60 * 60) * 1000).toISOString();
  const body = JSON.stringify({
    status: 'SUCCESS',
    command: {
      name: 'usage',
      data: {
        groups: [
          {
            name: 'Gemini Models',
            buckets: [
              { id: 'gemini-weekly', window: 'weekly', remaining_fraction: 0.8488943576812744, reset_time: resetWeek },
              { id: 'gemini-5h', window: '5h', remaining_fraction: 0.9438368678092957, reset_time: reset5h },
            ],
          },
          {
            name: 'Claude and GPT models',
            buckets: [
              { id: '3p-weekly', window: 'weekly', remaining_fraction: 1 },
              { id: '3p-5h', window: '5h', remaining_fraction: 1 },
            ],
          },
        ],
      },
    },
  });
  writeFileSync(program, `#!/bin/sh\nprintf '%s\\n' '${body}'\n`, { mode: 0o755 });
  world.env.OWO_GIT_AGENT_ANTIGRAVITY = program;
  mkdirSync(join(user(world), '.gemini/config'), { recursive: true });
}

test('Antigravity is hidden when agy is not installed', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  const list = page.getByRole('list', { name: 'Subscriptions' });
  await expect(list).toBeVisible();
  await expect(list.getByRole('listitem').filter({ hasText: 'Antigravity' })).toHaveCount(0);
});

test('Antigravity subscription window omits task controls and saves only changed reserves', async ({ page, world, ui }) => {
  fakeAntigravity(world);
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  const sent: Record<string, unknown>[] = [];
  await page.route(/\/api\/v1\/plans\/antigravity$/, async (route) => {
    if (route.request().method() === 'PUT') sent.push(route.request().postDataJSON());
    await route.continue();
  });

  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();

  const row = page.getByRole('list', { name: 'Subscriptions' }).getByRole('listitem').filter({ hasText: 'Antigravity' });
  await expect(row).toContainText('Gemini Models · 5 hours: 94% left · Week: 84% left');
  await expect(row).toContainText('Claude and GPT models · 5 hours: 100% left · Week: 100% left');
  await row.getByRole('button', { name: 'Set up' }).click();

  const dialog = page.getByRole('dialog').last();
  await expect(dialog.getByLabel('Model')).toHaveCount(0);
  await expect(dialog.getByLabel('How hard it thinks')).toHaveCount(0);
  await expect(dialog.getByLabel('When your reserve is reached')).toHaveCount(0);
  await expect(dialog).toContainText('Can’t stop Antigravity outside this app.');
  const session = dialog.getByLabel('Keep for yourself (5 hours, %)');
  const week = dialog.getByLabel('Keep for yourself (week, %)');
  await expect(session).toHaveValue('10');
  await expect(week).toHaveValue('5');

  // Toggle MCP connection directly from the subscription window.
  const tools = dialog.getByRole('switch', { name: 'Antigravity in the terminal may use this program' });
  await expect(tools).not.toBeChecked();
  // It is on once the program has written it down, and not at the click.
  await tools.click();
  await expect(tools).toBeChecked();
  const configFile = join(user(world), '.gemini/config/mcp_config.json');
  await expect.poll(() => JSON.parse(readFileSync(configFile, 'utf8')).mcpServers['owo-git-agent'].timeoutSeconds).toBe(1800);

  await session.fill('15');
  await week.fill('8');
  await page.setViewportSize({ width: 1360, height: 860 });
  await settled(page);
  await check(page, `antigravity-plan-${ui}-en-1360`);
  sent.length = 0;
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => sent).toEqual([{ keep_session: 15, keep_week: 8 }]);

  for (const plan of await call(page, 'GET', '/plans?refresh=false')) expect(mistakes('Plan', plan)).toEqual([]);

  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, language: 'de' });
  await page.reload();
  // In a narrow window, one of the interfaces keeps this button in a drawer.
  await page.getByRole('button', { name: 'Einstellungen' }).first().click();
  await page.setViewportSize({ width: 860, height: 860 });
  await page.getByRole('tab', { name: 'KI-Dienste' }).click();
  await page
    .getByRole('list', { name: 'Abos' })
    .getByRole('listitem')
    .filter({ hasText: 'Antigravity' })
    .getByRole('button', { name: 'Einrichten' })
    .click();
  const german = page.getByRole('dialog').last();
  await expect(german.getByLabel('Für dich behalten (5 Stunden, %)')).toHaveValue('15');
  await expect(german.getByLabel('Für dich behalten (Woche, %)')).toHaveValue('8');
  await expect(german.getByLabel('Modell')).toHaveCount(0);
  await settled(page);
  await check(page, `antigravity-plan-${ui}-de-860`);
});

test('paces row shows Antigravity groups without overflow at 1360 and 860', async ({ page, world, ui }) => {
  fakeAntigravity(world);
  limits(world, {
    claude: [CALM],
    codex: [OTHER],
    antigravity: [
      { minutes: 300, scope: 'Gemini Models', left: 140, read: [[120, 1], [60, 3], [1, 6]] },
      { minutes: 10_080, scope: 'Gemini Models', left: 5000, read: [[3000, 4], [1500, 10], [1, 16]] },
      { minutes: 300, scope: 'Claude and GPT models', left: null, read: [[1, 0]] },
      { minutes: 10_080, scope: 'Claude and GPT models', left: null, read: [[1, 0]] },
    ],
  });
  await page.setViewportSize({ width: 1360, height: 860 });
  await desks(page, world, 'en');
  await expect(line(page)).toContainText('Antigravity');
  await expect(line(page)).toContainText('Gemini Models');
  await line(page).click();

  const card = paces(page).getByRole('group', { name: 'Antigravity', exact: true });
  await expect(card.getByRole('button', { name: 'Gemini Models', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(card.locator('.pace__hero strong')).toHaveText('94% left');
  await card.getByRole('button', { name: 'Claude and GPT models', exact: true }).click();
  await expect(card.locator('.pace__hero strong')).toHaveText('100% left');
  await settled(page);
  await check(page, `antigravity-paces-${ui}-en-1360`);

  await page.setViewportSize({ width: 860, height: 860 });
  await settled(page);
  await expect(line(page)).toBeVisible();
  await line(page).click();
  await check(page, `antigravity-paces-${ui}-en-860`);

  await showDesks(page, 'de');
  await expect(line(page)).toContainText('Antigravity');
  await line(page).click();
  const germanCard = paces(page).getByRole('group', { name: 'Antigravity', exact: true });
  await expect(germanCard.getByRole('button', { name: 'Gemini Models', exact: true })).toBeVisible();
  await expect(germanCard.getByRole('button', { name: 'Claude and GPT models', exact: true })).toBeVisible();
  await settled(page);
  await check(page, `antigravity-paces-${ui}-de-860`);
});
