import { check } from './checks';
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
  await result.fill('export const one = "both";\n');
  await expect(page.locator('.code-field .code-string')).toHaveText('"both"');
  // The colours lie exactly below the letters that are typed.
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
