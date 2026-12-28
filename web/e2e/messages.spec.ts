import { check, colourOf, inItsPlace, settled } from './checks';
import { drop } from './drop';
import { onPhone } from './phones';
import { codexTalk } from './talks';
import { agree, diverged, expect, open, openView, plan, test } from './world';

const SHOTS = process.env.SCREENSHOTS;

for (const scheme of ['light', 'dark'] as const) {
  test(`a message has the colour of what it says: ${scheme}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1360, height: 860 });
    const repo = diverged(world);
    repo.write('new.txt', 'x\n');
    await open(page, world, [repo]);
    /** The glass interface colours the picture, and only a failure as a whole. */
    const colour = async (words: string | RegExp, name: string) => {
      const message = page.locator('.toast, .notice').filter({ hasText: words });
      await expect(message).toBeVisible();
      await settled(page);
      // A good message is gone after a few seconds, before everything is checked.
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/${ui}-message-${name}-${scheme}.png` });
      const glyph = message.locator('.glyph');
      return colourOf((await glyph.count()) && (await message.getAttribute('role')) !== 'alert' ? glyph : message);
    };

    await openView(page, 'History');
    await page.getByRole('list', { name: 'History' }).getByRole('button', { name: /greet from topic/ }).first().click();
    await page.getByRole('button', { name: 'Copy commit ID' }).click();
    expect(await colour('Copied', 'good')).toBe('green');
    await expect(page.getByText('Copied', { exact: true })).toBeHidden();

    // Nothing was done, so it is neither good nor bad.
    await openView(page, 'Branches and backups');
    await page.getByRole('textbox', { name: /^Name of a new branch/ }).fill('feat/x');
    const create = page.getByRole('button', { name: 'Create', exact: true });
    await page.route('**/forecast', (route) => route.fulfill({ json: { nothing: true } }));
    await create.click();
    expect(await colour(/nothing/i, 'plain')).toBe('grey');
    await expect(page.locator('.toast, .notice')).toHaveCount(0);
    await page.unroute('**/forecast');

    await page.route('**/forecast', (route) =>
      route.fulfill({ status: 500, json: { code: 'io_failed', message: 'no', details: [{ text: 'fatal: no space left' }] } }),
    );
    await create.click();
    const failed = page.locator('.toast, .notice').filter({ has: page.locator('.raw') });
    await expect(failed).toHaveAttribute('role', 'alert');
    await expect(failed).toContainText('shop · New branch');
    await failed.getByRole('button', { name: 'Try again' }).click();
    await expect(failed).toContainText('shop · New branch');
    await settled(page);
    expect(await colourOf(failed)).toBe('red');
    await check(page, `${ui}-message-bad-${scheme}`);
    await failed.getByRole('button', { name: 'Dismiss' }).click();
    await page.unroute('**/forecast');

    // The merge stops, and somebody has to decide.
    const area = await plan(page, ui, 'main', 'topic');
    await area.getByRole('button', { name: 'Merge' }).click();
    await expect(page.getByRole('tab', { name: 'Conflicts' })).toHaveAttribute('aria-selected', 'true');
    expect(await colour(/conflict/i, 'attention')).toBe('orange');
  });
}

test('a message is in its place next to a conflict', async ({ page, world, ui }) => {
  const repo = diverged(world);
  await open(page, world, [repo]);
  const area = await plan(page, ui, 'main', 'topic');
  await area.getByRole('button', { name: 'Merge' }).click();
  await page.getByRole('button', { name: /greeting.txt/ }).first().click();
  await expect(page.getByRole('button', { name: 'Save and mark as resolved' })).toBeVisible();
  await inItsPlace(page, /conflict/i);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${ui}-message-conflict.png` });
});

test('a message is in its place in the wiki', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('wiki/Home.md', 'one\n');
  repo.commit('first');
  await open(page, world, [repo]);
  await openView(page, 'Wiki');
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.locator('.cm-content').click();
  await page.keyboard.type('two ');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  // These come after the message, in the place of the editor.
  await expect(page.getByRole('button', { name: 'Rename' })).toBeVisible();
  await inItsPlace(page, /saved/i);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${ui}-message-wiki.png` });
});

test('a message stays in place but waits behind a window', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  repo.write('.git/index.lock', '');
  repo.write('a.txt', '2\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Stage all' }).click();
  const place = await inItsPlace(page, /./);
  await openView(page, 'History');
  expect(await inItsPlace(page, /code · Stage/)).toBe(place);
  await page.waitForTimeout(1100); // Already visible for more than a second when settings opens.
  await page.getByRole('button', { name: 'Settings' }).first().click();
  for (const tab of ['General', 'About']) {
    await page.getByRole('tab', { name: tab }).click();
    await expect(page.locator('.toast, .notice')).toHaveCount(0);
    await check(page, `${ui}-message-settings-${tab}`);
  }
  await page.getByRole('dialog').getByRole('button', { name: 'Close' }).first().click();
  expect(await inItsPlace(page, /./)).toBe(place);
  for (const size of [{ width: 390, height: 1040 }, { width: 320, height: 640 }]) {
    await onPhone(page, size, async () => {
      await inItsPlace(page, /./);
      await check(page, `${ui}-message-${size.width}`);
    });
  }
});

test('previous errors cannot intercept the buttons of a new question', async ({ page, world }) => {
  await page.setViewportSize({ width: 860, height: 720 });
  const repo = world.repo('shop');
  repo.write('a.txt', 'old\n');
  repo.commit('first');
  repo.write('a.txt', 'new\n');
  await open(page, world, [repo]);
  const messages = page.locator('.on-top [role=alert]');
  for (const [at, code] of ['git_locked', 'io_failed'].entries()) {
    await page.route('**/stage', (route) => route.fulfill({ status: 500, json: { code } }), { times: 1 });
    await page.getByRole('button', { name: 'Stage all' }).press('Enter');
    await expect(messages).toHaveCount(at + 1);
  }
  await page.waitForTimeout(1100); // Both errors now belong to the previous view.
  await page.getByRole('button', { name: 'Discard changes in a.txt' }).press('Enter');
  const question = page.getByRole('dialog');
  await expect(question).toBeVisible();
  await expect(messages).toHaveCount(0);
  await question.getByRole('button', { name: 'Discard changes' }).click({ trial: true });
  await question.getByRole('button', { name: 'Cancel' }).click();
  await expect(messages).toHaveCount(2);
  expect(repo.read('a.txt')).toBe('new\n');
});

test('turning a switch back replaces its previous message inside settings', async ({ page, world }) => {
  await page.setViewportSize({ width: 860, height: 720 });
  const repo = world.repo('shop');
  codexTalk(world, repo, 'a', { request: 'Read the file', reply: 'Read it.' });
  await open(page, world, [repo]);
  await page.keyboard.press('Control+,');
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true });
  await settings.getByRole('tab', { name: 'Board' }).click();
  const box = settings.getByRole('switch', { name: /Codex/ });
  await box.click();
  await page.getByRole('button', { name: 'Stop reading and clear totals' }).click();
  const message = page.locator('.on-top [role=status]');
  await expect(message).toContainText('Conversations with Codex are no longer read');
  await box.click();
  await expect(message).toContainText('Conversations with Codex may be read now');
  await inItsPlace(page, 'Conversations with Codex may be read now');
  await expect(message).toHaveCount(0, { timeout: 3_500 });
});

test('a failed settings save keeps the old conversation choice without claiming success', async ({ page, world }) => {
  const repo = world.repo('shop');
  codexTalk(world, repo, 'a', { request: 'Read the file', reply: 'Read it.' });
  await open(page, world, [repo]);
  await page.keyboard.press('Control+,');
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true });
  await settings.getByRole('tab', { name: 'Board' }).click();
  const box = settings.getByRole('switch', { name: /Codex/ });
  await expect(box).toBeChecked();
  await page.route('**/settings', (route) =>
    route.request().method() === 'PUT' ? route.fulfill({ status: 500, json: { code: 'io_failed' } }) : route.continue(),
  );
  await box.click();
  await page.getByRole('button', { name: 'Stop reading and clear totals' }).click();
  await expect(page.locator('.on-top [role=alert]')).toContainText('A file could not be read or written');
  await expect(box).toBeChecked();
  await expect(page.locator('.on-top [role=status]')).toHaveCount(0);
});

test('a new message comes below the others, and none of them moves', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  repo.write('.git/index.lock', '');
  repo.write('a.txt', '2\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Stage all' }).click();
  const messages = page.locator('.toast, .notice').filter({ visible: true });
  const failure = messages.filter({ hasText: /Another Git program/ });
  const copied = messages.filter({ hasText: 'Copied' });
  const place = await inItsPlace(page, /Another Git program/);
  await openView(page, 'History');
  await page.getByRole('list', { name: 'History' }).getByRole('button', { name: /init/ }).first().click();
  const copy = page.getByRole('button', { name: 'Copy commit ID' });
  await copy.click();
  await expect(messages.last()).toContainText('Copied');
  expect(await inItsPlace(page, /Another Git program/)).toBe(place);
  // A failure has to be read. What went well goes away by itself.
  await expect(copied).toHaveCount(0);
  expect(await inItsPlace(page, /Another Git program/)).toBe(place);

  // Whatever is above it goes: somebody may be about to press a button of this one.
  await copy.click();
  await settled(page);
  const before = await copied.boundingBox();
  await failure.getByRole('button', { name: 'Dismiss' }).click();
  await expect(failure).toHaveCount(0);
  expect(await copied.boundingBox()).toEqual(before);
  await expect(messages).toHaveCount(0);
  // With nothing left, the next one is at the top again.
  await copy.click();
  expect(await inItsPlace(page, 'Copied')).toBe(place);
});

test('undo discard leaves the commit actions within reach', async ({ page, world }) => {
  await page.setViewportSize({ width: 860, height: 720 });
  const repo = world.repo('shop');
  repo.write('a.txt', 'old');
  repo.commit('feat: initial prices');
  repo.write('a.txt', 'new');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Discard changes in a.txt' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Discard changes' }).click();
  const undo = page.getByRole('button', { name: 'Undo discard' });
  await expect(undo).toBeVisible();
  await openView(page, 'History');
  await page.getByRole('list', { name: 'History' }).getByRole('button', { name: /initial prices/ }).first().click();
  await page.getByRole('button', { name: 'New branch here' }).click({ trial: true, timeout: 3000 });
  await expect(undo).toBeInViewport({ ratio: 1 });
  await undo.click();
  await agree(page, 'Restore');
  await expect.poll(() => repo.read('a.txt')).toBe('new');
});

test('a message waits while its details are read', async ({ page, world }) => {
  await open(page, world, [world.repo('both/first'), world.repo('both/second')]);
  await drop(page, `${world.projects}/both`);
  const message = page.locator('.toast, .notice').filter({ hasText: 'These 2 are on the list already' });
  await message.getByText('Details').click();
  await expect(message.getByText('first, second')).toBeVisible();
  await page.waitForTimeout(1100); // Keep the expanded message open past the initial grace period.
  // The message waits behind the window and stays expanded.
  await page.getByRole('button', { name: /^Settings/ }).first().click();
  await expect(message).toHaveCount(0);
  await page.waitForTimeout(5_000);
  await page.keyboard.press('Escape');
  await expect(message.getByText('first, second')).toBeVisible();
  await message.getByText('Details').click();
  await expect(message).toHaveCount(0);
});

for (const height of [860, 560, 440]) {
  test(`a window can be closed while a message is shown: ${height}px high`, async ({ page, world, ui }) => {
    const both = [world.repo('both/first'), world.repo('both/second')];
    await open(page, world, both);
    await page.getByRole('button', { name: /^Settings/ }).first().click();
    await page.getByRole('button', { name: 'Choose a folder', exact: true }).click();
    // Every window is as wide as the page here, so its button is below the place for messages.
    await page.setViewportSize({ width: 390, height });
    const window = page.getByRole('dialog').last();
    await window.getByLabel('Folder').fill(`${world.projects}/both`);
    await window.getByRole('button', { name: 'Check' }).click();
    await window.getByRole('button', { name: 'Add these 2 repositories' }).click();
    await inItsPlace(page, 'These 2 are on the list already');
    await check(page, `${ui}-message-window-${height}`);
    await window.getByRole('button', { name: 'Close' }).click();
  });
}
