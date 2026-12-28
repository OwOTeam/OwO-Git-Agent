import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { drop } from './drop';
import { expect, open, test, useModel, type World } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();

async function start(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  return repo;
}

async function ask(page: Page, question: string) {
  await page.getByLabel('Your question').fill(question);
  await page.getByRole('button', { name: 'Send' }).click();
}

test('answers are formatted, and nothing in them can run', async ({ page, world, model, ui }) => {
  await start(page, world);
  await useModel(page, model);
  model.reply =
    '## Next steps\n\n1. **Write tests**\n2. Run `cargo test`\n\nSee `README.md` or `foo.bar()`.\n\n```rust\nfn main() {}\n```\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n' +
    '<img src=x onerror="document.title=1"><script>document.title=2</script>\n\n[Docs](https://example.com)';
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await ask(page, 'What **next**?');
  const answer = page.locator('.answer');
  await expect(answer.getByRole('heading', { name: 'Next steps' })).toBeVisible();
  await expect(answer.locator('strong')).toHaveText('Write tests');
  await expect(answer.locator('ol > li')).toHaveCount(2);
  await expect(answer.locator('pre')).toContainText('fn main() {}');
  await expect(answer.locator('pre .code-keyword')).toHaveText('fn');
  const command = answer.locator('li code');
  await expect(command).toHaveText('cargo test');
  await expect(command.locator('.code-title')).toHaveText(['cargo', 'test']);
  for (const plain of ['README.md', 'foo.bar()']) {
    await expect(answer.locator('p code', { hasText: plain })).toHaveText(plain);
    await expect(answer.locator('p code', { hasText: plain }).locator('[class^="code-"]')).toHaveCount(0);
  }
  await expect(answer.getByRole('cell', { name: '2' })).toBeVisible();
  await expect(answer.getByRole('link', { name: 'Docs' })).toHaveAttribute('rel', /noopener/);
  await expect(answer.locator('script')).toHaveCount(0);
  await expect(page).toHaveTitle(/^shop/);
  // What the user wrote stays as it was typed.
  await expect(page.getByText('What **next**?').first()).toBeVisible();
  await check(page, `${ui}-answer`);
});

test('conversations are kept for each project and can be managed', async ({ page, world, model, ui }) => {
  const repo = await start(page, world);
  await useModel(page, model);
  await page.getByRole('button', { name: 'Ask AI' }).click();
  model.reply = 'First answer';
  await ask(page, 'What happened here?');
  await expect(page.getByText('First answer')).toBeVisible();
  await page.getByRole('button', { name: 'New conversation' }).click();
  model.reply = 'Second answer';
  await ask(page, 'What is risky?');
  await expect(page.getByText('Second answer')).toBeVisible();

  // Still there after a restart of the window, and it goes on where it was.
  await page.reload();
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await page.getByRole('button', { name: 'Earlier conversations' }).click();
  const list = page.getByRole('list', { name: 'Earlier conversations' });
  const field = page.getByLabel('Your question');
  const history = page.getByRole('button', { name: 'Earlier conversations' });
  await expect(field).toBeHidden();
  await expect(page.getByRole('button', { name: 'Send' })).toHaveCount(0);
  await page.getByRole('button', { name: 'New conversation' }).click();
  await field.fill('A new topic');
  await history.click();
  await list.getByRole('button', { name: /^What happened here/ }).click();
  await expect(field).toHaveValue('');
  await expect(page.locator('.chat-target')).toContainText('What happened here?');
  await field.fill('First follow-up');
  await history.click();
  await list.getByRole('button', { name: /^What is risky/ }).click();
  await expect(field).toHaveValue('');
  await field.fill('Second follow-up');
  await page.getByRole('button', { name: 'New conversation' }).click();
  await expect(field).toHaveValue('A new topic');
  await history.click();
  await expect(list.getByRole('listitem')).toHaveCount(2);
  await check(page, `${ui}-chats`);
  await list.getByRole('button', { name: /^What happened here/ }).click();
  await expect(page.getByText('First answer')).toBeVisible();
  await expect(field).toHaveValue('First follow-up');
  model.reply = 'Third answer';
  await ask(page, 'Go on');
  await expect(page.getByText('Third answer')).toBeVisible();
  expect(model.requests.at(-1)).toContain('First answer');

  await page.getByRole('button', { name: 'Earlier conversations' }).click();
  const row = (name: string) => list.getByRole('listitem').filter({ hasText: name });
  const choose = async (name: string, action: string) => {
    await row(name)
      .getByRole('button', { name: `More actions for ${name}` })
      .click();
    await page.getByRole('menuitem', { name: action, exact: true }).click();
  };
  await choose('What happened here?', 'Rename');
  await dialog(page).getByLabel('Name').fill('History');
  await dialog(page).getByRole('button', { name: 'Rename' }).click();
  await expect(row('History')).toContainText('4 messages');

  await choose('What is risky?', 'Archive');
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await page.getByLabel('Show archived (1)').check();
  await expect(row('What is risky?')).toBeVisible();
  await choose('What is risky?', 'Delete');
  await expect(dialog(page)).toContainText('It cannot be brought back');
  await dialog(page).getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('Nothing is archived')).toBeVisible();

  // With the other data of the program, and not in the repository.
  const folder = join(world.folder, 'home/chats');
  const [project] = readdirSync(folder);
  const files = readdirSync(join(folder, project!));
  expect(files).toHaveLength(1);
  expect(readFileSync(join(folder, project!, files[0]!), 'utf8')).toContain('"title": "History"');
  expect(repo.git('status', '--porcelain')).toBe('');
});

test('folders and files that are dropped on the window become projects', async ({ page, world, ui }) => {
  const known = await start(page, world);
  const fresh = world.repo('fresh');
  fresh.write('src/main.rs', 'fn main() {}\n');
  fresh.commit('init');
  const other = world.repo('other');
  other.write('only-here.txt', '1\n');
  const title = page.getByRole('heading', { level: 1 });

  await drop(page, fresh.path);
  await expect(title).toHaveText('fresh');
  await expect(page.getByText('Added fresh')).toBeVisible();

  // Any file leads to the repository it belongs to.
  await drop(page, join(other.path, 'only-here.txt'));
  await expect(title).toHaveText('other');

  // Nothing is added twice. `adding.spec` has the other ways.
  await drop(page, known.path);
  await expect(page.getByText('“shop” is on the list already')).toBeVisible();
  await expect(title).toHaveText('other');
  await expect(page.getByRole('navigation').getByRole('listitem')).toHaveCount(3);

  const plain = world.repo('plain/inner');
  await drop(page, join(world.projects, 'plain'));
  await expect(dialog(page)).toContainText('“plain” contains 1 repository. Add it?');
  await dialog(page).getByRole('button', { name: 'Add' }).click();
  await expect(title).toHaveText('inner');
  expect(existsSync(join(plain.path, '.git'))).toBe(true);

  await drop(page, join(world.folder, 'gitconfig'));
  await expect(page.getByText('“gitconfig” does not belong to a Git repository')).toBeVisible();
  // `takeover.spec` goes on from here.
  await expect(page.getByRole('button', { name: 'Use Git for this folder' })).toBeVisible();

  // Somewhere the program does not look: it says so and offers the other way.
  await drop(page, join(import.meta.dirname, 'ask.spec.ts'));
  await expect(page.getByText('“ask.spec.ts” was not found')).toBeVisible();
  await page.getByRole('button', { name: 'Enter the folder' }).click();
  await expect(dialog(page).getByLabel('Folder')).toBeVisible();
  await check(page, `${ui}-drop-lost`);
});
