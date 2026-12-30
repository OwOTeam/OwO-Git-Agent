import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { hosted, signedIn } from './hub';
import { test } from './outside';
import { expect, open, openTasks, openView, useModel } from './world';

/** Every page of a project, and something on it that has to stay in sight. */
const PAGES: Record<string, { go: (page: Page) => Promise<unknown>; stays?: RegExp }> = {
  changes: { go: (page) => openView(page, 'Changes') },
  history: { go: (page) => openView(page, 'History') },
  contributors: {
    go: async (page) => {
      await openView(page, 'History');
      await page.getByRole('button', { name: 'Contributors' }).click();
    },
    stays: /Contributors/,
  },
  branches: { go: (page) => openView(page, 'Branches and backups') },
  tasks: { go: (page) => openTasks(page) },
  board: { go: (page) => openView(page, 'Board') },
  wiki: { go: (page) => openView(page, 'Wiki') },
  'github-home': { go: (page) => openView(page, 'GitHub'), stays: /Words about the shop/ },
  'github-ci': {
    go: async (page) => {
      await openView(page, 'GitHub');
      await page.getByRole('group', { name: 'Parts of GitHub' }).getByRole('button', { name: 'CI' }).click();
    },
  },
  file: {
    go: async (page) => {
      await page.getByRole('treeitem', { name: 'menu.txt' }).click();
      await expect(page.getByRole('heading', { name: 'menu.txt' })).toBeVisible();
    },
    stays: /menu\.txt/,
  },
};

test('a conversation opens on every page, and the page stays beside it', async ({ page, world, model, ui, outside }) => {
  test.slow();
  outside.hub.readme = '# Our Shop\n\nWords about the shop.\n';
  signedIn(world);
  const bare = hosted(world, 'shop');
  const repo = world.repo('shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  repo.git('push', '-q', bare.path, 'main');
  await page.setViewportSize({ width: 1360, height: 860 });
  await open(page, world, [repo]);
  await useModel(page, model);
  const ask = page.getByRole('button', { name: 'Ask AI' });
  const question = page.getByLabel('Your question');
  for (const [name, { go, stays }] of Object.entries(PAGES)) {
    await test.step(name, async () => {
      await go(page);
      if ((await ask.getAttribute('aria-pressed')) === 'false') await ask.click();
      await expect(question).toBeInViewport();
      await settled(page);
      // The page has more than half of the width, and it is not empty.
      const main = page.locator(ui === 'glass' ? '.right' : '#main-content');
      expect((await main.boundingBox())!.width).toBeGreaterThan(500);
      await expect(main).not.toBeEmpty();
      if (stays) await expect(main.getByText(stays).first()).toBeInViewport();
      await check(page, `${ui}-ask-on-${name}`);
      await ask.click();
      await expect(question).toHaveCount(0);
    });
  }
});

test('an open file keeps what was typed when a conversation opens', async ({ page, world, model }) => {
  const repo = world.repo('shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  await open(page, world, [repo]);
  await useModel(page, model);
  await page.getByRole('treeitem', { name: 'menu.txt' }).click();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  const editor = page.locator('.code-editor').getByRole('textbox');
  await editor.click();
  await page.keyboard.press('Control+End');
  await page.keyboard.type('two');
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(page.getByLabel('Your question')).toBeInViewport();
  await expect(editor).toContainText('two');
  await editor.click();
  await page.keyboard.press('Control+z');
  await expect(editor).not.toContainText('two');
});
