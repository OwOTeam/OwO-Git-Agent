import { check, settled, movedMeanwhile } from './checks';
import { expect, open, test } from './world';

const OLD = 'export const one = 1;\n// the end\n';
const NEW = 'export const one = 2;\nexport const two = "zwei";\n// the end\n';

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
