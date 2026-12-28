import { chmodSync, existsSync } from 'node:fs';
import { check, colourOf } from './checks';
import { agree, call, diverged, expect, open, plan, restore, sync, test, useModel } from './world';

test('stages one part, commits it, and shows it in the history', async ({ page, world }) => {
  const repo = world.repo('code');
  const lines = Array.from({ length: 40 }, (_, at) => `line ${at + 1}\n`);
  repo.write('list.txt', lines.join(''));
  repo.commit('feat: list');
  repo.write('list.txt', lines.join('').replace('line 2\n', 'line two\n').replace('line 39\n', 'line thirty-nine\n'));
  await open(page, world, [repo]);

  await page.getByRole('button', { name: 'Stage this part' }).first().click();
  await expect(page.getByRole('list', { name: 'Staged', exact: true }).getByText('list.txt')).toBeVisible();
  await page.getByLabel('Commit message').fill('fix: second line');
  await page.getByRole('button', { name: 'Commit 1 file' }).click();
  await expect(page.getByText('Committed', { exact: true })).toBeVisible();
  expect(repo.git('show', '--format=%s', 'HEAD')).toContain('+line two');
  expect(repo.git('diff')).toContain('+line thirty-nine');

  await page.getByRole('tab', { name: 'History' }).click();
  await expect(page.getByRole('listitem').filter({ hasText: 'fix: second line' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Changes in list.txt' })).toContainText('line two');
});

test('discards only after a question and restores from the backup', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  repo.write('a.txt', 'old\n');
  repo.commit('init');
  repo.write('a.txt', 'precious\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Discard changes in a.txt' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Discard changes' }).click();
  await expect(page.getByText('Nothing to commit')).toBeVisible();
  expect(repo.read('a.txt')).toBe('old\n');

  await restore(page, ui, 'Discarded changes main');
  const question = page.getByRole('dialog');
  await expect(question).toContainText('Discarded changes main');
  await expect(question).toContainText('a.txt');
  await question.getByRole('button', { name: 'Cancel' }).click();
  const file = page.locator('.path-list').filter({ hasText: 'a.txt' });
  await expect(file).toContainText('+1 −1');
  await file.getByText('a.txt', { exact: true }).click();
  await expect(page.locator('.diff').filter({ hasText: 'precious' })).toBeVisible();
  await page.getByRole('button', { name: 'Restore', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByText('Backup restored')).toBeVisible();
  expect(repo.read('a.txt')).toBe('precious\n');
});

test('a commit is finished although the window was closed', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.git('add', '--all');
  repo.write('.git/hooks/pre-commit', '#!/bin/sh\nsleep 1\n');
  chmodSync(`${repo.path}/.git/hooks/pre-commit`, 0o755);
  repo.git('config', 'core.hooksPath', '.git/hooks');
  await open(page, world, [repo]);
  await page.getByLabel('Commit message').fill('feat: slow hook');
  await page.getByRole('button', { name: 'Commit 1 file' }).click();
  await page.waitForTimeout(300);
  expect(existsSync(`${repo.path}/.git/refs/heads/main`)).toBe(false);
  await page.close();
  await expect.poll(() => existsSync(`${repo.path}/.git/refs/heads/main`)).toBe(true);
  expect(repo.git('log', '--format=%s')).toBe('feat: slow hook');
  expect(existsSync(`${repo.path}/.git/index.lock`)).toBe(false);
});

test('keeps a half-written message', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  await open(page, world, [repo]);
  await page.getByLabel('Commit message').fill('wip: thinking');
  await page.reload();
  await expect(page.getByLabel('Commit message')).toHaveValue('wip: thinking');
});

test('previews merge and rebase, then resolves the conflict by hand', async ({ page, world, ui }) => {
  const repo = diverged(world);
  await open(page, world, [repo]);
  const dialog = await plan(page, ui, 'main', 'topic');
  await expect(dialog.getByText('Conflicts in 1 file')).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Merge main and resolve conflicts' })).toBeEnabled();
  await dialog.getByText('Show 1 changed file', { exact: true }).click();
  await dialog.locator('.path-list').getByText('greeting.txt', { exact: true }).click();
  await expect(dialog).toContainText('hello from main');
  await expect(dialog.getByText('Stops at commit 1 of 1, “feat: greet from topic”')).toBeVisible();
  await expect(dialog.getByText('In a merge you resolve them once')).toBeVisible();
  expect(repo.git('status', '--porcelain')).toBe('');
  await dialog.getByRole('button', { name: 'Rebase' }).click();

  // The sides carry names, because Git swaps "ours" and "theirs" here.
  await expect(page.getByRole('tab', { name: 'Conflicts' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByText(/^Commit \d+ of \d+ from topic changes lines/)).toBeVisible();
  // Orange wherever it is said: it waits for a decision, and nothing is broken.
  const waits = page.locator('.states__one--conflicts');
  await expect(waits).toHaveText('1 conflict');
  expect(await colourOf(waits)).toBe('orange');
  expect(await colourOf(page.getByRole('region', { name: 'Conflict 1 of 1' }).locator('.tag, .badge').first())).toBe('orange');
  const block = page.getByRole('region', { name: 'Conflict 1 of 1' });
  await expect(block.getByRole('figure').first()).toContainText('The target branch · main');
  await expect(block.getByRole('figure').first()).toContainText('hello from main');
  const save = page.getByRole('button', { name: 'Save and mark as resolved' });
  await expect(save).toBeDisabled();
  await block.getByRole('button', { name: 'A, then B' }).click();
  await block.getByLabel('Result').fill('hello from both\n');
  await save.click();

  await expect(page.getByText('All conflicts are resolved')).toBeVisible();
  await expect(page.getByLabel('Commit message')).toHaveCount(0);
  await page.getByRole('button', { name: 'Finish the rebase' }).click();
  await agree(page, 'Finish the rebase');
  await expect(page.getByText('Finished')).toBeVisible();
  expect(repo.read('greeting.txt')).toBe('title\nhello from both\nend\n');
  expect(repo.git('rev-list', '--count', '--merges', 'HEAD')).toBe('0');
});

test('aborting a merge brings everything back', async ({ page, world, ui }) => {
  const repo = diverged(world);
  const before = repo.git('rev-parse', 'HEAD');
  await open(page, world, [repo]);
  const dialog = await plan(page, ui, 'main', 'topic');
  await dialog.getByRole('button', { name: 'Merge' }).click();
  await page.getByRole('button', { name: 'Abort' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Abort' }).click();
  await expect(page.getByText('Everything is as before')).toBeVisible();
  expect(repo.git('rev-parse', 'HEAD')).toBe(before);
  expect(repo.git('status', '--porcelain')).toBe('');
});

test('a pull with commits on both sides leads to the preview', async ({ page, world, ui }) => {
  const repo = world.repo('app');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  const remote = `${world.folder}/remote.git`;
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  repo.write('theirs.txt', '1\n');
  repo.commit('theirs');
  repo.git('push', '-q', 'origin', 'main');
  repo.git('reset', '-q', '--hard', 'HEAD~1');
  repo.git('branch', '-q', '--set-upstream-to=origin/main');
  repo.write('mine.txt', '1\n');
  repo.commit('mine');
  await open(page, world, [repo]);
  await sync(page, ui, 'Pull');
  const dialog = ui === 'glass' ? page.getByRole('region', { name: /^Bring/ }) : page.getByRole('dialog');
  await expect(dialog.getByText('the history stays a straight line')).toBeVisible();
  await dialog.getByRole('button', { name: 'Rebase' }).click();
  await expect(page.getByText('origin/main is now part of main')).toBeVisible();
  expect(repo.git('log', '--format=%s')).toBe('mine\ntheirs\ninit');
  await sync(page, ui, 'Push');
  await agree(page, 'Push');
  await expect(page.getByText('Pushed')).toBeVisible();
});

test('AI suggests a resolution, and only saving writes it', async ({ page, world, model }) => {
  const repo = diverged(world);
  repo.git('config', 'merge.conflictStyle', 'merge');
  try {
    repo.git('merge', 'main');
  } catch {
    // Conflicts are the point.
  }
  model.reply = JSON.stringify({
    summary: 'Both sides changed the greeting.',
    checks: ['Run the greeting test'],
    conflicts: [{ number: 1, choice: 'custom', content: 'hello from topic and main', reason: 'Keeps both.', confidence: 'low' }],
  });
  await open(page, world, [repo]);
  await useModel(page, model);
  const before = repo.read('greeting.txt');
  await page.getByRole('button', { name: 'Suggest with AI' }).click();
  await expect(page.getByText('Both sides changed the greeting.')).toBeVisible();
  await expect(page.getByText('AI: unsure, please check')).toBeVisible();
  await expect(page.getByLabel('Result')).toHaveValue('hello from topic and main\n');
  expect(repo.read('greeting.txt')).toBe(before);
  await page.getByRole('button', { name: 'Save and mark as resolved' }).click();
  await expect(page.getByText('All conflicts are resolved')).toBeVisible();
  expect(repo.read('greeting.txt')).toBe('title\nhello from topic and main\nend\n');
});

test('AI writes a commit message and answers questions', async ({ page, world, model }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.write('.env', 'TOKEN=topsecret\n');
  repo.git('add', '--all');
  await open(page, world, [repo]);
  await useModel(page, model);
  model.reply = 'feat: add a';
  await page.getByRole('button', { name: 'Write with AI' }).click();
  await expect(page.getByLabel('Commit message')).toHaveValue('feat: add a');
  expect(model.requests.join()).not.toContain('topsecret');

  model.reply = 'There is one new file.';
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await page.getByLabel('Your question').fill('What is new?');
  await page.keyboard.press('Enter');
  await expect(page.getByText('There is one new file.')).toBeVisible();
});

test('sets up a model and asks before code leaves the computer', async ({ page, world, model }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.git('add', '--all');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Write with AI' }).click();
  await page.getByRole('button', { name: 'Open AI settings' }).click();
  await page.getByRole('button', { name: 'Add a provider' }).click();
  const dialog = page.getByRole('dialog').last();
  await dialog.getByLabel('Provider').selectOption({ label: 'Custom gateway' });
  // Without an address there is nothing to save.
  await dialog.getByRole('button', { name: 'Save and use' }).click();
  await expect(dialog.getByLabel('Address')).toBeFocused();
  await dialog.getByLabel(/^Name/).fill('Work gateway');
  await dialog.getByLabel('Address').fill(model.url);
  await dialog.getByRole('button', { name: 'Save and load models' }).click();
  await expect(dialog.getByText('2 models available')).toBeVisible();
  await dialog.getByRole('button', { name: 'Save and test' }).click();
  await expect(page.getByText('Work gateway answers: ok')).toBeVisible();
  // Its name stands wherever a model is chosen.
  await expect(dialog.getByLabel('Provider').locator('option:checked')).toHaveText('Work gateway');

  // A cloud provider: the question comes before any request.
  await dialog.getByLabel('Provider').selectOption('deepseek');
  await dialog.getByLabel('API key').fill('test-only');
  await dialog.getByRole('button', { name: 'Save and use' }).click();
  await expect(page.getByText('DeepSeek is now used')).toBeVisible();
  // First the window of the provider, then the settings.
  await page.keyboard.press('Escape');
  await expect(page.getByLabel('API key', { exact: true })).toBeHidden();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.getByRole('button', { name: 'Write with AI' }).click();
  await expect(page.getByRole('heading', { name: 'May a cloud model read the code of code?' })).toBeVisible();
  // Here the program decides what is sent. For agents it says something else.
  await expect(page.getByRole('dialog')).toContainText('Files such as .env and keys are left out');
  await expect(page.getByRole('dialog')).not.toContainText('opens files by itself');
  await page.getByRole('button', { name: 'Local models only' }).click();
  await page.getByRole('button', { name: 'Write with AI' }).click();
  await expect(page.getByText('This project allows only local models.')).toBeVisible();
});

test('reviews the exact lines, both part counts and a safe undo', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  const path = 'src/new/a-component-with-a-very-long-name-that-needs-more-space.txt';
  const lines = Array.from({ length: 42 }, (_, at) => `tea${at + 1}\n`).join('');
  repo.write(path, lines);
  repo.commit('feat: tea list');
  repo.write(path, lines.replace('tea2\n', 'two\n').replace('tea14\n', 'fourteen\n').replace('tea27\n', 'price\n'));
  await open(page, world, [repo]);
  await call(page, 'PUT', '/settings', { ...await call(page, 'GET', '/settings'), confirm_changes: true });
  await page.reload();
  // Glass shows a single column below 1024px. Keep the diff open for staging.
  await page.setViewportSize({ width: 1050, height: 720 });
  const dialog = page.getByRole('dialog').last();
  const part = page.getByRole('button', { name: 'Stage this part' });
  await part.last().click();
  const pair = async (n: number, added: string) => {
    const rows = dialog.locator('.diff tr');
    await expect(rows.first().locator('td')).toHaveText([String(n), '', '-tea' + n]);
    await expect(rows.last().locator('td')).toHaveText(['', String(n), '+' + added]);
    expect(await colourOf(rows.first())).toBe('red');
    expect(await colourOf(rows.last())).toBe('green');
  };
  await pair(27, 'price');
  await expect(dialog).not.toContainText('tea23');
  await agree(page, 'Cancel');
  for (const count of [2, 1]) {
    await part.first().click();
    await agree(page, 'Stage');
    await expect(part).toHaveCount(count);
  }
  const partial = page.getByText('Partially staged · 1 part', { exact: true });
  await expect(partial).toBeVisible();
  await expect(page.getByText('Partially staged · 2 parts', { exact: true })).toBeVisible();
  await page.getByRole('list', { name: 'Staged', exact: true }).getByText(/a-component-with/).first().click();
  await page.getByRole('button', { name: 'Unstage this part' }).last().click();
  await pair(14, 'fourteen');
  await agree(page, 'Cancel');
  await page.setViewportSize({ width: 860, height: 720 });
  if (ui === 'glass') await page.getByRole('button', { name: 'Back', exact: true }).click();
  const folder = page.getByRole('list', { name: 'Not staged' }).getByText('src/new/', { exact: true });
  await expect(folder).toBeVisible();
  expect(await folder.evaluate((item) => item.clientWidth >= item.scrollWidth)).toBe(true);
  const note = (await partial.boundingBox())!;
  const place = (await folder.boundingBox())!;
  expect(note.y).toBeLessThan(place.y + place.height);
  await check(page, `partial-long-path-${ui}`);
  await page.getByLabel('Commit message').fill('feat: two teas');
  await page.getByRole('button', { name: 'Commit 1 file' }).click();
  await expect(dialog).toContainText('Partially staged · Commit 2 parts, leave 1 part out');
  await agree(page, 'Cancel');
  const discard = page.getByRole('button', { name: `Discard changes in ${path}` });
  await expect(discard).toHaveAttribute('title', 'Discard changes');
  await discard.hover();
  await expect.poll(() => colourOf(discard)).toBe('red');
  await discard.focus();
  await page.mouse.move(0, 0);
  await expect.poll(() => colourOf(discard)).toBe('red');
  await discard.click();
  await expect(dialog).toContainText('Discard 1 part, keep 2 parts staged');
  await pair(27, 'price');
  await expect(dialog).not.toContainText('owo-trash');
  await agree(page, 'Discard changes');
  await page.getByRole('button', { name: 'Undo discard' }).click();
  await agree(page, 'Restore');
  await expect.poll(() => repo.git('diff')).toContain('+price');
  expect(repo.git('diff', '--cached')).toContain('+fourteen');
});

test('undo lists newer work before offering a restore', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('note.txt', 'idea\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Discard changes in note.txt' }).click();
  await expect(page.getByRole('dialog')).toContainText('owo-trash');
  await agree(page, 'Discard changes');
  await expect(page.getByText('Nothing to commit')).toBeVisible();
  repo.write('note.txt', 'new\n');
  await page.getByRole('button', { name: 'Undo discard' }).click();
  await expect(page.getByText('Restoring would overwrite changes in these files')).toBeVisible();
  await expect(page.getByText(/Move matching files aside/)).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(repo.read('note.txt')).toBe('new\n');
});

test('the empty changes pane is centered', async ({ page, world, ui }) => {
  const repo = world.repo('clean');
  await open(page, world, [repo]);
  await expect(page.getByText('Nothing to commit')).toBeVisible();
  await check(page, `clean-changes-${ui}`);
});

test('a fast-forward shows the incoming changes without making a merge commit', async ({ page, world, ui }) => {
  const repo = world.repo('books');
  repo.write('file.txt', 'one\n');
  repo.commit('start');
  repo.git('branch', 'previous');
  repo.write('file.txt', 'two\n');
  repo.commit('next');
  repo.git('switch', '-q', 'previous');
  await open(page, world, [repo]);
  const area = await plan(page, ui, 'main', 'previous');
  await expect(area).toContainText('Fast-forward without a merge commit.');
  await area.getByText('Show 1 changed file', { exact: true }).click();
  await area.locator('.path-list').getByText('file.txt', { exact: true }).click();
  await expect(area).toContainText('two');
  await area.getByRole('button', { name: 'Merge main', exact: true }).click();
  await expect.poll(() => repo.git('rev-parse', 'HEAD')).toBe(repo.git('rev-parse', 'main'));
});

test('empty sections offer a way to get started', async ({ page, world, ui }) => {
  const repo = world.repo('new');
  repo.write('a', 'one');
  repo.commit('first');
  await open(page, world, [repo]);
  await page.getByRole('tab', { name: 'Branches and backups' }).click();
  await expect(page.getByText('No remote yet', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Add a remote' })).toBeVisible();
  if (ui === 'glass') await page.getByRole('button', { name: 'Tags', exact: true }).click();
  await expect(page.getByText('No tags yet', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: /^Create (signed )?tag$/ })).toBeVisible();
  if (ui === 'glass') await page.getByRole('button', { name: 'Backups', exact: true }).click();
  await expect(page.getByText('No backups yet', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'What was done here' })).toBeVisible();
});

test('branches, tags and saved work use the same delete action', async ({ page, world, ui }) => {
  const repo = world.repo('branches');
  repo.write('file.txt', 'one');
  repo.commit('first');
  repo.git('branch', 'extra');
  repo.git('tag', 'v1.0');
  repo.write('file.txt', 'changed');
  await page.setViewportSize({ width: 1700, height: 900 });
  await open(page, world, [repo]);
  await page.getByRole('tab', { name: 'Branches and backups' }).click();
  const button = (name: string) => page.getByRole('button', { name, exact: true });
  if (ui === 'glass') {
    await page.getByRole('list', { name: 'On this computer' }).getByRole('button', { name: /extra/ }).click();
  }
  expect(await colourOf(button(ui === 'classic' ? 'Delete extra' : 'Delete branch'))).toBe('red');
  if (ui === 'glass') await button('Tags').click();
  expect(await colourOf(button('Delete v1.0'))).toBe('red');
  if (ui === 'classic') {
    const panels = page.locator('.branch-page > .panel');
    const widths = await panels.evaluateAll((all) => all.map((one) => one.clientWidth));
    expect(widths[2]).toBeGreaterThan(widths[0]!);
    expect(widths[3]).toBe(widths[2]);
    expect(await panels.nth(1).locator('time').evaluate((time) => getComputedStyle(time).whiteSpace)).toBe('nowrap');
  } else {
    await button('Put aside').click();
  }
  await page.getByLabel('Note (optional)').fill('saved work');
  await page.locator('form').getByRole('button', { name: 'Put aside', exact: true }).click();
  await agree(page, 'Put aside');
  await expect.poll(() => colourOf(button('Delete'))).toBe('red');
});
