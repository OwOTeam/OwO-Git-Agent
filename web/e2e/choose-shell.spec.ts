import { rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { ShellChoices } from '../src/api/types';
import { check } from './checks';
import { call, expect, open, test, type World } from './world';

test.skip(process.platform === 'win32', 'the fixtures are Unix shell scripts');

const picker = 'Open with another shell';
const system = 'owo-system-sh';
const shellPath = '**/api/v1/terminal-shells';

function setup(world: World) {
  world.env.SHELL = join(world.folder, 'bin', system);
  world.env.ENV = join(world.folder, 'no-profile');
  writeFileSync(world.env.SHELL, "#!/bin/sh\nprintf 'system ready\\n'\nexec /bin/sh\n", { mode: 0o755 });
  writeFileSync(join(world.folder, 'bin', 'nu'), "#!/bin/sh\nprintf 'nu ready %s\\n' \"$1\"\nexec /bin/sh\n", { mode: 0o755 });
  const repo = world.repo('shop');
  repo.write('README.md', '# Shop\n');
  repo.commit('feat: start');
  return repo;
}

async function terminal(page: Page) {
  await page.keyboard.press('Control+`');
  const dock = page.getByRole('region', { name: 'Terminal', exact: true });
  await expect(dock.getByRole('application')).toBeVisible();
  return dock;
}

test('saves the default and opens a different shell for one terminal', async ({ page, world, ui }) => {
  await open(page, world, [setup(world)]);
  await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
  const select = page.getByRole('combobox', { name: 'Terminal', exact: true });
  await expect(select.locator('option').first()).toHaveText(`Follow system (${system})`);
  await expect(select).toHaveValue('');
  await select.scrollIntoViewIfNeeded();
  await check(page, `choose-shell-settings-${ui}`);
  const choices: ShellChoices = await call(page, 'GET', '/terminal-shells');
  const nu = choices.available.find((shell) => shell.name === 'nu')!;
  const saved = page.waitForResponse((response) =>
    response.url().endsWith('/terminal-shells') && response.request().method() === 'PUT' && response.ok(),
  );
  await select.selectOption(String(nu.id));
  await saved;
  await expect(select).toHaveValue(String(nu.id));

  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  const dock = await terminal(page);
  await expect(dock.getByRole('tab', { name: 'nu · 1' })).toBeVisible();
  await expect(dock.getByRole('application')).toContainText('nu ready --login');
  await dock.getByRole('button', { name: picker }).click();
  await page.getByRole('menuitem', { name: system, exact: true }).click();
  await expect(dock.getByRole('tab', { name: `${system} · 2` })).toHaveAttribute('aria-selected', 'true');
  await expect(dock.getByRole('application')).toContainText('system ready');

  await dock.getByRole('button', { name: 'New terminal', exact: true }).click();
  await expect(dock.getByRole('tab', { name: 'nu · 3' })).toHaveAttribute('aria-selected', 'true');
  await expect(dock.getByRole('application')).toContainText('nu ready --login');
  expect((await call(page, 'GET', '/terminal-shells')).preferred).toBe(nu.id);
  await check(page, `choose-shell-tabs-${ui}`);

  const missing = choices.available.find((shell) => shell.name === system)!;
  await call(page, 'PUT', '/terminal-shells', { shell: missing.id });
  rmSync(join(world.folder, 'bin', system));
  await dock.getByRole('button', { name: 'New terminal', exact: true }).click();
  await expect(dock.getByRole('tab', { name: 'sh · 4' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByText('Shell unavailable, using sh.', { exact: true })).toBeVisible();
});

test('hides the alternate shell menu with one choice', async ({ page, world }) => {
  // The host's /etc/shells varies. Give the UI a one-item catalog while
  // keeping terminal creation and output on the real service.
  await page.route(shellPath, async (route) => {
    const response = await route.fetch();
    const choices: ShellChoices = await response.json();
    const available = choices.available.filter((shell) => shell.name === system);
    await route.fulfill({ response, json: { ...choices, available } });
  });
  await open(page, world, [setup(world)]);
  const listed = page.waitForResponse((response) => response.url().endsWith('/terminal-shells') && response.ok());
  const dock = await terminal(page);
  const choices: ShellChoices = await (await listed).json();
  expect(choices.available).toHaveLength(1);
  await expect(dock.getByRole('tab', { name: `${system} · 1` })).toBeVisible();
  await expect(dock.getByRole('button', { name: 'New terminal', exact: true })).toBeVisible();
  await expect(dock.getByRole('button', { name: picker })).toHaveCount(0);
});
