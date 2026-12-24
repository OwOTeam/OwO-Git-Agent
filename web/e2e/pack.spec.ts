import type { Page } from '@playwright/test';
import { cpSync, existsSync, lstatSync, mkdirSync, readFileSync, readlinkSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, colourOf, settled } from './checks';
import { call, expect, open, test, type Repo, type World } from './world';

const NAME = 'work-with-owo-git-agent';
const CLAUDE = join('.claude/skills', NAME, 'SKILL.md');
const COMMON = join('.agents/skills', NAME, 'SKILL.md');

const user = (world: World) => join(world.folder, 'home/user');
/** The one real copy, which all links lead to. */
const source = (world: World) => join(world.folder, 'home/skills', NAME);

/** Agents that are on this computer, and a program that may ask. */
function prepare(world: World, agents = ['.claude', '.codex', '.gemini'], more: object = {}) {
  for (const agent of agents) mkdirSync(join(user(world), agent), { recursive: true });
  const file = join(world.folder, 'home/settings.json');
  const saved = JSON.parse(readFileSync(file, 'utf8'));
  writeFileSync(file, JSON.stringify({ ...saved, content: { ...saved.content, offer_skill_pack: true, ...more } }));
}

function shop(world: World, name = 'shop') {
  const repo = world.repo(name);
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  return repo;
}

const question = (page: Page) => page.getByRole('dialog', { name: 'Give your agents the skill pack?' });

/** As if an older version of the program had written it. */
function age(file: string) {
  const text = readFileSync(file, 'utf8');
  // A copy without other files, whose checksum is known.
  rmSync(join(file, '../references'), { recursive: true });
  const old = text.slice(0, text.indexOf('\n---', 4)).replace(/version: "[\d.]+"/, 'version: "0.0.1"');
  const body = `${old}\n---\n\nAn old line.\n`;
  writeFileSync(file, body.replace(/checksum: \w+/, `checksum: ${checksum(body)}`));
}

/** The same sum as in `domain/skill_pack.rs`. */
function checksum(text: string) {
  const lines = text.split('\n').slice(0, -1).filter((line) => !/^\s+(version|checksum):/.test(line));
  let sum = 0xcbf29ce484222325n;
  for (const byte of new TextEncoder().encode(['SKILL.md', ...lines].join('\n') + '\0')) {
    sum = BigInt.asUintN(64, (sum ^ BigInt(byte)) * 0x100000001b3n);
  }
  return sum.toString(16).padStart(16, '0');
}

async function settings(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'Skills' }).click();
}

const project = (page: Page, name: string) => page.getByRole('navigation').getByRole('button', { name: new RegExp(`^${name}`) });

async function answers(page: Page) {
  const { projects } = await call(page, 'GET', '/projects');
  return Object.fromEntries(projects.map((item: { name: string; skill_pack: boolean | null }) => [item.name, item.skill_pack]));
}

test('asks in every project, and closing the question puts it off', async ({ page, world, ui }) => {
  prepare(world);
  const [first, second, third] = ['one', 'two', 'three'].map((name) => shop(world, name)) as [Repo, Repo, Repo];
  await open(page, world, [first, second, third]);
  await expect(question(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(question(page)).toBeHidden();
  // Not again before the program is opened again.
  await project(page, 'two').click();
  await question(page).getByRole('button', { name: 'Not here' }).click();
  await expect(question(page)).toBeHidden();
  await project(page, 'one').click();
  await expect(page.getByRole('heading', { level: 1, name: 'one' })).toBeVisible();
  await page.reload();

  const window = question(page);
  await expect(window).toBeVisible();
  await expect(window.getByRole('radio', { name: 'Only for one' })).toBeChecked();
  await expect(window.getByRole('checkbox')).toHaveCount(2);
  await expect(window.getByRole('checkbox', { name: /^Codex, Gemini CLI/ })).toBeChecked();
  await window.getByText('See what it says').click();
  await expect(window.getByRole('heading', { name: 'references/board.md' })).toBeVisible();
  await expect(window.getByText('# Working in a project managed with OwO! Git Agent')).toBeVisible();
  await window.getByText('See what it says').click();
  await check(page, `${ui}-pack-question`);
  await window.getByRole('button', { name: 'Install', exact: true }).click();
  await expect(window).toBeHidden();
  await expect(page.getByText('Installed. New conversations will use it.')).toBeVisible();
  expect(first.read(CLAUDE)).toMatch(/checksum: [0-9a-f]{16}\n/);
  expect(first.read(COMMON)).toBe(first.read(CLAUDE));
  // A link to a folder of this computer, so it must never be committed.
  expect(readlinkSync(join(first.path, CLAUDE, '..'))).toBe(source(world));
  expect(first.git('status', '--porcelain')).toBe('');
  expect(await answers(page)).toEqual({ one: true, two: false, three: null });

  await project(page, 'two').click();
  await expect(page.getByRole('heading', { level: 1, name: 'two' })).toBeVisible();
  await project(page, 'three').click();
  await question(page).getByRole('button', { name: 'Never ask' }).click();
  await expect(question(page)).toBeHidden();
  expect((await call(page, 'GET', '/settings')).offer_skill_pack).toBe(false);
  expect((await answers(page)).three).toBe(null);
  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await expect(question(page)).toBeHidden();
});

test('for all projects at once, and then nobody asks', async ({ page, world }) => {
  prepare(world);
  const [first, second] = ['one', 'two'].map((name) => shop(world, name)) as [Repo, Repo];
  await open(page, world, [first, second]);
  const window = question(page);
  await window.getByRole('radio', { name: 'For all projects on this computer' }).check();
  await window.getByRole('checkbox', { name: /^Codex/ }).uncheck();
  await window.getByRole('button', { name: 'Install', exact: true }).click();
  await expect(window).toBeHidden();
  expect(existsSync(join(user(world), CLAUDE))).toBe(true);
  expect(existsSync(join(user(world), COMMON))).toBe(false);
  expect(first.git('status', '--porcelain')).toBe('');
  const answered = page.waitForResponse((response) => response.url().includes('/skill-pack/check'));
  await project(page, 'two').click();
  expect(await (await answered).json()).toMatchObject({ ask: false });
  await expect(window).toBeHidden();
});

test('waits for other questions, and without an agent there is none', async ({ page, world }) => {
  prepare(world, []);
  const repo = shop(world);
  const answered = page.waitForResponse((response) => response.url().includes('/skill-pack/check'));
  await open(page, world, [repo]);
  expect(await (await answered).json()).toMatchObject({ ask: false });
  // Now there is one, and the logo has to be chosen first.
  mkdirSync(join(user(world), '.claude'), { recursive: true });
  for (const [name, colour] of Object.entries({ logo: 'teal', favicon: 'orange' })) {
    const box = `<rect width="10" height="10" fill="${colour}"/>`;
    repo.write(`web/${name}.svg`, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">${box}</svg>`);
  }
  repo.commit('feat: logos');
  await page.reload();
  const logo = page.getByRole('dialog', { name: 'Which one is the logo of shop?' });
  // Whichever comes first, the other one waits until it is closed.
  await expect(logo.or(question(page))).toHaveCount(1);
  const answer = async () => {
    if (await logo.isVisible()) {
      await logo.getByRole('radio', { name: 'web/favicon.svg' }).check();
      await logo.getByRole('button', { name: 'Use this one' }).click();
      await expect(logo).toBeHidden();
    } else {
      await question(page).getByRole('button', { name: 'Not here' }).click();
      await expect(question(page)).toBeHidden();
    }
  };
  await answer();
  await expect(logo.or(question(page))).toHaveCount(1);
  await answer();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
});

test('one switch for all projects', async ({ page, world, ui }) => {
  prepare(world, ['.claude', '.codex'], { offer_skill_pack: false });
  await open(page, world, [shop(world)]);
  await settings(page);
  const everywhere = page.getByRole('switch', { name: 'For all projects on this computer' });
  const ask = page.getByRole('switch', { name: 'Ask when a project is opened' });
  await expect(everywhere).not.toBeChecked();
  await expect(ask).toBeVisible();
  await everywhere.click();
  await expect(everywhere).toBeChecked();
  for (const file of [CLAUDE, COMMON]) {
    expect(readlinkSync(join(user(world), file, '..'))).toBe(source(world));
  }
  // Nobody is asked any more, so there is no switch for it.
  await expect(ask).toBeHidden();
  const card = page.getByRole('list', { name: 'Skill pack of OwO! Git Agent' });
  await expect(card.getByRole('listitem')).toHaveCount(2);
  await check(page, `${ui}-pack-everywhere`);
  // A project needs nothing of its own then.
  await page.getByRole('combobox', { name: 'Show skills for' }).selectOption('shop');
  await expect(everywhere).toBeChecked();
  await expect(card).toBeHidden();
  await everywhere.click();
  await expect(everywhere).not.toBeChecked();
  expect(existsSync(join(user(world), CLAUDE, '..'))).toBe(false);
  await expect(card.getByRole('button', { name: 'Install for Codex' })).toBeVisible();
});

test('one new version for all projects, but never over what the user has changed', async ({ page, world, ui }) => {
  prepare(world, ['.claude']);
  const [first, second] = ['one', 'two'].map((name) => shop(world, name)) as [Repo, Repo];
  await open(page, world, [first, second]);
  await question(page).getByRole('button', { name: 'Install', exact: true }).click();
  await expect(question(page)).toBeHidden();
  await project(page, 'two').click();
  await question(page).getByRole('button', { name: 'Install', exact: true }).click();
  await expect(question(page)).toBeHidden();
  const file = join(source(world), 'SKILL.md');
  const fresh = readFileSync(file, 'utf8');
  age(file);
  await page.reload();
  await expect(page.getByText(/^The skill pack is now \d/)).toBeVisible();
  for (const repo of [first, second]) expect(repo.read(CLAUDE)).toBe(fresh);

  writeFileSync(join(first.path, CLAUDE), `${fresh}\nMy own rule.\n`);
  await page.reload();
  await settings(page);
  await page.getByRole('combobox', { name: 'Show skills for' }).selectOption('one');
  const card = page.getByRole('list', { name: 'Skill pack of OwO! Git Agent' });
  await expect(card).toContainText('Changed');
  await expect(card).toContainText('the copy that all links lead to');
  const remove = card.getByRole('button', { name: 'Remove for Claude Code' });
  expect(await colourOf(remove)).toBe('red');
  await check(page, `${ui}-pack-changed`);
  await card.getByRole('button', { name: 'Use the built-in one for Claude Code' }).click();
  const sure = page.getByRole('dialog', { name: 'Use the built-in skill pack?' });
  await expect(sure.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await sure.getByRole('button', { name: 'Use the built-in one' }).click();
  await expect(page.getByText('Done. Your version is saved here')).toBeVisible();
  expect(readFileSync(file, 'utf8')).toBe(fresh);
  await expect(card).toContainText('Installed');

  // Only the link goes, so there is nothing to confirm, and the other project keeps it.
  await remove.click();
  await expect(card).toContainText('Not installed');
  expect(existsSync(join(first.path, '.claude'))).toBe(false);
  expect(second.read(CLAUDE)).toBe(fresh);
  expect(await answers(page)).toEqual({ one: false, two: true });
  // From here, it can come back at any time.
  await card.getByRole('button', { name: 'Install for Claude Code' }).click();
  await expect(card).toContainText('Installed');
  expect(first.read(CLAUDE)).toBe(fresh);
});

test('a copy that somebody committed stays a copy', async ({ page, world, ui }) => {
  prepare(world, ['.claude'], { offer_skill_pack: false });
  const repo = shop(world);
  await open(page, world, [repo]);
  const { id } = (await call(page, 'GET', '/projects')).projects[0];
  await call(page, 'PUT', `/skill-pack?project=${id}`, { folders: ['.claude/skills'] });
  const folder = join(repo.path, CLAUDE, '..');
  rmSync(folder);
  cpSync(source(world), folder, { recursive: true });
  age(join(repo.path, CLAUDE));
  await page.reload();
  await expect(page.getByText(/^The skill pack is now \d/)).toBeVisible();
  expect(lstatSync(folder).isDirectory()).toBe(true);
  expect(repo.read(CLAUDE)).toBe(readFileSync(join(source(world), 'SKILL.md'), 'utf8'));

  writeFileSync(join(repo.path, CLAUDE), 'Mine\n');
  await settings(page);
  await page.getByRole('combobox', { name: 'Show skills for' }).selectOption('shop');
  const card = page.getByRole('list', { name: 'Skill pack of OwO! Git Agent' });
  await card.getByRole('button', { name: 'Remove for Claude Code' }).click();
  // Here, words of the user would be lost.
  const sure = page.getByRole('dialog', { name: 'Remove the skill pack you changed?' });
  await check(page, `${ui}-pack-remove`);
  await sure.getByRole('button', { name: 'Remove' }).click();
  await expect(page.getByText('Done. Your version is saved here')).toBeVisible();
  await expect(card).toContainText('Not installed');
});

for (const [language, theme, width] of [
  ['en', 'light', 1360],
  ['zh-CN', 'dark', 860],
  ['zh-CN', 'light', 390],
  ['de', 'light', 320],
  ['de', 'dark', 768],
] as const) {
  const name = `${language}-${theme}-${width}`;
  test(`the skill pack looks right: ${name}`, async ({ page, world, ui }) => {
    prepare(world, ['.claude', '.codex', '.gemini', '.grok', '.cursor'], { language, theme });
    const repo = shop(world, 'a-shop-with-a-rather-long-name');
    await page.setViewportSize({ width, height: 860 });
    await open(page, world, [repo]);
    const window = page.locator('dialog[open]');
    await expect(window.getByRole('checkbox')).toHaveCount(3);
    await settled(page);
    await check(page, `${ui}-pack-${name}-1-question`);
    await window.getByRole('radio').nth(1).check();
    await window.locator('summary').click();
    await window.locator('pre').first().scrollIntoViewIfNeeded();
    await check(page, `${ui}-pack-${name}-2-content`);
    const { id } = (await call(page, 'GET', '/projects')).projects[0];
    await call(page, 'PUT', `/skill-pack?project=${id}`, { folders: ['.claude/skills', '.agents/skills'] });
    // One link, one copy with changes, and one that is missing.
    rmSync(join(repo.path, COMMON, '..'));
    mkdirSync(join(repo.path, COMMON, '..'));
    writeFileSync(join(repo.path, COMMON), 'Mine\n');
    await page.reload();
    await expect(page.locator('dialog[open]')).toBeHidden();
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    const gear = page.locator('[data-tour="settings"]:visible');
    // In a narrow window, the list of projects has to be opened first.
    if (!(await gear.count())) await page.locator('button:has(.lucide-panel-left, .lucide-menu):visible').first().click();
    await gear.click();
    await page.getByRole('tab', { name: 'Skills' }).click();
    await page.locator('dialog select, select').first().selectOption(id);
    await expect(page.locator('.pack-places li')).toHaveCount(3);
    await check(page, `${ui}-pack-${name}-3-settings`);
    await page.locator('.pack-switch input').click();
    await expect(page.locator('.pack-switch input')).toBeChecked();
    await expect(page.locator('.pack-places li')).toHaveCount(2);
    await check(page, `${ui}-pack-${name}-4-everywhere`);
  });
}
