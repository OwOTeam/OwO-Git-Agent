import type { Page, Request } from '@playwright/test';
import { check, settled } from './checks';
import { hosted, signedIn, type Hub } from './hub';
import { test } from './outside';
import { expect, open, openView, speak, type World } from './world';

const DEFAULT = '# Shop guide\n\nThe house menu.\n';
const ENGLISH = '# English guide\n\nThe shop menu.\n\nAnother menu.\n\n[Deutsch](./README-de.markdown)\n';
const GERMAN = '# Deutscher Leitfaden\n\nDas menu.\n\n' +
  '[中文](https://github.com/ann/shop/blob/main/docs/README.zh-Hans.md)\n\n' +
  '[Other branch](https://github.com/ann/shop/blob/topic/docs/README.en.md)\n\n' +
  '![Plan](plan.svg)\n\nThe sum is $a + b$.\n\n```mermaid\nflowchart LR\n  A[Open] --> B[Close]\n```\n';
const CHINESE = '# 中文指南\n\n[English](README.en.md)\n';

function basics(hub: Hub) {
  hub.readmePath = 'docs/README.md';
  hub.readme = DEFAULT;
  hub.readmeFiles.set('docs/README.en.md', ENGLISH);
  hub.readmeFiles.set('docs/README-de.markdown', GERMAN);
  hub.readmeFiles.set('docs/README.zh-Hans.md', CHINESE);
  hub.readmeFiles.set('docs/README.dev.md', '# Development\n');
}

function repository(world: World, name = 'shop') {
  const repo = world.repo(name);
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  return repo;
}

async function openReadme(page: Page, world: World, language?: 'en' | 'de' | 'zh-CN') {
  signedIn(world);
  hosted(world, 'shop');
  await open(page, world, [repository(world)]);
  if (language) await speak(page, language);
  await openView(page, 'GitHub');
}

const guide = (page: Page, name: string) => page.locator('.hub-home').getByRole('heading', { name, exact: true });
const choices = (page: Page, name = 'README language') => page.getByRole('group', { name, exact: true });
const choice = (page: Page, name: string, label?: string) => choices(page, label).getByRole('button', { name, exact: true });

/** Hold one read until the rest of the interface has answered, even if it then cancels the request. */
async function holdEdition(page: Page, path: string) {
  let arrived!: () => void;
  let release!: () => void;
  const requested = new Promise<void>((done) => (arrived = done));
  const gate = new Promise<void>((done) => (release = done));
  const delayed = (url: URL) => url.pathname.endsWith('/github/readme') && url.searchParams.get('path') === path;
  const completed = new Promise<Request>((done) => {
    const finished = (request: Request) => {
      if (!delayed(new URL(request.url()))) return;
      page.off('requestfinished', finished);
      page.off('requestfailed', finished);
      done(request);
    };
    page.on('requestfinished', finished);
    page.on('requestfailed', finished);
  });
  await page.route(delayed, async (route) => {
    arrived();
    await gate;
    try {
      await route.continue();
    } catch (error) {
      if (!(await completed).failure()) throw error;
    }
  }, { times: 1 });
  return { requested, release, completed };
}

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360, label: 'README language', fallback: 'Default', picked: 'English', heading: 'English guide' },
  { language: 'de', scheme: 'dark', width: 860, label: 'README-Sprache', fallback: 'Standard', picked: 'Deutsch', heading: 'Deutscher Leitfaden' },
  { language: 'zh-CN', scheme: 'light', width: 1360, label: 'README 语言', fallback: '默认', picked: '简体中文', heading: '中文指南' },
] as const;

for (const { language, scheme, width, label, fallback, picked, heading } of LOOKS) {
  test(`README matches the interface language in ${language}`, async ({ page, world, outside, ui }) => {
    basics(outside.hub);
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height: 860 });
    await openReadme(page, world, language);
    await expect(guide(page, heading)).toBeVisible();
    await expect(choice(page, picked, label)).toHaveAttribute('aria-pressed', 'true');
    await expect(choices(page, label).getByRole('button')).toHaveCount(4);
    // Cutting a name is for very long ones. These have room.
    const cut = await choices(page, label).locator('button > span').evaluateAll((all) => all.filter((one) => one.scrollWidth > one.clientWidth).map((one) => one.textContent));
    expect(cut).toEqual([]);
    await check(page, `${ui}-readme-${language}-${scheme}-${width}`);
    await choice(page, fallback, label).click();
    await expect(guide(page, 'Shop guide')).toBeVisible();
  });
}

test('switches README links in place and keeps find, pictures, diagrams and math', async ({ page, world, outside }) => {
  basics(outside.hub);
  await page.context().route('https://github.com/**', (route) => route.fulfill({ body: 'GitHub' }));
  await openReadme(page, world);
  await expect(guide(page, 'English guide')).toBeVisible();

  const find = page.getByRole('search', { name: 'Find' });
  const input = find.getByRole('searchbox', { name: 'Find text' });
  await page.keyboard.press('Control+f');
  await expect(input).toBeFocused();
  await input.fill('menu');
  await expect(find).toContainText('1 of 2');

  const readme = page.locator('.hub-home article');
  await readme.getByRole('link', { name: 'Deutsch', exact: true }).click();
  await expect(guide(page, 'Deutscher Leitfaden')).toBeVisible();
  await expect(choice(page, 'Deutsch')).toHaveAttribute('aria-pressed', 'true');
  await expect(input).toHaveValue('menu');
  await expect(find).toContainText('1 of 1');
  await page.keyboard.press('Control+f');
  await expect(input).toBeFocused();
  await expect(readme.getByAltText('Plan')).toHaveJSProperty('naturalWidth', 120);
  await expect(readme.locator('.figure img')).toHaveJSProperty('complete', true);
  await expect(readme.locator('math')).toHaveCount(1);
  await expect(readme.getByRole('link', { name: 'Other branch' })).toHaveAttribute('href', 'https://github.com/ann/shop/blob/topic/docs/README.en.md');

  await readme.getByRole('link', { name: '中文', exact: true }).click();
  await expect(guide(page, '中文指南')).toBeVisible();
  await readme.getByRole('link', { name: 'English', exact: true }).click();
  await expect(guide(page, 'English guide')).toBeVisible();
  expect(page.context().pages()).toEqual([page]);
});

test('remembers the README per project and uses the interface language if it disappears', async ({ page, world, outside }) => {
  signedIn(world);
  hosted(world, 'shop');
  basics(outside.hub);
  await open(page, world, [repository(world), repository(world, 'archive')]);
  const switchTo = async (name: string) => {
    await page.keyboard.press('Control+p');
    const search = page.getByRole('dialog').getByRole('combobox', { name: 'Find a project' });
    await search.fill(name);
    await search.press('Enter');
    await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
    await openView(page, 'GitHub');
  };
  await switchTo('shop');
  await expect(guide(page, 'English guide')).toBeVisible();
  await choice(page, 'Deutsch').click();
  await expect(guide(page, 'Deutscher Leitfaden')).toBeVisible();
  await switchTo('archive');
  await expect(guide(page, 'English guide')).toBeVisible();
  await switchTo('shop');
  await expect(guide(page, 'Deutscher Leitfaden')).toBeVisible();

  await page.reload();
  await openView(page, 'GitHub');
  await expect(guide(page, 'Deutscher Leitfaden')).toBeVisible();
  outside.hub.readmeFiles.delete('docs/README-de.markdown');
  await page.reload();
  await openView(page, 'GitHub');
  await expect(guide(page, 'English guide')).toBeVisible();
  await expect(choice(page, 'Deutsch')).toHaveCount(0);
});

for (const folderAvailable of [true, false]) {
  test(`shows the default README when ${folderAvailable ? 'it is the only one' : 'the folder cannot be listed'}`, async ({ page, world, outside }) => {
    basics(outside.hub);
    if (folderAvailable) outside.hub.readmeFiles.clear();
    outside.hub.readmeFolderAvailable = folderAvailable;
    await openReadme(page, world);
    await expect(guide(page, 'Shop guide')).toBeVisible();
    await expect(choices(page)).toHaveCount(0);
    await expect(page.getByRole('button', { name: /^README language:/ })).toHaveCount(0);
    expect(outside.hub.calls.filter((call) => call.trim() === 'GET /repos/ann/shop/contents/docs')).toHaveLength(1);
  });
}

test('more than five README choices fit in a dropdown', async ({ page, world, outside, ui }) => {
  basics(outside.hub);
  outside.hub.readmeFiles.set('docs/README.it.md', '# Guida\n');
  outside.hub.readmeFiles.set('docs/README_ja.md', '# ご案内\n');
  await page.setViewportSize({ width: 860, height: 860 });
  await openReadme(page, world);
  await expect(guide(page, 'English guide')).toBeVisible();
  await expect(choices(page)).toHaveCount(0);
  const trigger = page.getByRole('button', { name: 'README language: English', exact: true });
  await trigger.focus();
  await page.keyboard.press('Enter');
  const list = page.getByRole('dialog', { name: 'README language', exact: true });
  await expect(list.getByRole('button')).toHaveCount(6);
  await check(page, `${ui}-readme-dropdown-860`);
  await list.getByRole('button', { name: '日本語', exact: true }).click();
  await expect(guide(page, 'ご案内')).toBeVisible();
  await expect(list).toBeHidden();
  await expect(page.getByRole('button', { name: 'README language: 日本語', exact: true })).toBeFocused();
});

test('a late README cannot replace the last choice and a failed read keeps it visible', async ({ page, world, outside }) => {
  basics(outside.hub);
  outside.hub.readmeFiles.set('docs/README.es.md', { status: 503, body: { message: 'Cannot read this file' } });
  const first = await holdEdition(page, 'docs/README.en.md');
  await openReadme(page, world);
  await first.requested;
  try {
    await expect(guide(page, 'Shop guide')).toBeHidden();
  } finally {
    first.release();
  }
  await expect(guide(page, 'English guide')).toBeVisible();

  const slow = await holdEdition(page, 'docs/README-de.markdown');
  await choice(page, 'Deutsch').click();
  await slow.requested;
  try {
    await expect(guide(page, 'English guide')).toBeVisible();
    await choice(page, '简体中文').click();
    await expect(guide(page, '中文指南')).toBeVisible();
  } finally {
    slow.release();
    await slow.completed;
  }
  await settled(page);
  await expect(guide(page, '中文指南')).toBeVisible();
  await choice(page, 'español').click();
  await expect(page.getByRole('alert').filter({ hasText: 'GitHub reported a problem' })).toBeVisible();
  await expect(guide(page, '中文指南')).toBeVisible();
  await expect(choice(page, '简体中文')).toHaveAttribute('aria-pressed', 'true');
});
