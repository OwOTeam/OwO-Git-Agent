import { check, settled, movedMeanwhile } from './checks';
import { expect, open, openView, test } from './world';

const OLD = 'export const one = 1;\n// the end\n';
const NEW = 'export const one = 2;\nexport const two = "zwei";\n// the end\n';

test('compares two older commits in either direction without including HEAD', async ({ page, world, ui }) => {
  const repo = world.repo('versions');
  repo.write('app.ts', OLD);
  repo.commit('old prices');
  const from = repo.git('rev-parse', 'HEAD').slice(0, 8);
  repo.write('app.ts', NEW);
  repo.commit('new prices');
  const to = repo.git('rev-parse', 'HEAD').slice(0, 8);
  repo.write('later.txt', 'later\n');
  repo.commit('unrelated work');
  await open(page, world, [repo]);
  await openView(page, 'History');
  const list = page.getByRole('list', { name: 'History' });
  const row = (title: string) => list.getByRole('listitem').filter({ hasText: title });
  await expect(row('old prices')).toContainText(from);
  await expect(row('new prices')).toContainText(to);
  await row('old prices').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Set as comparison start' }).click();
  await row('new prices').click({ button: 'right' });
  await page.getByRole('menuitem', { name: `Compare with ${from}` }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText(`${from} → ${to}`);
  await expect(dialog.locator('.diff')).toContainText('+export const two');
  await expect(dialog).not.toContainText('later.txt');
  await check(page, `${ui}-history-compare`);
  await dialog.getByRole('button', { name: 'Swap sides' }).click();
  await expect(dialog).toContainText(`${to} → ${from}`);
  await expect(dialog.locator('.diff')).toContainText('-export const two');
  await expect(dialog).not.toContainText('later.txt');
});

test('file history, the title and the pinned authors all refer to the chosen version', async ({ page, world, ui }) => {
  const repo = world.repo('authors');
  repo.write('app.ts', OLD.repeat(80));
  repo.commit('original lines');
  const old = repo.git('rev-parse', 'HEAD').slice(0, 8);
  repo.write('app.ts', NEW);
  repo.commit('later lines');
  const latest = repo.git('rev-parse', 'HEAD').slice(0, 8);
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByRole('list', { name: 'History' }).getByRole('button', { name: /original lines/ }).click();
  await expect(page.locator('.commit-head')).toContainText('original lines');
  const files = page.getByRole('list', { name: 'Files in this commit' });
  await files.getByRole('listitem').first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: /Who wrote each line/ }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toHaveAccessibleName(`app.ts @ ${old}`);
  const lines = dialog.getByRole('region', { name: /Who wrote each line/ });
  await expect(lines).toContainText('original lines');
  await settled(page);
  await lines.evaluate((area) => { area.scrollTop = 650; });
  await expect(lines.locator('.origins-table__subject').first()).toBeInViewport();
  await expect(lines.getByText(old, { exact: true }).first()).toBeInViewport();
  await check(page, `${ui}-authors-scrolled`);
  await dialog.getByRole('button', { name: 'History of this file' }).click();
  await expect(dialog.locator('.file-revisions [aria-current]')).toContainText(old);
  await dialog.getByRole('button', { name: /later lines/ }).click();
  await expect(dialog).toHaveAccessibleName(`app.ts @ ${latest}`);
  await dialog.getByRole('button', { name: /Who wrote each line/ }).click();
  await expect(lines).toContainText('zwei');
  await expect(dialog).toHaveAccessibleName(`app.ts @ ${latest}`);
});

test('tidying an empty history explains that there is nothing to tidy', async ({ page, world }) => {
  const repo = world.repo('published');
  repo.write('app.ts', OLD);
  repo.commit('already on the remote');
  repo.git('update-ref', 'refs/remotes/origin/main', 'HEAD');
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByRole('button', { name: 'Tidy up commits that were not pushed' }).click();
  await expect(page.getByRole('dialog')).toContainText('No commits to tidy up.');
});

test('differences and the lines of a file have the colours of their language', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('app.ts', OLD);
  repo.commit('first');
  repo.write('app.ts', NEW);
  await open(page, world, [repo]);
  const diff = page.locator('.diff');
  const words = diff.locator('.code-keyword', { hasText: 'export' });
  // The old version of the first line, and both lines of the new one.
  await expect(words).toHaveCount(3);
  await expect(diff.locator('.code-string')).toHaveText('"zwei"');
  await expect(diff.locator('.code-comment')).toHaveText('// the end');
  const colour = (selector: string) =>
    diff
      .locator(selector)
      .first()
      .evaluate((word) => getComputedStyle(word).color);
  expect(await colour('.code-keyword')).not.toBe(await colour('.code-string'));
  await check(page, `${ui}-code-diff`);

  const file = page.getByRole('button', { name: /app\.ts/ }).first();
  await file.click({ button: 'right' });
  await page.getByRole('menuitem', { name: /Who wrote each line/ }).click();
  await expect(page.locator('.origins-table .code-keyword').first()).toHaveText('export');
  await check(page, `${ui}-code-lines`);
});

test('an endless line stays plain, and the page says so', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('packed.js', 'let a;\n');
  repo.commit('first');
  repo.write('packed.js', `let a = [${'1,'.repeat(30_000)}];\n`);
  await open(page, world, [repo]);
  const diff = page.locator('.diff');
  await expect(diff).toContainText('Too long for colours');
  await expect(diff).toContainText('let a = [1,1,1');
  await expect(diff.locator('[class^="code-key"]')).toHaveCount(0);
});

test('both sides of a conflict and the result have colours', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('app.ts', 'export const one = 1;\n');
  repo.commit('first');
  repo.git('checkout', '-qb', 'topic');
  repo.write('app.ts', 'export const one = "topic";\n');
  repo.commit('on topic');
  repo.git('checkout', '-q', 'main');
  repo.write('app.ts', 'export const one = "main";\n');
  repo.commit('on main');
  try {
    repo.git('merge', '-q', 'topic');
  } catch {
    // This is the conflict.
  }
  await open(page, world, [repo]);
  await expect(page.locator('.version .code-keyword')).toHaveText(['export', 'const', 'export', 'const']);
  const result = page.getByLabel('Result');
  const hand = 'export const one = "both";\n';
  const choose = (name: string) => page.getByRole('button', { name, exact: true }).click();
  await choose('A, then B');
  await result.fill(hand);
  for (const name of ['Use A', 'Use B', 'A, then B']) {
    await choose(name);
    await expect(result).not.toHaveValue(hand);
    await result.press('ControlOrMeta+z');
    await expect(result).toHaveValue(hand);
  }
  await result.press('ControlOrMeta+Shift+z');
  await expect(result).toHaveValue('export const one = "main";\nexport const one = "topic";\n');
  await result.press('ControlOrMeta+z');
  await expect(result).toHaveValue(hand);
  await expect(page.locator('.code-field .code-string')).toHaveText('"both"');
  // The colours lie exactly below the letters that are typed.
  await settled(page);
  const box = (name: string) =>
    page.locator(`.code-field ${name}`).evaluate((part) => part.getBoundingClientRect().toJSON());
  const [field, colours] = [await box('textarea'), await box('pre')];
  expect(field.x).toBeCloseTo(colours.x, 0);
  expect(field.y).toBeCloseTo(colours.y, 0);
  const style = (name: string) =>
    page.locator(`.code-field ${name}`).evaluate((part) => {
      const { font, padding, tabSize, letterSpacing } = getComputedStyle(part);
      return { font, padding, tabSize, letterSpacing };
    });
  expect(await style('textarea')).toEqual(await style('pre'));
  await check(page, `${ui}-code-conflict`);
});

test('looking again at a long file changes nothing on the screen', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  // One is too long for colours, the other only long enough to be coloured in the background.
  repo.write('huge.js', `const text = '${'x'.repeat(60_000)}';\n`);
  repo.write('long.js', 'const value = 1; // a line with colours\n'.repeat(1500));
  await open(page, world, [repo]);
  const diff = page.getByRole('region', { name: /^Changes in/ });
  await page.getByRole('button', { name: 'huge.js' }).first().click();
  await expect(diff).toContainText('Too long for colours');
  expect(await movedMeanwhile(page, diff, '/diff?')).toBe(0);

  await page.getByRole('button', { name: 'long.js' }).first().click();
  await expect(diff.locator('.code-keyword').first()).toBeVisible();
  expect(await movedMeanwhile(page, diff, '/diff?')).toBe(0);

  // A real change is still shown.
  repo.write('huge.js', `const text = '${'y'.repeat(60_000)}';\n`);
  await page.getByRole('button', { name: 'huge.js' }).first().click();
  await expect(diff).toContainText('yyyy');
});
