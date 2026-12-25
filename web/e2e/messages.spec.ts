import { check, colourOf, leavesButtonsFree, settled } from './checks';
import { diverged, expect, open, openView, plan, test } from './world';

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

test('a message covers no button of a conflict', async ({ page, world, ui }) => {
  const repo = diverged(world);
  await open(page, world, [repo]);
  const area = await plan(page, ui, 'main', 'topic');
  await area.getByRole('button', { name: 'Merge' }).click();
  await page.getByRole('button', { name: /greeting.txt/ }).first().click();
  await expect(page.getByRole('button', { name: 'Save and mark as resolved' })).toBeVisible();
  await leavesButtonsFree(page, /conflict/i);
});

test('a message covers no button of the wiki', async ({ page, world }) => {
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
  await leavesButtonsFree(page, /saved/i);
});

test('a message covers no button of a window or a narrow page', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  repo.write('.git/index.lock', '');
  repo.write('a.txt', '2\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Stage all' }).click();
  await leavesButtonsFree(page, /./);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  for (const tab of ['General', 'About']) {
    await page.getByRole('tab', { name: tab }).click();
    await leavesButtonsFree(page, /./);
  }
  await page.getByRole('dialog').getByRole('button', { name: 'Close' }).first().click();
  // Tall enough for a free place somewhere, also with the widest letters.
  await page.setViewportSize({ width: 390, height: 1040 });
  await leavesButtonsFree(page, /./);
});
