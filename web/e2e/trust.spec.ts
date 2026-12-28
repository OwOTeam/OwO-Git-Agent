import type { Page } from '@playwright/test';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, colourOf } from './checks';
import { test, type Outside } from './outside';
import { agree, call, expect, open, type World } from './world';

const gitconfig = (world: World) => readFileSync(join(world.folder, 'gitconfig'), 'utf8');

async function settings(page: Page, section: string) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: section }).click();
}

async function tags(page: Page, ui: string) {
  await page.getByRole('tab', { name: 'Branches and backups' }).click();
  if (ui === 'glass') await page.getByRole('button', { name: 'Tags', exact: true }).click();
}

async function createKey(page: Page, outside: Outside) {
  const { fingerprint } = await call(page, 'POST', '/signing/keys', {
    name: 'Ann',
    email: 'ann@example.com',
    passphrase: false,
  });
  outside.keyId = fingerprint.slice(-16);
  return fingerprint as string;
}

test('sets up signing with GitHub, and commits are verified from then on', async ({ page, world, outside, ui }) => {
  test.slow();
  const repo = world.repo('shop');
  repo.git('config', '--unset', 'commit.gpgsign');
  repo.write('main.rs', 'fn main() {}\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  repo.write('main.rs', 'fn main() { }\n');
  await expect(page.getByText('This commit will not be signed.')).toBeVisible();
  await page.getByRole('button', { name: 'Set up signing' }).click();
  await expect(page.getByText('There is no key on this computer yet.')).toBeVisible();
  await page.getByRole('checkbox', { name: 'Protect with a passphrase' }).uncheck();
  await page.getByRole('button', { name: 'Create key' }).click();
  await expect(page.getByRole('switch', { name: 'Sign tags' })).toBeChecked();
  expect(gitconfig(world)).toMatch(/gpgSign = true/);
  outside.keyId = gitconfig(world).match(/signingkey = (\w+)/)![1]!.slice(-16);

  // Pasting a key into the page of GitHub does not sign in here.
  await page.getByText('Add it by hand').click();
  const signedOut = page.getByText('Afterwards you are still not signed in here, but signing works.');
  await expect(signedOut).toBeVisible();
  await check(page, `${ui}-key-by-hand-signed-out`);
  await page.getByText('Add it by hand').click();

  await page.getByRole('button', { name: 'Sign in to GitHub' }).click();
  await expect(page.getByText('AB12-CD34')).toBeVisible();
  await expect(page.getByRole('link', { name: 'Open GitHub' })).toHaveAttribute('href', 'https://github.com/login/device');
  await check(page, `${ui}-signing-code`);
  writeFileSync(join(world.folder, 'signed-in'), '');
  await expect(page.getByText('Signed in as ann')).toBeVisible();
  // Whoever does it alone has to know which of the two lists takes this key.
  await page.getByText('Add it by hand').click();
  await expect(signedOut).toHaveCount(0);
  await expect(page.getByText('This is a GPG key for signing, not an SSH key.')).toBeVisible();
  const form = page.getByRole('link', { name: 'Open the page for GPG keys' });
  await expect(form).toHaveAttribute('href', 'https://github.com/settings/gpg/new');
  await check(page, `${ui}-key-by-hand`);
  // The user goes on to the browser before it is copied. It is made up for when they are back.
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.evaluate(() => {
    const write = navigator.clipboard.writeText.bind(navigator.clipboard);
    let away = true;
    document.hasFocus = () => !away;
    navigator.clipboard.writeText = (text) =>
      away ? Promise.reject(new DOMException('Document is not focused.', 'NotAllowedError')) : write(text);
    addEventListener('come-back', () => {
      away = false;
      dispatchEvent(new Event('focus'));
    });
  });
  const copyKey = page.getByRole('button', { name: 'Copy public key' });
  await copyKey.click();
  await expect(copyKey).toBeDisabled();
  await expect(page.getByText('Document is not focused.')).toHaveCount(0);
  await page.evaluate(() => dispatchEvent(new Event('come-back')));
  await expect(page.getByText('Public key copied')).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain('BEGIN PGP PUBLIC KEY BLOCK');
  await page.getByText('Add it by hand').click();
  await page.getByRole('button', { name: 'Add public key to GitHub' }).click();
  await page.getByRole('dialog', { name: 'Add this key to ann?' }).getByRole('button', { name: 'Add public key' }).click();
  await expect(page.getByText('Signed commits and tags appear like this on GitHub.')).toBeVisible();
  await check(page, `${ui}-signing`);
  // As long as no key is chosen, none may look chosen.
  const key = page.locator('.keys input').first();
  await key.evaluate((choice: HTMLInputElement) => (choice.checked = false));
  await expect.poll(() => colourOf(key)).toBe('grey');
  await key.evaluate((choice: HTMLInputElement) => (choice.checked = true));

  await page.getByRole('button', { name: 'Close' }).first().click();
  await expect(page.getByText('This commit will not be signed.')).toBeHidden();
  await call(page, 'POST', `/projects/${(await call(page, 'GET', '/projects')).projects[0].id}/stage`, { paths: ['main.rs'] });
  await page.getByRole('textbox', { name: 'Commit message' }).fill('feat: signed');
  await page.getByRole('button', { name: /^Commit/ }).last().click();
  await expect.poll(() => repo.git('log', '-1', '--format=%s')).toBe('feat: signed');
  await page.getByRole('tab', { name: 'History' }).click();
  const list = page.getByRole('list', { name: 'History' });
  await expect(list.getByRole('listitem').filter({ hasText: 'feat: signed' })).toContainText('Verified');
  await expect(list.getByRole('listitem').filter({ hasText: 'feat: start' })).not.toContainText('Verified');
  await check(page, `${ui}-history`);

  // What the label means is beside it, and not below, also where it has to wrap.
  for (const [width, subject, label] of [
    [1360, 'feat: signed', 'Verified'],
    [1360, 'feat: start', 'Unsigned'],
    [1024, 'feat: signed', 'Verified'],
  ] as const) {
    await page.setViewportSize({ width, height: 860 });
    await list.getByRole('button', { name: subject }).first().click();
    const state = page.locator('.signature__state');
    await expect(state).toContainText(label);
    const [tag, text] = await state.evaluate((row) => [...row.children].map((child) => child.getBoundingClientRect().toJSON()));
    expect(text.left).toBeGreaterThanOrEqual(tag.right);
    expect(text.top).toBeLessThan(tag.bottom);
    await check(page, `${ui}-signature-${label === 'Verified' ? 'good' : 'none'}-${width}`);
  }
});

test('warns before an unsigned tag, and can sign from then on', async ({ page, world, outside, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  const remote = join(world.folder, 'remote.git');
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  await open(page, world, [repo]);
  await tags(page, ui);

  // Not set up: the warning is there before anything happens.
  await expect(page.getByText('is not shown as “Verified” on GitHub')).toBeVisible();
  await page.getByRole('textbox', { name: 'Name of the new tag' }).fill('v1');
  await page.getByRole('button', { name: 'Create tag' }).click();
  const question = page.getByRole('dialog', { name: 'Create v1 without a signature?' });
  await question.getByRole('button', { name: 'Cancel' }).click();
  expect(repo.git('tag')).toBe('');
  await page.getByRole('button', { name: 'Create tag' }).click();
  await question.getByRole('button', { name: 'Create without signature' }).click();
  await expect.poll(() => repo.git('tag')).toBe('v1');

  const key = await createKey(page, outside);
  await call(page, 'PUT', '/signing', { scope: 'all', key, sign_commits: false, sign_tags: false });
  await page.reload();
  await tags(page, ui);
  // Pushing asks again, and signing first is offered.
  await page.getByRole('button', { name: 'Push v1' }).click();
  await agree(page, 'Push');
  await expect(page.getByRole('dialog')).toContainText('v1 is not signed');
  await agree(page, 'Cancel');
  expect(repo.git('ls-remote', '--tags', 'origin')).toBe('');
  await page.getByRole('button', { name: 'Sign v1' }).click();
  await agree(page, 'Sign');
  await expect(page.getByText('Verified', { exact: true }).first()).toBeVisible();
  await page.getByRole('button', { name: 'Push v1' }).click();
  await agree(page, 'Push');
  await expect.poll(() => repo.git('ls-remote', '--tags', 'origin')).toContain('refs/tags/v1');
  await expect(page.getByText('In sync', { exact: true }).first()).toBeVisible();
  await expect(page.getByRole('button', { name: 'Sign v1' })).toBeHidden();

  await expect(page.getByRole('checkbox', { name: 'Always sign tags from now on' })).toBeChecked();
  await page.getByRole('textbox', { name: 'Name of the new tag' }).fill('v2');
  await page.getByRole('button', { name: 'Create signed tag' }).click();
  await agree(page, 'Create signed tag');
  await expect.poll(() => gitconfig(world)).toMatch(/\[tag\]\s+gpgSign = true/);
  expect(repo.git('cat-file', 'tag', 'v2')).toContain('BEGIN PGP SIGNATURE');
  // Grey while the last action is still running.
  await expect.poll(() => colourOf(page.getByRole('button', { name: /^Delete v\d$/ }).first())).toBe('red');
  await check(page, `${ui}-tags`);
});

test('shows logos, and asks when there are several', async ({ page, world, ui }) => {
  const picture = (color: string) =>
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="${color}"/></svg>`;
  const one = world.repo('one');
  one.write('main.go', 'package main\n');
  one.commit('feat: start');
  const several = world.repo('several');
  several.write('web/logo.svg', picture('teal'));
  several.write('web/favicon.svg', picture('orange'));
  several.commit('feat: logos');
  await open(page, world, [one, several]);
  await expect(page.getByRole('dialog')).toBeHidden();
  await page.getByRole('navigation').getByRole('button', { name: /^several/ }).click();
  const question = page.getByRole('dialog', { name: 'Which one is the logo of several?' });
  await expect(question.locator('img').first()).toBeVisible();
  await check(page, `${ui}-logo`);
  await question.getByRole('radio', { name: 'web/favicon.svg' }).check();
  await question.getByRole('button', { name: 'Use this one' }).click();
  await expect(question).toBeHidden();
  const { projects } = await call(page, 'GET', '/projects');
  expect(projects.find((item: { name: string }) => item.name === 'several').logo).toEqual({ kind: 'file', path: 'web/favicon.svg' });
  await page.reload();
  await expect(page.getByRole('navigation').locator('img.logo').first()).toBeVisible();
  await expect(page.getByRole('dialog')).toBeHidden();
  // Icons of languages come from the program itself.
  await page.getByRole('tab', { name: 'History' }).click();
  const icon = page.getByRole('list', { name: 'Files in this commit' }).locator('img.file-icon').first();
  // Fails if the picture is missing or damaged.
  await icon.evaluate((image: HTMLImageElement) => image.decode());
  expect(await icon.getAttribute('src')).toMatch(/^\/assets\//);
});

test('finds skills, turns them off for one project, and installs after a look', async ({ page, world, outside, ui }) => {
  const user = join(world.folder, 'home/user');
  const skill = '---\nname: notes\ndescription: Writes notes. Use it for minutes.\nmetadata:\n  author: Ann\n---\n# Notes\n';
  for (const agent of ['.claude', '.codex']) {
    mkdirSync(join(user, agent, 'skills/notes'), { recursive: true });
    writeFileSync(join(user, agent, 'skills/notes/SKILL.md'), skill);
  }
  const repo = world.repo('shop');
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await settings(page, 'Skills');
  const list = page.getByRole('list', { name: 'Installed', exact: true });
  await expect(list).toContainText('Writes notes.');
  await expect(list).toContainText('By Ann');
  await expect(list).toContainText('Automatic');
  await page.getByRole('combobox', { name: 'Show skills for' }).selectOption({ label: 'shop' });
  await expect(page.getByRole('switch', { name: 'notes in Codex' })).toBeDisabled();
  await expect(list).toContainText('Codex can only turn skills off for all projects.');
  await page.getByRole('switch', { name: 'notes in Claude Code' }).click();
  await expect(page.getByRole('switch', { name: 'notes in Claude Code' })).not.toBeChecked();
  expect(JSON.parse(repo.read('.claude/settings.local.json'))).toEqual({ skillOverrides: { notes: 'off' } });
  await list.getByText('How to use it').click();
  await expect(list).toContainText('/notes');
  await expect(list).toContainText('# Notes');
  await check(page, `${ui}-skills`);

  await page.getByRole('combobox', { name: 'Show skills for' }).selectOption({ label: 'All projects' });
  await page.getByRole('button', { name: 'Find more' }).click();
  await page.getByRole('searchbox', { name: 'Search skills.sh' }).fill('pdf');
  await page.getByRole('button', { name: 'Details of pdf' }).click();
  await expect(page.getByText('Scanner One')).toBeVisible();
  await expect(page.getByText('scripts/read.py')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Install skill', exact: true })).toBeDisabled();
  await check(page, `${ui}-market`);
  await page.getByRole('checkbox', { name: 'Claude Code' }).check();
  await page.getByRole('button', { name: 'Install skill', exact: true }).click();
  await expect.poll(() => existsSync(join(user, '.claude/skills/pdf/scripts/read.py'))).toBe(true);
  expect(existsSync(join(user, '.codex/skills/pdf'))).toBe(false);
  expect(outside.keys).toEqual([]);
});

for (const [language, scheme, width, names] of [
  ['zh-CN', 'dark', 1360, ['分支与备份', '标签', '签名']],
  ['de', 'light', 390, ['Branches und Sicherungen', 'Tags', 'Signatur']],
  ['zh-CN', 'light', 320, ['分支与备份', '标签', '签名']],
] as const) {
  test(`signing, tags and skills look right: ${language}, ${scheme}, ${width}px`, async ({ page, world, outside, ui }) => {
    test.slow();
    await page.emulateMedia({ colorScheme: scheme });
    const folder = join(world.folder, 'home/user/.claude/skills/a-skill-with-a-rather-long-name');
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, 'SKILL.md'), `---\ndescription: ${'Long words such as Donaudampfschifffahrt. '.repeat(6)}\n---\n`);
    const repo = world.repo('shop');
    repo.write('a.txt', 'a\n');
    repo.commit('feat: start');
    await open(page, world, [repo]);
    const key = await createKey(page, outside);
    outside.keys.push(outside.keyId);
    writeFileSync(join(world.folder, 'signed-in'), '');
    await call(page, 'PUT', '/signing', { scope: 'all', key, sign_commits: true, sign_tags: false });
    const { projects } = await call(page, 'GET', '/projects');
    for (const [name, sign] of [['v1.0.0', true], ['release/2026-12-24-with-a-name-that-is-too-long', false]] as const) {
      await call(page, 'POST', `/projects/${projects[0].id}/tags`, { name, sign });
    }
    await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    const prefix = `${ui}-${language}-${scheme}-${width}`;
    await page.getByRole('tab', { name: names[0] }).click();
    if (ui === 'glass') await page.getByRole('button', { name: names[1], exact: true }).click();
    await expect(page.getByText('Verified', { exact: true }).first()).toBeVisible();
    await check(page, `${prefix}-tags`);
    await page.keyboard.press('Control+,');
    await page.getByRole('tab', { name: names[2] }).click();
    await expect(page.getByText('Verified', { exact: true }).last()).toBeVisible();
    await check(page, `${prefix}-signing`);
    await page.getByRole('tab', { name: language === 'zh-CN' ? '技能包' : 'Skills' }).click();
    await expect(page.getByRole('heading', { name: 'a-skill-with-a-rather-long-name' })).toBeVisible();
    const agent = page.getByRole('switch', { name: 'a-skill-with-a-rather-long-name' });
    const gap = await agent.evaluate((element) => {
      const name = element.parentElement!.querySelector('span')!;
      return element.getBoundingClientRect().left - name.getBoundingClientRect().right;
    });
    expect(gap, 'the switch does not cover the name').toBeGreaterThanOrEqual(4);
    await check(page, `${prefix}-skills`);
  });
}

test('a project with its own settings can be signed, too', async ({ page, world, outside }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', 'a\n');
  await open(page, world, [repo]);
  const key = await createKey(page, outside);
  await call(page, 'PUT', '/signing', { scope: 'all', key, sign_commits: true, sign_tags: true });
  await page.reload();
  await expect(page.getByText('The settings of this project turn signing off.')).toBeVisible();
  await page.getByRole('button', { name: 'Sign in this project' }).click();
  await expect(page.getByText('The settings of this project turn signing off.')).toBeHidden();
  expect(repo.git('config', '--local', 'commit.gpgsign')).toBe('true');
});
