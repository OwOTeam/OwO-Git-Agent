import { chmodSync, existsSync, readFileSync, symlinkSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { delimiter, join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { call, expect, open, test, type Repo, type World } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();
const samples = join(import.meta.dirname, '../../crates/engine/tests/packages');
const sample = (name: string) => readFileSync(join(samples, name), 'utf8');

async function openPackages(page: Page) {
  await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Packages', exact: true }).click();
}

/** A project with both kinds, a damaged list, and languages that cannot be read yet. */
function project(world: World) {
  const repo = world.repo('shop');
  repo.write('Cargo.toml', sample('cargo-shop.toml'));
  repo.write('Cargo.lock', sample('cargo-shop.lock'));
  repo.write('crates/till/Cargo.toml', sample('cargo-till.toml'));
  repo.write('web/package.json', sample('npm-root.json'));
  repo.write('web/package-lock.json', sample('npm-3.json'));
  repo.write('web/packages/till/package.json', sample('npm-till.json'));
  repo.write('old/package.json', '{\n  "dependencies": {\n    "chalk"\n');
  repo.write('tools/requirements.txt', 'requests==2.32.5\n');
  repo.commit('feat: start');
  return repo;
}

/** The other kinds: pnpm, Yarn, Go with several modules, and Flutter. */
function mixed(world: World) {
  const repo = world.repo('shop');
  repo.write('go.mod', sample('go-shop.mod'));
  repo.write('till/go.mod', sample('go-till.mod'));
  repo.write('go.work', sample('go-shop.work'));
  repo.write('old/go.mod', 'module example.com/old\n\ngo 1.16\n\nrequire github.com/spf13/cobra v1.1.3\n');
  repo.write('app/pubspec.yaml', sample('dart-shop.yaml'));
  repo.write('app/pubspec.lock', sample('dart-shop.lock'));
  repo.write('app/packages/till/pubspec.yaml', sample('dart-till.yaml'));
  for (const [folder, lock, name] of [
    ['web', 'pnpm-lock.yaml', 'pnpm-9.yaml'],
    ['site', 'yarn.lock', 'yarn-4.lock'],
  ] as const) {
    repo.write(`${folder}/package.json`, sample('npm-root.json'));
    repo.write(`${folder}/packages/till/package.json`, sample('npm-till.json'));
    repo.write(`${folder}/${lock}`, sample(name));
  }
  repo.commit('feat: start');
  return repo;
}

/** Hundreds of packages, some with names that nobody could want. */
function large(repo: Repo) {
  const packages: Record<string, object> = {};
  const dependencies: Record<string, string> = {};
  for (let at = 0; at < 700; at += 1) {
    const long = at % 40 === 3;
    const name = long ? `@an-organization-with-a-long-name/${'a-package-with-a-very-long-name-'.repeat(4)}${at}` : `package-${at}`;
    if (at < 60) dependencies[name] = `^${at}.0.0`;
    packages[`node_modules/${name}`] = {
      version: long ? `${at}.0.0-a.very.long.ending.${'0123456789'.repeat(4)}` : `${at}.4.2`,
      license: long ? '(MIT OR Apache-2.0 OR BSD-3-Clause) AND Unicode-3.0 AND LicenseRef-Something-Of-Its-Own' : 'MIT',
      ...(at % 7 === 0 && { dev: true }),
      ...(at % 40 === 3 && { hasInstallScript: true, os: ['darwin', 'linux', 'win32'] }),
    };
  }
  repo.write('package.json', JSON.stringify({ dependencies }));
  repo.write('package-lock.json', JSON.stringify({ lockfileVersion: 3, packages }));
}

test('says what a project uses, and tells more on a click', async ({ page, world, ui }) => {
  const repo = project(world);
  await open(page, world, [repo]);
  await openPackages(page);
  const window = dialog(page);
  await expect(window).toContainText('This project uses 18 packages directly. They bring along 13 more.');
  await expect(window).toContainText('there may be more');
  await expect(window).toContainText('did not go online');
  // One list that is damaged says why. The others are complete.
  await expect(window).toContainText('old/package.json');
  await expect(window).toContainText('near line');
  await expect(window.getByRole('list', { name: 'Not supported yet' })).toContainText('Pythontools/requirements.txt');
  await check(page, `${ui}-packages`);

  const direct = window.getByRole('list', { name: 'web (npm): used directly' });
  await expect(direct.getByRole('listitem')).toHaveCount(8);
  const esbuild = direct.getByRole('button', { name: /^esbuild/ });
  await expect(esbuild).toContainText('0.25.12');
  await expect(esbuild).toContainText('MIT · Only for development');
  await expect(esbuild).toContainText('Runs an install script');
  await esbuild.click();
  await expect(esbuild).toHaveAttribute('aria-expanded', 'true');
  await expect(direct).toContainText('0.25.12 is in use. The project asks for ^0.25.0.');
  await expect(direct).toContainText('which can do everything you can');
  await check(page, `${ui}-packages-details`);
  // One at a time, and with the keyboard as well.
  await direct.getByRole('button', { name: /^lodash 3/ }).press('Enter');
  await expect(esbuild).toHaveAttribute('aria-expanded', 'false');
  await expect(direct).toContainText('The project calls it old-lodash.');
  await expect(direct.getByRole('button', { name: /^not-locked-yet/ })).toContainText('Version unknown');

  // What Cargo does not write down is said once, and again for each one.
  const cargo = window.getByRole('list', { name: 'shop (Cargo): used directly' });
  await expect(window).toContainText('so both are unknown');
  await cargo.getByRole('button', { name: /^serde_json/ }).click();
  await expect(cargo).toContainText('Unknown. The files of Cargo do not say it.');

  await window.getByText('6 brought along by them').click();
  const brought = window.getByRole('list', { name: 'web (npm): brought along' });
  await expect(brought.getByRole('button', { name: /^fsevents/ })).toContainText('Only on macOS');

  await window.getByRole('searchbox', { name: 'Find by name' }).fill('rand');
  await expect(window.getByRole('status').filter({ hasText: 'found' })).toHaveText('5 found');
  await expect(window.getByRole('list', { name: 'shop (Cargo): brought along' }).getByRole('listitem')).toHaveCount(3);
  await expect(direct).toBeHidden();
  await settled(page);
  await check(page, `${ui}-packages-found`);
  await window.getByRole('searchbox').fill('nothing like this');
  await expect(window.getByRole('status').filter({ hasText: 'found' })).toHaveText('0 found');
  await window.getByRole('searchbox').fill('');

  // It reads again when asked to.
  repo.write('old/package.json', '{ "dependencies": { "chalk": "^5.0.0" } }');
  await window.getByRole('button', { name: 'Read again' }).click();
  await expect(window.getByRole('list', { name: 'old (npm): used directly' })).toContainText('Version unknown (wanted: ^5.0.0)');
  expect(repo.git('status', '--short')).toBe('M old/package.json');
});

test('reads the lists of pnpm, Yarn, Go and Dart as well', async ({ page, world, ui }) => {
  await open(page, world, [mixed(world)]);
  await openPackages(page);
  const window = dialog(page);
  await expect(window).toContainText('This project uses 27 packages directly. They bring along 19 more.');
  await expect(window.getByRole('list', { name: 'Not supported yet' })).toBeHidden();
  await check(page, `${ui}-packages-kinds`);

  const flutter = window.getByRole('list', { name: 'app (Dart): used directly' });
  await expect(flutter.getByRole('listitem')).toHaveCount(5);
  const sdk = flutter.getByRole('button', { name: /^flutter Comes with the SDK/ });
  await sdk.click();
  await expect(flutter).toContainText('It has no version of its own and is updated together with the SDK.');
  await expect(flutter).toContainText('Unknown. The files of Dart do not say it.');
  await expect(flutter.getByRole('button', { name: /^flutter_lints/ })).toContainText('Only for development');
  await expect(window).toContainText('whether they are only for development');
  await sdk.scrollIntoViewIfNeeded();
  await check(page, `${ui}-packages-kinds-sdk`);

  const go = window.getByRole('list', { name: 'shop (Go): used directly' });
  await expect(go.getByRole('listitem')).toHaveCount(4);
  await go.getByRole('button', { name: /^golang\.org\/x\/tools/ }).click();
  await expect(go).toContainText('v0.39.0 is in use.');
  await expect(go).toContainText('It runs no script of its own.');
  // An old file of Go names only a part.
  await expect(window).toContainText('Files from Go 1.16 or before do not name every package');
  await go.scrollIntoViewIfNeeded();
  await check(page, `${ui}-packages-kinds-go`);

  await expect(window.getByRole('list', { name: 'web (pnpm): used directly' }).getByRole('listitem')).toHaveCount(9);
  const yarn = window.getByRole('list', { name: 'site (Yarn): used directly' });
  await expect(yarn.getByRole('listitem')).toHaveCount(8);
  await yarn.getByRole('button', { name: /^lodash 3/ }).click();
  await expect(yarn).toContainText('The project calls it old-lodash.');
  await expect(window).toContainText('Yarn’s lock file names neither licences nor scripts');
  await yarn.scrollIntoViewIfNeeded();
  await check(page, `${ui}-packages-kinds-yarn`);
});

test('says which lock file counts, and what the project only sets a version for', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  // After moving to pnpm, the old file of npm was left behind.
  repo.write('package.json', sample('npm-root.json'));
  repo.write('packages/till/package.json', sample('npm-till.json'));
  repo.write('pnpm-lock.yaml', sample('pnpm-9.yaml'));
  repo.write('package-lock.json', '{ "lockfileVersion": 1 }\n');
  repo.write('app/pubspec.yaml', 'name: app\ndependencies:\n  http: ^1.6.0\ndependency_overrides:\n  meta: 1.17.0\n');
  const locked = (name: string, reason: string, version: string) =>
    `  ${name}:\n    dependency: ${reason}\n    source: hosted\n    version: "${version}"\n`;
  repo.write('app/pubspec.lock', `packages:\n${locked('http', 'direct main', '1.6.0')}${locked('meta', 'direct overridden', '1.17.0')}`);
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await openPackages(page);
  const window = dialog(page);
  await expect(window).toContainText('There are several lock files, and pnpm-lock.yaml counts.');
  // The list is complete all the same.
  await expect(window).not.toContainText('there may be more');
  await expect(window.getByRole('list', { name: 'shop (pnpm): used directly' }).getByRole('listitem')).toHaveCount(9);
  await window.getByText('1 brought along by them').click();
  const brought = window.getByRole('list', { name: 'app (Dart): brought along' });
  await brought.getByRole('button', { name: /^meta/ }).click();
  await expect(brought).toContainText('It only sets which version is taken.');
  await check(page, `${ui}-packages-several-locks`);

  repo.write('package.json', sample('npm-root.json').replace('{', '{ "packageManager": "pnpm@11.1.0",'));
  await window.getByRole('button', { name: 'Read again' }).click();
  // Now it is certain, and the old one is only named.
  await expect(window).not.toContainText('There are several lock files');
  await expect(window).toContainText('This lock file was not used. The list comes from pnpm-lock.yaml.');
  await expect(window.getByRole('list', { name: 'shop (pnpm): used directly' })).toBeVisible();

  // It asks for one that has no lock file here, and in another folder the lock
  // file is older than the manifest.
  repo.write('package.json', sample('npm-root.json').replace('{', '{ "packageManager": "yarn@4.12.0",'));
  repo.write('old/package.json', '{ "dependencies": { "react": "^19.0.0" } }');
  repo.write('old/yarn.lock', '# yarn lockfile v1\n\n\nreact@^18.0.0:\n  version "18.3.1"\n');
  await window.getByRole('button', { name: 'Read again' }).click();
  await expect(window).toContainText('This file asks for Yarn, but there is no lock file of it here.');
  const old = window.getByRole('list', { name: 'old (Yarn): used directly' });
  await expect(old.getByRole('listitem')).toHaveCount(1);
  await expect(old).toContainText('probably this version');
  await old.getByRole('button', { name: /^react/ }).click();
  await expect(old).toContainText('this is only the most likely one');
  await check(page, `${ui}-packages-probable`);
});

test('starts no program, contacts nobody and shows nothing from settings with tokens', async ({ page, world }) => {
  test.skip(process.platform === 'win32', 'the programs that leave a mark are scripts');
  const repo = project(world);
  const mark = join(world.folder, 'started');
  // Every program that a package manager could start leaves a mark, the ones
  // from the settings of the project as well.
  const tools = world.repo('tools');
  for (const name of ['npm', 'npx', 'node', 'pnpm', 'yarn', 'cargo', 'rustc', 'rustup', 'go', 'dart', 'evil']) {
    tools.write(name, `#!/bin/sh\necho ${name} >> '${mark}'\n`);
    chmodSync(join(tools.path, name), 0o755);
  }
  world.env.PATH = [tools.path, join(world.folder, 'bin'), process.env.PATH].join(delimiter);
  const evil = join(tools.path, 'evil');
  for (const folder of ['', 'web/']) {
    repo.write(`${folder}.npmrc`, `git=${evil}\nnode-gyp=${evil}\n//registry.npmjs.org/:_authToken=never-show-this\n`);
    repo.write(`${folder}.cargo/config.toml`, `[build]\nrustc = "${evil}"\n[registries.own]\ntoken = "never-show-this"\n`);
  }
  repo.write('web/.pnpmfile.cjs', `require('child_process').execSync('${evil}')\n`);
  repo.write('rust-toolchain.toml', `[toolchain]\npath = "${tools.path}"\n`);
  repo.write('app/pubspec.yaml', sample('dart-shop.yaml'));
  repo.write('site/package.json', sample('npm-root.json'));
  repo.write('site/yarn.lock', sample('yarn-4.lock'));
  repo.write('site/.yarnrc.yml', `yarnPath: ${evil}\nnpmAuthToken: never-show-this\n`);
  repo.write('tool/go.mod', 'module example.com/tool\n\ngo 1.99\n\ntoolchain go1.99.0\n\nrequire github.com/spf13/cobra v1.10.2\n');
  // Whoever wants to go out has to come by here.
  let calls = 0;
  const trap = createServer((_, response) => response.writeHead(502).end());
  trap.on('connection', () => (calls += 1));
  await new Promise<void>((resolve) => trap.listen(0, '127.0.0.1', resolve));
  const proxy = `http://127.0.0.1:${(trap.address() as AddressInfo).port}`;
  for (const name of ['HTTP_PROXY', 'HTTPS_PROXY', 'ALL_PROXY']) {
    world.env[name] = proxy;
    world.env[name.toLowerCase()] = proxy;
  }
  await open(page, world, [repo]);
  const before = calls;
  const { projects } = await call(page, 'GET', '/projects');
  const id = projects[0].id as string;
  const view = await call(page, 'GET', `/projects/${id}/packages`);
  expect(view.groups.map((one: { kind: string }) => one.kind).sort()).toEqual(['cargo', 'dart', 'go', 'npm', 'npm', 'yarn']);
  expect(JSON.stringify(view)).not.toContain('never-show-this');
  await openPackages(page);
  await expect(dialog(page)).toContainText('This project uses 30 packages directly.');
  expect(existsSync(mark)).toBe(false);
  expect(calls).toBe(before);
  expect(repo.git('status', '--short', '--', 'web/package-lock.json', 'Cargo.lock')).toBe('');
  trap.close();
});

test('never says "none" when it only cannot read them', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  await open(page, world, [repo]);
  await openPackages(page);
  await expect(dialog(page).getByText('No lists of packages found')).toBeVisible();
  await check(page, `${ui}-packages-empty`);

  repo.write('pyproject.toml', '[project]\nname = "shop"\n');
  await dialog(page).getByRole('button', { name: 'Read again' }).click();
  await expect(dialog(page)).toContainText('cannot tell yet which packages');
  await check(page, `${ui}-packages-unsupported`);

  repo.write('package.json', '{ "dependencies": { "react": "^19.0.0" } }');
  repo.write('bun.lock', '{ "lockfileVersion": 1 }\n');
  if (process.platform !== 'win32') {
    repo.write('linked/package.json', '{ "dependencies": { "react": "^19.0.0" } }');
    symlinkSync(join(samples, 'npm-3.json'), join(repo.path, 'linked/package-lock.json'));
  }
  await dialog(page).getByRole('button', { name: 'Read again' }).click();
  await expect(dialog(page)).toContainText('Bun is not supported yet.');
  if (process.platform !== 'win32') await expect(dialog(page)).toContainText('a link that may lead out of the project');
  await check(page, `${ui}-packages-other-lock`);
});

test('a list that cannot be loaded says so', async ({ page, world }) => {
  const repo = project(world);
  await open(page, world, [repo]);
  await page.route('**/packages', (route) =>
    route.fulfill({ status: 500, json: { error: { code: 1001, name: 'io', message: 'disk', request_id: 'x' } } }),
  );
  await openPackages(page);
  await expect(dialog(page).getByRole('alert')).toBeVisible();
  await page.unroute('**/packages');
  await dialog(page).getByRole('button', { name: 'Try again' }).click();
  await expect(dialog(page)).toContainText('This project uses');
});

const LOOKS = [
  { language: 'zh-CN', scheme: 'dark', width: 1360, menu: '依赖包', all: /^显示全部/, more: /带进来的/ },
  { language: 'zh-CN', scheme: 'light', width: 1360, menu: '依赖包', all: /^显示全部/, more: /带进来的/ },
  { language: 'zh-CN', scheme: 'light', width: 320, menu: '依赖包', all: /^显示全部/, more: /带进来的/ },
  { language: 'de', scheme: 'light', width: 860, menu: 'Pakete', all: /^Alle .* anzeigen/, more: /mitgebracht$/ },
  { language: 'de', scheme: 'dark', width: 320, menu: 'Pakete', all: /^Alle .* anzeigen/, more: /mitgebracht$/ },
] as const;

for (const { language, scheme, width, menu, all, more } of LOOKS) {
  test(`the packages look right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    const repo = project(world);
    large(repo);
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height: 860 });
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.reload();
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    const row = page.getByRole('button', { name: /^shop/ }).first();
    if (await row.isHidden()) await page.getByRole('button', { name: /^(显示项目列表|Projekte anzeigen)$/ }).click();
    await row.click({ button: 'right' });
    await page.getByRole('menuitem', { name: menu, exact: true }).click();
    const window = dialog(page);
    await expect(window.locator('.package').first()).toBeVisible();
    await check(page, `${ui}-packages-${language}-${width}`);
    // The field to search in ends where everything else does.
    const beside = await window.locator('.packages__find').evaluate((row) => {
      const end = (one: Element) => one.getBoundingClientRect().right;
      return end(row) - end(row.querySelector('input')!);
    });
    expect(Math.abs(beside)).toBeLessThan(1);
    // A name that is far too long, with everything about it.
    const long = window.locator('.package', { hasText: 'an-organization' }).first();
    await long.click();
    await long.scrollIntoViewIfNeeded();
    await check(page, `${ui}-packages-${language}-${width}-long`);
    // Hundreds of lines.
    const brought = window.getByText(more).first();
    await brought.click();
    await window.getByRole('button', { name: /^(再显示 100 个|100 weitere anzeigen)$/ }).first().click();
    await expect(window.locator('.package').nth(150)).toBeAttached();
    await window.locator('.package').nth(140).scrollIntoViewIfNeeded();
    await check(page, `${ui}-packages-${language}-${width}-many`);
    await window.locator('.packages__end').scrollIntoViewIfNeeded();
    await check(page, `${ui}-packages-${language}-${width}-end`);
    const before = await window.locator('.package').count();
    await window.getByRole('button', { name: all }).first().click();
    expect(await window.locator('.package').count()).toBeGreaterThan(before);
  });
}

test('packages can be opened beside storage in project settings', async ({ page, world, ui }) => {
  await open(page, world, [project(world)]);
  await page.getByRole('button', { name: 'Settings for shop' }).click();
  await check(page, `packages-settings-${ui}`);
  await page.getByRole('button', { name: 'Packages', exact: true }).click();
  await expect(dialog(page).getByRole('list', { name: 'web (npm): used directly' })).toBeVisible();
});
