import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { expect, open, test, useModel } from './world';

// The same for the glass interface is in `glass.spec.ts`.
test.skip(({ ui }) => ui !== 'classic', 'Only the classic interface has these');

/** Goes through everything the Tab key reaches, and says what of it lies in `area`. */
async function reached(page: Page, area: string) {
  const found: string[] = [];
  for (let step = 0; step < 40; step++) {
    await page.keyboard.press('Tab');
    const inside = await page.evaluate((area) => {
      const at = document.activeElement;
      return at?.closest(area) ? at.outerHTML.slice(0, 100) : null;
    }, area);
    if (inside) found.push(inside);
  }
  return found;
}

for (const width of [320, 390, 800]) {
  test(`the project list lies over the page: ${width}px`, async ({ page, world }) => {
    await page.setViewportSize({ width, height: 844 });
    await page.emulateMedia({ colorScheme: width === 390 ? 'dark' : 'light' });
    const repos = ['one', 'two'].map((name) => world.repo(name));
    for (const repo of repos) repo.write('a.txt', '1\n');
    await open(page, world, repos);
    const list = page.getByRole('navigation', { name: 'Projects' });
    const show = page.getByRole('button', { name: 'Show projects' });
    await expect(list).toBeHidden();
    await show.click();
    await expect(list).toBeFocused();
    await check(page, `classic-cover-list-${width}`);
    expect(await reached(page, '.project, .skip-link')).toEqual([]);

    // The first Escape empties the search, the second one closes the list.
    for (const name of ['Find a project', 'Find a file']) {
      const search = list.getByRole('searchbox', { name });
      await search.fill('a.');
      await search.press('Escape');
      await expect(search).toHaveValue('');
      await expect(list).toBeVisible();
    }
    await page.keyboard.press('Escape');
    await expect(list).toBeHidden();
    await expect(show).toBeFocused();

    // Choosing a project closes it, too. The button is then a new one.
    await show.click();
    await list.getByRole('button', { name: /^two/ }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'two' })).toBeVisible();
    await expect(list).toBeHidden();
    await expect(show).toBeFocused();
    expect(await reached(page, '.project')).not.toEqual([]);
  });
}

test('the project list stays usable when the window gets wider', async ({ page, world }) => {
  await page.setViewportSize({ width: 800, height: 844 });
  await open(page, world, [world.repo('one')]);
  await page.getByRole('button', { name: 'Show projects' }).click();
  await expect(page.locator('.project')).toHaveJSProperty('inert', true);
  await page.setViewportSize({ width: 1360, height: 844 });
  await expect(page.getByRole('navigation', { name: 'Projects' })).toBeVisible();
  await expect(page.locator('.project')).toHaveJSProperty('inert', false);
});

for (const width of [320, 390, 1000]) {
  test(`the assistant lies over the page: ${width}px`, async ({ page, world, model }) => {
    await page.setViewportSize({ width, height: 844 });
    await page.emulateMedia({ colorScheme: width === 390 ? 'dark' : 'light' });
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    await open(page, world, [repo]);
    await useModel(page, model);
    const ask = page.getByRole('button', { name: 'Ask AI' });
    const panel = page.locator('.assistant');
    await ask.click();
    await expect(page.getByLabel('Your question')).toBeFocused();
    await check(page, `classic-cover-ask-${width}`);
    if (width < 650) {
      expect((await panel.boundingBox())!.width).toBe(width);
      expect(await reached(page, '.project__main')).toEqual([]);
      await page.getByLabel('Your question').focus();
    }
    // Escape in a question on top is not meant for the assistant.
    await page.keyboard.press('Control+,');
    await expect(page.getByRole('dialog')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toBeHidden();
    await expect(panel).toBeVisible();
    await expect(page.getByLabel('Your question')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(panel).toBeHidden();
    await expect(ask).toBeFocused();
  });
}

test('beside the page, the assistant leaves the rest in use', async ({ page, world, model }) => {
  await page.setViewportSize({ width: 1000, height: 844 });
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  await open(page, world, [repo]);
  await useModel(page, model);
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await settled(page);
  const history = page.getByRole('tab', { name: 'History' });
  await history.click();
  await expect(history).toHaveAttribute('aria-selected', 'true');
  // Escape there is not meant for the assistant.
  await page.keyboard.press('Escape');
  await expect(page.locator('.assistant')).toBeVisible();
});
