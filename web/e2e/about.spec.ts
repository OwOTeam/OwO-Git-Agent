import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { check } from './checks';
import { widths } from './phones';
import { call, expect, open, test } from './world';

const root = join(import.meta.dirname, '../..');
const { version } = JSON.parse(readFileSync(join(root, 'web/package.json'), 'utf8')) as { version: string };

test('says what the program is, who makes it, and what it is made of', async ({ page, world, ui }) => {
  const asked: string[] = [];
  page.on('request', (request) => asked.push(request.url()));
  await open(page, world, [world.repo('shop')]);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'About' }).click();
  const area = page.getByRole('tabpanel', { name: 'About' });
  await expect(area.getByRole('heading', { name: 'OwO! Git Agent' })).toBeVisible();
  await expect(area.getByText(`Version ${version}`)).toBeVisible();
  const link = (name: string) => area.getByRole('link', { name, exact: true });
  await expect(link('OwOTeam/OwO-Git-Agent')).toHaveAttribute('href', 'https://github.com/OwOTeam/OwO-Git-Agent');
  await check(page, `${ui}-about`);

  const portrait = area.getByRole('img', { name: 'Picture of HanskiJay' });
  await portrait.scrollIntoViewIfNeeded();
  expect(await portrait.evaluate((element: HTMLImageElement) => element.naturalWidth)).toBeGreaterThan(100);
  await expect(link('support@owoblog.com')).toHaveAttribute('href', 'mailto:support@owoblog.com');
  await expect(link('hanskijay.dev')).toHaveAttribute('href', 'https://hanskijay.dev');
  await expect(link('service.owoserver.com')).toHaveAttribute('rel', /noreferrer/);

  await area.getByText('Full text of the licence').click();
  await expect(area.getByRole('region', { name: 'Full text of the licence' })).toContainText('GNU AFFERO GENERAL PUBLIC LICENSE');
  await expect(area.getByRole('region', { name: 'Full text of the licence' })).toContainText('ADDITIONAL TERMS UNDER SECTION 7');
  await area.getByText('Full text of the licence').click();
  await expect(area.getByRole('listitem').filter({ hasText: /^Tokio \d/ })).toBeVisible();
  await area.getByText(/^\d+ used directly$/).click();
  const direct = area.getByRole('list', { name: /used directly/ });
  await expect(direct.getByRole('listitem').filter({ hasText: 'pdfjs-dist' })).toContainText('Apache-2.0');
  await direct.scrollIntoViewIfNeeded();
  await check(page, `${ui}-about-components`);
  await area.getByText(/^\d+ that these need$/).click();
  const needed = area.getByRole('list', { name: /that these need/ }).getByRole('listitem');
  await expect.poll(() => needed.count()).toBeGreaterThan(200);
  // Everything is on this computer. Links are only followed by a click.
  expect(asked.filter((url) => !url.startsWith('http://127.0.0.1') && !url.startsWith('data:') && !url.startsWith('blob:'))).toEqual([]);
});

test('the page about the program fits in every language and on a phone', async ({ page, world, ui }) => {
  await open(page, world, [world.repo('shop')]);
  const settings = await call(page, 'GET', '/settings');
  const names = { 'zh-CN': ['设置', '关于'], de: ['Einstellungen', 'Über'] } as const;
  for (const [language, [button, tab]] of Object.entries(names)) {
    for (const width of widths([1360, 320])) {
      await call(page, 'PUT', '/settings', { ...settings, language, theme: width === 320 ? 'dark' : 'light' });
      await page.setViewportSize({ width: 1360, height: 860 });
      await page.reload();
      await page.getByRole('button', { name: button }).first().click();
      await page.getByRole('tab', { name: tab }).click();
      await expect(page.getByText('OwOTeam/OwO-Git-Agent')).toBeVisible();
      await page.setViewportSize({ width, height: 860 });
      await check(page, `${ui}-about-${language}-${width}`);
      await page.getByRole('link', { name: 'support@owoblog.com' }).scrollIntoViewIfNeeded();
      await check(page, `${ui}-about-developer-${language}-${width}`);
    }
  }
});
