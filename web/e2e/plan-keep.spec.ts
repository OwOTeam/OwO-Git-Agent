import { join } from 'node:path';
import { check } from './checks';
import { CALM, limits, teller, WEEKLY } from './limits';
import { onPhone } from './phones';
import { call, expect, open, test } from './world';

test('reserve settings stay distinct from warnings, validate bounds, and send only changed fields', async ({ page, world, ui }) => {
  const say = teller(world);
  say(36, CALM.left, 44);
  world.env.OWO_GIT_AGENT_CODEX = join(world.folder, 'no-codex');
  limits(world, { claude: [CALM, WEEKLY] });
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  const sent: Record<string, unknown>[] = [];
  await page.route(/\/api\/v1\/plans\/claude$/, async (route) => {
    if (route.request().method() === 'PUT') sent.push(route.request().postDataJSON());
    await route.continue();
  });

  await open(page, world, [repo]);
  await call(page, 'PUT', '/plans/claude', { watched: true, threshold: 30 });
  await page.reload();
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  const claude = page.getByRole('list', { name: 'Subscriptions' }).getByRole('listitem').filter({ hasText: 'Claude Code' });
  await claude.getByRole('button', { name: 'Set up' }).click();

  const dialog = page.getByRole('dialog').last();
  await expect(dialog.getByLabel('Warn me when this much is left')).toHaveValue('30');
  await expect(dialog.getByText('Only reminds you when what is left reaches this share.')).toBeVisible();
  const session = dialog.getByLabel('Keep for yourself (5 hours, %)');
  const week = dialog.getByLabel('Keep for yourself (week, %)');
  await expect(session).toHaveValue('10');
  await expect(week).toHaveValue('5');
  await expect(dialog.getByText('Enter 0 to keep nothing back.')).toBeVisible();
  await expect(dialog.getByLabel('When your reserve is reached')).toHaveValue('stop');
  await expect(dialog).toContainText('Can’t stop Claude Code outside this app yet.');

  await session.fill('91');
  await expect(dialog.getByRole('button', { name: 'Save' })).toBeDisabled();
  await expect(dialog.getByText('Enter a whole number from 0 to 90.')).toBeVisible();

  await session.fill('0');
  await week.fill('20');
  await check(page, `plan-keep-${ui}-en`);
  sent.length = 0;
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => sent).toEqual([{ keep_session: 0, keep_week: 20 }]);

  await page.reload();
  const plans = await call(page, 'GET', '/plans?refresh=false');
  const saved = plans.find((plan: { agent: string }) => plan.agent === 'claude');
  expect(saved).toMatchObject({ watched: true, threshold: 30, keep_session: 0, keep_week: 20 });

  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'Usage' }).click();
  const bars = page.getByRole('list', { name: 'Subscriptions' }).getByRole('meter');
  await expect(bars).toHaveCount(2);
  await expect(bars.first().locator('.quota-bar__kept')).toHaveCount(0);
  await expect(bars.last().locator('.quota-bar__kept')).toHaveAttribute('width', '20%');
  await expect(bars.last().locator('line')).toHaveAttribute('x1', '30%');
  await check(page, `plan-keep-bars-${ui}-en`);

  // German layout, including narrow width when phone checks are enabled.
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, language: 'de' });
  await page.reload();
  await page.getByRole('button', { name: 'Einstellungen' }).first().click();
  await page.getByRole('tab', { name: 'KI-Dienste' }).click();
  await page
    .getByRole('list', { name: 'Abos' })
    .getByRole('listitem')
    .filter({ hasText: 'Claude Code' })
    .getByRole('button', { name: 'Einrichten' })
    .click();
  const german = page.getByRole('dialog').last();
  await expect(german.getByLabel('Für dich behalten (5 Stunden, %)')).toHaveValue('0');
  await expect(german.getByLabel('Für dich behalten (Woche, %)')).toHaveValue('20');
  await check(page, `plan-keep-${ui}-de-1360`);
  await onPhone(page, { width: 320, height: 740 }, () => check(page, `plan-keep-${ui}-de-320`));
});
