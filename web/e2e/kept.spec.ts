import { agree, call, diverged, expect, open, openView, sync, test, useModel } from './world';

/** What was typed or decided is not lost, and no view shows an old state. */

test('decisions about a conflict stay while another file is open', async ({ page, world }) => {
  const repo = diverged(world);
  repo.write('second.txt', 'title\nfrom topic\nend\n');
  repo.commit('feat: second from topic');
  repo.git('switch', '-q', 'main');
  repo.write('second.txt', 'title\nfrom main\nend\n');
  repo.commit('feat: second from main');
  repo.git('switch', '-q', 'topic');
  try {
    repo.git('merge', 'main');
  } catch {
    // Conflicts are the point.
  }
  await open(page, world, [repo]);
  const block = page.getByRole('region', { name: 'Conflict 1 of 1' });
  const file = (name: string) => page.getByRole('button', { name: new RegExp(name) }).first();
  await file('greeting.txt').click();
  await expect(block.getByRole('figure').first()).toContainText('hello from topic');
  await block.getByRole('button', { name: 'A, then B' }).click();
  await block.getByLabel('Result').fill('hello from both\n');
  await file('second.txt').click();
  await expect(block.getByRole('figure').first()).not.toContainText('hello');
  await expect(block.getByLabel('Result')).toHaveValue('');
  await openView(page, 'History');
  await page.getByRole('tab', { name: 'Conflicts' }).click();
  await file('greeting.txt').click();
  await expect(block.getByLabel('Result')).toHaveValue('hello from both\n');
  await page.getByRole('button', { name: 'Save and mark as resolved' }).click();
  await expect.poll(() => repo.read('greeting.txt')).toBe('title\nhello from both\nend\n');
});

test('the AI gives back the message it replaced', async ({ page, world, model }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.git('add', '--all');
  await open(page, world, [repo]);
  await useModel(page, model);
  const message = page.getByLabel('Commit message');
  await message.fill('my own words');
  model.reply = 'feat: add a';
  await page.getByRole('button', { name: 'Write with AI' }).click();
  await expect(message).toHaveValue('feat: add a');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(message).toHaveValue('my own words');

  // An answer that does not come leaves everything as it was.
  await call(page, 'PUT', '/providers/custom', { base_url: 'http://127.0.0.1:9', model: 'large', key: null });
  await page.getByRole('button', { name: 'Write with AI' }).click();
  await expect(page.locator('[role=alert]').first()).toBeVisible();
  await expect(message).toHaveValue('my own words');
});

test('leaving a changed line asks first', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('sum.js', 'const a = 1;\n');
  repo.commit('feat: sum');
  repo.write('sum.js', 'const a = 2;\n');
  await open(page, world, [repo]);
  const field = page.getByLabel('Lines of the file');
  await page.getByRole('cell', { name: 'const a = 2;' }).dblclick();
  await page.keyboard.press('Escape');
  // Nothing was typed, so there is nothing to ask.
  await expect(field).toHaveCount(0);
  await page.getByRole('cell', { name: 'const a = 2;' }).dblclick();
  await page.keyboard.type('/* so */ ');
  // A key alone only leaves the field.
  await page.keyboard.press('Escape');
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeFocused();
  const cancel = page.locator('.editor').getByRole('button', { name: 'Cancel' });
  await cancel.click();
  const question = page.getByRole('dialog');
  await expect(question).toContainText('Throw away what you typed?');
  await question.getByRole('button', { name: 'Cancel' }).click();
  await expect(field).toHaveValue('/* so */ const a = 2;');
  await cancel.click();
  await question.getByRole('button', { name: 'Throw away' }).click();
  await expect(field).toHaveCount(0);
  expect(repo.read('sum.js')).toBe('const a = 2;\n');
});

test('the history follows what is fetched and pushed', async ({ page, world, ui }) => {
  const repo = world.repo('app');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  const remote = `${world.folder}/remote.git`;
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  repo.write('theirs.txt', '1\n');
  repo.commit('theirs from elsewhere');
  repo.git('push', '-q', 'origin', 'main');
  repo.git('update-ref', '-d', 'refs/remotes/origin/main');
  repo.git('reset', '-q', '--hard', 'HEAD~1');
  await open(page, world, [repo]);
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, fetch_minutes: 0 });
  await openView(page, 'History');
  const commits = page.getByText('theirs from elsewhere');
  await expect(page.getByText('init').first()).toBeVisible();
  await expect(commits).toHaveCount(0);
  await sync(page, ui, 'Fetch');
  await expect(commits.first()).toBeVisible();

  repo.git('switch', '-q', '-c', 'topic');
  repo.write('mine.txt', '1\n');
  repo.commit('mine');
  await expect(page.getByText('mine', { exact: true }).first()).toBeVisible();
  const published = page.getByText('origin/topic');
  await expect(published).toHaveCount(0);
  await sync(page, ui, 'Push');
  await agree(page, 'Push');
  await expect(page.getByText('Pushed')).toBeVisible();
  await expect(published.first()).toBeVisible();
});
