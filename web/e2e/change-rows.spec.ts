import { colourOf, settled } from './checks';
import { agree, expect, open, test } from './world';

test('short paths share a row, and discard stands out only on the active file', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  for (const file of ['a.ts', 'src/b.ts']) repo.write(file, 'const price = 1;\n');
  repo.commit('feat: initial prices');
  for (const file of ['a.ts', 'src/b.ts']) repo.write(file, 'const price = 2;\n');
  await page.setViewportSize({ width: 860, height: 720 });
  await open(page, world, [repo]);
  const list = page.getByRole('list', { name: 'Not staged' });
  const button = list.locator('[data-row="src/b.ts"]');
  const first = list.getByRole('button', { name: 'Discard changes in a.ts' });
  const second = list.getByRole('button', { name: 'Discard changes in src/b.ts' });
  await expect(button).toBeVisible();
  await settled(page);
  const name = (await button.getByText('b.ts', { exact: true }).boundingBox())!;
  const folder = (await button.getByText('src/', { exact: true }).boundingBox())!;
  expect(folder.x).toBeGreaterThan(name.x + name.width);
  expect(folder.y).toBeLessThan(name.y + name.height);
  if (ui === 'glass') {
    expect(await button.evaluate((row) => {
      const arrow = getComputedStyle(row, '::after');
      return getComputedStyle(row).display === 'flex' && arrow.content !== 'none' && arrow.flexShrink === '0';
    })).toBe(true);
  }
  await expect(list.locator('[data-row="a.ts"]')).toHaveAttribute('aria-current', 'true');
  await expect(button).not.toHaveAttribute('aria-current', 'true');
  await expect.poll(() => colourOf(first)).toBe('red');
  await expect.poll(() => colourOf(second)).toBe('grey');
  await second.hover();
  await expect.poll(() => colourOf(second)).toBe('red');
  await second.focus();
  await page.mouse.move(0, 0);
  await expect.poll(() => colourOf(second)).toBe('red');
  await second.click();
  const question = page.getByRole('dialog');
  await expect(question.locator('.diff .code-keyword').filter({ hasText: 'const' })).toHaveCount(2);
  expect(await colourOf(question.getByRole('button', { name: 'Discard changes', exact: true }))).toBe('red');
  await agree(page, 'Cancel');
  expect(repo.read('src/b.ts')).toBe('const price = 2;\n');
});
