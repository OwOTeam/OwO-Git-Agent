import type { Page } from '@playwright/test';
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import type { Language } from '../src/api/types';
import { check, settled } from './checks';
import { expect, open, openView, speak, test, type Repo, type World } from './world';
import { png } from './site-camera';
import { encodeWebp, SIZE } from './site-webm';

type Theme = 'light' | 'dark';
type Values = Record<string, string | number>;

/** The words of the interface. Node cannot import them as the page does, so they are read from their file. */
const words = Object.fromEntries((['zh-CN', 'en', 'de'] as const).map((l) => [l, JSON.parse(readFileSync(resolve(import.meta.dirname, `../src/i18n/${l}.json`), 'utf8'))])) as Record<Language, Record<string, string>>;
function translate(language: Language, key: string, values: Values = {}) {
  const one = values.count === 1 ? words[language][`${key}_one`] : undefined, text = one ?? words[language][key] ?? words[language][`${key}_other`];
  if (text === undefined) throw new Error(`No text for ${key}`);
  return text.replace(/\{\{(\w+)\}\}/g, (_, name: string) => String(values[name]));
}

export class Shot {
  constructor(readonly language: Language, readonly theme: Theme) {}

  t(key: string, values?: Values) {
    return translate(this.language, key, values);
  }

  words(zh: string, en: string) {
    return this.language === 'zh-CN' ? zh : en;
  }

  file(name: string, extension: 'webp' | 'webm') {
    return resolve(process.env.SITE_SHOTS!, this.language, `${name}-${this.theme}.${extension}`);
  }
}

/** Each entry is its own test, so browsers and temporary projects never cross scene boundaries. */
export function siteVariants(add: (shot: Shot) => void) {
  for (const language of ['zh-CN', 'en', 'de'] as const) {
    for (const theme of ['light', 'dark'] as const) {
      const shot = new Shot(language, theme);
      test.describe(`${language} ${theme}`, () => {
        test.describe.configure({ timeout: 120_000 });
        test.use({ viewport: SIZE, deviceScaleFactor: 1 });
        test.beforeEach(async ({ page, ui }) => {
          test.skip(ui !== 'glass' || !process.env.SITE_SHOTS, 'Website capture is opt-in and uses Glass');
          await page.emulateMedia({ colorScheme: theme, reducedMotion: 'no-preference' });
        });
        add(shot);
      });
    }
  }
}

export async function assertAppearance(page: Page, shot: Shot) {
  // look.spec.ts checks the root written by the app's language and appearance providers.
  const root = page.locator('html');
  await expect(root).toHaveAttribute('lang', shot.language);
  await expect(root).toHaveAttribute('data-theme', shot.theme);
  await expect(root).toHaveAttribute('data-interface', 'glass');
}

export async function openShot(page: Page, world: World, shot: Shot, repos: Repo[]) {
  await open(page, world, repos);
  await speak(page, shot.language);
  await assertAppearance(page, shot);
}

export async function cleanFrame(page: Page, shot: Shot) {
  // glass/Notices.tsx supplies the close button and .notice; look.spec.ts dismisses the conflict notice.
  const notices = page.locator('.on-top .notice').filter({ visible: true });
  const close = notices.getByRole('button', { name: shot.t('common.dismiss'), exact: true }).last();
  await settled(page);
  while (await close.isVisible()) {
    // Housekeeping should not teleport the visible mouse in a recording.
    await close.evaluate((button: HTMLButtonElement) => button.click());
    await settled(page);
  }
  await expect(notices).toHaveCount(0);
  // glass/kit.tsx: Loading; wait only after a scene has asserted its actual result.
  await expect(page.locator('[data-find-loading]').filter({ visible: true })).toHaveCount(0);
  await settled(page);
}

export function save(file: string, data: Buffer) {
  mkdirSync(dirname(file), { recursive: true });
  // An interrupted capture cannot leave a partial image or video at the public path.
  const temporary = `${file}.${process.pid}.part`;
  try {
    writeFileSync(temporary, data);
    renameSync(temporary, file);
  } finally {
    rmSync(temporary, { force: true });
  }
}

export async function still(page: Page, shot: Shot, name: string) {
  // Park the mouse on the window edge so no hover card covers the shot.
  await page.mouse.move(SIZE.width - 1, SIZE.height - 1);
  await cleanFrame(page, shot);
  await check(page, `${name}-${shot.language}-${shot.theme}`);
  save(shot.file(name, 'webp'), await encodeWebp(page, await png(page)));
}

/** look.spec.ts and glass/panes/Plan.tsx: local main and the two strategies. */
export async function openPlan(page: Page, shot: Shot) {
  await openView(page, shot.t('tab.branches'));
  const row = page.locator('.left .rows').first().getByRole('button', { name: /^main/ });
  await expect(row).toBeVisible();
  return row;
}

export async function mergeChoice(page: Page, shot: Shot) {
  await expect(page.locator('.way')).toHaveCount(2);
  const merge = page.getByRole('region', { name: shot.t('strategy.merge'), exact: true })
    .getByRole('button', { name: shot.t('integrate.merge_resolve', { source: 'main' }), exact: true });
  await expect(merge).toBeVisible();
  return merge;
}

/** world.diverged's merge fixture, with localized text and equally clear sides. */
export function conflictRepo(world: World, shot: Shot) {
  const repo = world.repo(shot.words('云端商店', 'cloud-shop'));
  repo.write('greeting.txt', shot.words('云端商店\n您好！\n欢迎再次光临。\n', 'Cloud Shop\nHello!\nSee you soon.\n'));
  repo.commit(shot.words('添加欢迎语', 'Add a greeting'));
  repo.git('switch', '-q', '-c', 'topic');
  repo.write('greeting.txt', shot.words('云端商店\n早上好！\n欢迎再次光临。\n', 'Cloud Shop\nGood morning!\nSee you soon.\n'));
  repo.commit(shot.words('换成早间问候', 'Use a morning greeting'));
  repo.git('switch', '-q', 'main');
  repo.write('greeting.txt', shot.words('云端商店\n欢迎回来！\n欢迎再次光临。\n', 'Cloud Shop\nWelcome back!\nSee you soon.\n'));
  repo.commit(shot.words('向老顾客问好', 'Welcome returning customers'));
  repo.git('switch', '-q', 'topic');
  return repo;
}

/** glass/panes/ConflictsPane.tsx and look.spec.ts: the file, the two branch labels and the editor. */
export async function conflictResult(page: Page, shot: Shot) {
  const file = page.getByRole('list', { name: shot.t('tab.conflicts'), exact: true })
    .getByRole('button', { name: /^greeting\.txt/ });
  await expect(file).toBeVisible();
  const labels = page.locator('.sides dd');
  await expect(labels).toHaveText([/^topic(?:\s|$)/, /^main(?:\s|$)/]);
  await expect(page.locator('.code-field textarea')).toBeVisible();
}
