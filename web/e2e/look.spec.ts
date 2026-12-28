import type { Page } from '@playwright/test';
import type { InterfaceId } from '../src/api/types';
import { check } from './checks';
import { call, diverged, expect, open, test, useModel, type World } from './world';

interface Look {
  language: 'en' | 'zh-CN' | 'de';
  scheme: 'light' | 'dark';
  width: number;
  tabs: [string, string, string];
}

async function prepare(page: Page, world: World, look: Look) {
  await page.emulateMedia({ colorScheme: look.scheme });
  await page.setViewportSize({ width: look.width, height: 860 });
  return async (repos: Parameters<typeof open>[2]) => {
    await open(page, world, repos);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language: look.language });
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('data-theme', look.scheme);
    await expect(page.locator('html')).toHaveAttribute('lang', look.language);
  };
}

const EN: Look['tabs'] = ['Changes', 'History', 'Branches and backups'];
const ZH: Look['tabs'] = ['改动', '历史', '分支与备份'];
const DE: Look['tabs'] = ['Änderungen', 'Verlauf', 'Branches und Sicherungen'];
const LOOKS: Look[] = [
  { language: 'en', scheme: 'light', width: 1360, tabs: EN },
  { language: 'zh-CN', scheme: 'dark', width: 1360, tabs: ZH },
  { language: 'en', scheme: 'dark', width: 1920, tabs: EN },
  { language: 'de', scheme: 'dark', width: 1024, tabs: DE },
  { language: 'zh-CN', scheme: 'light', width: 768, tabs: ZH },
  { language: 'de', scheme: 'light', width: 390, tabs: DE },
  { language: 'zh-CN', scheme: 'light', width: 320, tabs: ZH },
];

/** Shows the merge-or-rebase preview for `main`. */
async function showPlan(page: Page, ui: InterfaceId) {
  if (ui === 'glass') {
    await page.locator('.left .rows').first().getByRole('button', { name: /^main/ }).click();
    await expect(page.locator('.way')).toHaveCount(2);
    return page.locator('.way .btn').first();
  }
  await page.getByRole('button', { name: /main.*topic/ }).click();
  await expect(page.locator('.option')).toHaveCount(2);
  return page.locator('.option .button').first();
}

for (const look of LOOKS) {
  const title = `${look.language}, ${look.scheme}, ${look.width}px`;
  const prefix = `${look.language}-${look.scheme}-${look.width}`;

  test(`daily views look right: ${title}`, async ({ page, world, ui }) => {
    const start = await prepare(page, world, look);
    const repo = diverged(world, 'online-shop');
    repo.git('merge', '-q', '--no-edit', '-X', 'ours', 'main');
    repo.git('tag', 'v1.0');
    repo.write('src/components/navigation/a-rather-long-file-name-for-a-menu.tsx', 'export const Menu = () => null;\n');
    repo.write('greeting.txt', 'title\nguten Tag\nend\n');
    const others = ['notes', 'a-project-with-a-very-long-name-that-has-to-be-cut'].map((name) => world.repo(name));
    await start([repo, ...others]);
    for (const [at, tab] of look.tabs.entries()) {
      await page.getByRole('tab', { name: tab }).click();
      await page.waitForLoadState('networkidle');
      await check(page, `${ui}-${prefix}-${at + 1}`);
    }
    if (ui === 'glass' && look.width < 1024) {
      // The other side, and the project list on top of everything.
      await page.getByRole('tab', { name: look.tabs[0] }).click();
      await page.locator('.left .pickrow').first().click();
      await check(page, `${ui}-${prefix}-8-right`);
      // On phones "Back" takes the place of the button for the list.
      if (look.width < 650) await page.locator('.top .icon-btn:visible').first().click();
      await page.locator('.side-toggle').click();
      await check(page, `${ui}-${prefix}-9-side`);
    }
  });

  test(`decisions and panels look right: ${title}`, async ({ page, world, ui, model }) => {
    const start = await prepare(page, world, look);
    await start([diverged(world, 'online-shop')]);
    await useModel(page, model);
    model.reply = JSON.stringify({
      summary: 'Both sides changed the greeting. The texts can be combined into one line without losing anything.',
      checks: ['Run the greeting test', 'Read the line once more'],
      conflicts: [{ number: 1, choice: 'custom', content: 'hello from both', reason: 'Keeps both.', confidence: 'low' }],
    });
    await page.getByRole('tab', { name: look.tabs[2] }).click();
    const merge = await showPlan(page, ui);
    await check(page, `${ui}-${prefix}-4-plan`);
    await merge.click();
    // The message about the conflicts would cover part of the picture.
    // The bar of the waiting merge is a status, too, and it comes first.
    await page.locator('.toast, .notice').getByRole('button').last().click();
    const file = page.getByRole('button', { name: /greeting\.txt/ }).first();
    await expect(file).toBeVisible();
    if (ui === 'glass' && look.width < 1024) await check(page, `${ui}-${prefix}-5-conflict-left`);
    await file.click();
    await expect(page.locator('.code-field textarea')).toBeVisible();
    await check(page, `${ui}-${prefix}-5-conflict`);
    await page.getByRole('button', { name: /^(Suggest with AI|让 AI 给出建议|KI-Vorschlag)$/ }).click();
    await expect(page.locator('.code-field textarea')).toHaveValue('hello from both\n');
    await check(page, `${ui}-${prefix}-5-suggestion`);
    await page.keyboard.press('Control+,');
    await expect(page.getByRole('dialog')).toBeVisible();
    await check(page, `${ui}-${prefix}-6-settings`);
    await page.getByRole('dialog').getByRole('tab', { name: /AI|KI/ }).click();
    await expect(page.locator('.rehearse-list')).toBeVisible();
    await check(page, `${ui}-${prefix}-7-services`);
    await page.getByRole('button', { name: /^(Add a provider|添加提供商|Anbieter hinzufügen)$/ }).click();
    await expect(page.locator('input[type=password]')).toBeVisible();
    await check(page, `${ui}-${prefix}-7-models`);
  });
}

test('stays usable with text twice as large', async ({ page, world, ui }) => {
  const look: Look = { language: 'de', scheme: 'light', width: 1360, tabs: DE };
  const start = await prepare(page, world, look);
  await page.addInitScript(() => {
    addEventListener('DOMContentLoaded', () => {
      document.documentElement.style.fontSize = '200%';
    });
  });
  const repo = diverged(world, 'online-shop');
  repo.write('greeting.txt', 'title\nguten Tag\nend\n');
  await start([repo]);
  expect(await page.evaluate(() => getComputedStyle(document.body).fontSize)).toMatch(/^(28|30)px$/);
  for (const [at, tab] of look.tabs.entries()) {
    await page.getByRole('tab', { name: tab }).click();
    await page.waitForLoadState('networkidle');
    await check(page, `${ui}-large-text-${at + 1}`);
  }
});

test('stays usable in high contrast and without motion', async ({ page, world, ui }) => {
  const look: Look = { language: 'en', scheme: 'dark', width: 1360, tabs: EN };
  const start = await prepare(page, world, look);
  await page.emulateMedia({ colorScheme: 'dark', forcedColors: 'active', reducedMotion: 'reduce' });
  await start([diverged(world, 'online-shop')]);
  await expect(page.locator('html')).toHaveAttribute('data-motion', 'off');
  await page.getByRole('tab', { name: EN[2] }).click();
  const merge = await showPlan(page, ui);
  await merge.click();
  await page.getByRole('button', { name: /greeting\.txt/ }).first().click();
  await expect(page.locator('.code-field textarea')).toBeVisible();
  // Nothing moves, so everything is in place at once.
  const running = await page.evaluate(
    () => document.getAnimations().filter((animation) => Number(animation.effect?.getTiming().duration) > 1).length,
  );
  expect(running).toBe(0);
  await check(page, `${ui}-high-contrast`);
});

test('controls show their state in high contrast', async ({ page, world }) => {
  await page.emulateMedia({ forcedColors: 'active' });
  await open(page, world, [world.repo('a')]);
  // High contrast removes colours and gradients, so a mark drawn with them is gone.
  await page.evaluate(() => {
    const box = document.createElement('div');
    for (const type of ['checkbox', 'radio']) {
      for (const state of ['off', 'on', 'some']) {
        const input = Object.assign(document.createElement('input'), { type, id: `${type}-${state}`, name: type + state });
        input.checked = state === 'on';
        input.indeterminate = state === 'some' && type === 'checkbox';
        box.append(input);
      }
    }
    box.append(Object.assign(document.createElement('select'), { id: 'choice' }));
    // On top of everything, and outside the part that React looks after.
    Object.assign(box.style, { position: 'fixed', inset: '0 auto auto 0', zIndex: '99' });
    document.body.append(box);
  });
  const picture = async (id: string) => (await page.locator(`#${id}`).screenshot()).toString('base64');
  const off = await picture('checkbox-off');
  expect(await picture('checkbox-on'), 'a tick').not.toBe(off);
  expect(await picture('checkbox-some'), 'a dash').not.toBe(off);
  expect(await picture('radio-on'), 'a dot').not.toBe(await picture('radio-off'));
  // Without the arrow of the system it would look like a text field.
  expect(await page.locator('#choice').evaluate((element) => getComputedStyle(element).appearance)).not.toBe('none');
});

/** Theme buttons are radios in one interface and a segmented control in the other. */
const choice = (page: Page, ui: InterfaceId, name: string) =>
  page.getByRole('dialog').getByRole(ui === 'glass' ? 'button' : 'radio', { name, exact: true });

test('follows the system live, and an explicit choice wins', async ({ page, world, ui }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await open(page, world, [world.repo('a')]);
  const html = page.locator('html');
  await expect(html).toHaveAttribute('data-theme', 'light');
  await page.emulateMedia({ colorScheme: 'dark' });
  await expect(html).toHaveAttribute('data-theme', 'dark');
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await choice(page, ui, 'Light').click();
  await expect(html).toHaveAttribute('data-theme', 'light');
  await page.reload();
  await expect(html).toHaveAttribute('data-theme', 'light');
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('combobox', { name: 'Language', exact: true }).selectOption('de');
  await expect(page.getByRole('heading', { name: 'Einstellungen' })).toBeVisible();
});

test('changes to the other interface and keeps everything', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  await open(page, world, [repo]);
  await page.getByLabel('Commit message').fill('wip: kept');
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const other = ui === 'glass' ? 'classic' : 'glass';
  await choice(page, ui, ui === 'glass' ? 'Classic' : 'Glass').click();
  await expect(page.locator('html')).toHaveAttribute('data-interface', other);
  await expect(page.getByLabel('Commit message')).toHaveValue('wip: kept');
  // The styles of only one interface are loaded.
  const styles = await page.evaluate(() => [...document.styleSheets].map((sheet) => sheet.href ?? '').join());
  expect(styles).toContain(other);
  expect(styles).not.toContain(ui);
});

test('dark change markers, inactive actions and input corners', async ({ page, world, ui }) => {
  const start = await prepare(page, world, { language: 'en', scheme: 'dark', width: 1360, tabs: EN });
  const repo = world.repo('marker');
  repo.write('first.txt', 'first\n');
  repo.commit('first');
  repo.write('new.txt', 'new\n');
  await start([repo]);
  const marker = page.locator('.change-part .kind').filter({ hasText: /^U$/ });
  const commit = page.locator('.commit-box, .composer').getByRole('button', { name: /^Commit/ }).first();
  await expect(commit).toBeDisabled();
  // In glass its ground is fainter than that of a button that can be pressed.
  if (ui === 'glass') await expect(commit).not.toHaveCSS('background-color', await page.getByRole('button', { name: 'Stage all' }).evaluate((one) => getComputedStyle(one).backgroundColor));
  else await expect(commit).toHaveCSS('border-style', 'dashed');
  await expect(commit).toHaveCSS('opacity', '1');
  await expect(marker).toBeVisible();
  const contrast = await marker.evaluate((item) => {
    const pen = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
    const luminance = (value: string) => {
      pen.clearRect(0, 0, 1, 1);
      pen.fillStyle = value;
      pen.fillRect(0, 0, 1, 1);
      const [r, g, b, alpha] = pen.getImageData(0, 0, 1, 1).data;
      if (!alpha) throw Error('A marker needs a background');
      const linear = (v: number) => v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
      return 0.2126 * linear(r! / 255) + 0.7152 * linear(g! / 255) + 0.0722 * linear(b! / 255);
    };
    const { color, backgroundColor } = getComputedStyle(item);
    return (luminance(color) + 0.05) / (luminance(backgroundColor) + 0.05);
  });
  expect(contrast).toBeGreaterThanOrEqual(4.5);
  await page.getByRole('tab', { name: EN[2] }).click();
  const search = page.getByRole('searchbox', { name: 'Filter branches' });
  const frame = ui === 'glass' ? page.locator('.find').filter({ has: search }) : search;
  await expect(frame).toHaveCSS('border-top-left-radius', ui === 'glass' ? '999px' : '8px');
  await expect(page.getByRole('textbox', { name: /^Name of a new branch/ }))
    .toHaveCSS('border-top-left-radius', ui === 'glass' ? '14px' : '8px');
  await page.keyboard.press('Control+,');
  await page.getByRole('tab', { name: 'Skills' }).click();
  await expect(page.getByRole('searchbox', { name: 'Filter by name, purpose or author' }))
    .toHaveCSS('border-top-left-radius', ui === 'glass' ? '999px' : '8px');
  await page.getByRole('tab', { name: 'About' }).click();
  const link = page.getByRole('dialog').locator('a.out-link').first();
  await expect(link).toHaveCSS('text-decoration-line', 'underline');
  await expect(link.locator('svg.lucide-arrow-up-right')).toHaveCount(1);
});
