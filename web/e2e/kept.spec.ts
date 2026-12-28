import { check } from './checks';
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

  await page.getByRole('button', { name: 'Write with AI' }).click();
  await expect(message).toHaveValue('feat: add a');
  await message.fill('my final words');
  await expect(page.getByRole('button', { name: 'Undo', exact: true })).toBeHidden();
  const review = page.getByRole('button', { name: 'View original' });
  await review.click();
  const dialog = page.getByRole('dialog').last();
  await expect(dialog).toContainText('my own words');
  await expect(dialog).toContainText('my final words');
  await agree(page, 'Cancel');
  await expect(message).toHaveValue('my final words');
  await review.click();
  await agree(page, 'Replace current message');
  await expect(message).toHaveValue('my own words');

  // An answer that does not come leaves everything as it was.
  await call(page, 'PUT', '/providers/custom', { base_url: 'http://127.0.0.1:9', model: 'large', key: null });
  await page.getByRole('button', { name: 'Write with AI' }).click();
  await expect(page.locator('[role=alert]').first()).toBeVisible();
  await expect(message).toHaveValue('my own words');
});

test('a message goes on being written while another project is open, and can be stopped', async ({ page, world, model }, info) => {
  const ui = info.project.name;
  const shop = world.repo('shop');
  shop.write('a.txt', '1\n');
  shop.write('b.txt', '1\n');
  shop.git('add', 'a.txt');
  const other = world.repo('other');
  other.write('c.txt', '1\n');
  other.commit('feat: start');
  await open(page, world, [shop, other]);
  await page.getByRole('button', { name: /^shop/ }).first().click();
  await useModel(page, model);
  const message = page.getByLabel('Commit message');
  const write = page.getByRole('button', { name: 'Write with AI' });
  const stop = page.getByRole('button', { name: 'Stop writing' });
  const commit = page.getByRole('button', { name: 'Commit 1 file' });
  await message.fill('my own words');
  await expect(commit).toBeEnabled();

  // A double click starts it, and does not stop it again.
  model.reply = 'feat: add the first file';
  let release = model.hold();
  await write.dblclick();
  await expect(message).toHaveValue('feat: add th');
  await expect(message).not.toBeEditable();
  // It describes what is staged, so that stays as it is.
  await expect(commit).toBeDisabled();
  await expect(commit).toHaveAttribute('title', 'The AI is writing the message. Wait for it, or stop it.');
  for (const name of ['Unstage all', 'Stage all', 'Unstage a.txt', 'Stage b.txt']) {
    await expect(page.getByRole('button', { name, exact: true }), name).toBeDisabled();
  }
  await message.press('ControlOrMeta+Enter');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await check(page, `${ui}-commit-writing`);

  // Another view, another project, and back: it is still at it.
  await openView(page, 'History');
  await openView(page, 'Changes');
  await expect(message).toHaveValue('feat: add th');
  await page.getByRole('button', { name: /^other/ }).first().click();
  await expect(message).toHaveCount(0);
  await page.getByRole('button', { name: /^shop/ }).first().click();
  await expect(message).toHaveValue('feat: add th');
  await stop.click();
  await expect(message).toHaveValue('my own words');
  await expect(message).toBeEditable();
  await expect(commit).toBeEnabled();
  // Nothing goes on where it would cost something.
  await expect.poll(() => model.left).toBe(1);
  release();

  // It ends while nobody looks: it says so, and the message is there.
  release = model.hold();
  await write.click();
  await expect(message).toHaveValue('feat: add th');
  await page.getByRole('button', { name: /^other/ }).first().click();
  await expect(message).toHaveCount(0);
  release();
  await expect(page.getByText('The commit message for shop is ready')).toBeVisible();
  await page.getByRole('button', { name: /^shop/ }).first().click();
  await expect(message).toHaveValue('feat: add the first file');
  await expect(commit).toBeEnabled();
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(message).toHaveValue('my own words');
  await write.click();
  await expect(message).toHaveValue('feat: add the first file');
  await message.fill('my final words');
  await expect(page.getByRole('button', { name: 'View original' })).toBeVisible();
  await commit.click();
  await expect(page.getByText('Committed', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'View original' })).toHaveCount(0);
  expect(shop.git('log', '--oneline', '--all')).not.toContain('first file');
});

test('a new draft survives while an earlier question is answered in another project', async ({ page, world, model }) => {
  const shop = world.repo('shop');
  shop.write('a.txt', '1\n');
  const other = world.repo('other');
  other.write('c.txt', '1\n');
  await open(page, world, [shop, other]);
  await page.getByRole('button', { name: /^shop/ }).first().click();
  await useModel(page, model);
  const release = model.hold();
  model.reply = 'There is one new file.';
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await page.getByLabel('Your question').fill('What is new?');
  await page.keyboard.press('Enter');
  await expect(page.getByText('There is one')).toBeVisible();
  await page.getByLabel('Your question').fill('What next?');
  await page.getByRole('button', { name: /^other/ }).first().click();
  await expect(page.getByLabel('Your question')).toHaveCount(0);
  release();
  await expect(page.getByText('The answer for shop is ready')).toBeVisible();
  await page.getByRole('button', { name: /^shop/ }).first().click();
  if (!(await page.getByLabel('Your question').isVisible())) await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(page.getByText('There is one new file.')).toBeVisible();
  await expect(page.getByLabel('Your question')).toHaveValue('What next?');
  expect(model.left).toBe(0);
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
