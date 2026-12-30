import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { settled } from './checks';
import { permit, pickModel } from './taskBox';
import { call, expect, open, openView, test } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');

const question = (page: Page, what: string) => page.getByRole('alert').filter({ hasText: `Claude Code wants to: ${what}` });
const words = (page: Page) => page.getByRole('textbox', { name: 'What should be different?' });

/** All of it can be seen and pressed: nothing cuts it off, and nothing lies on it. */
async function isFree(button: Locator) {
  return button.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const say = document.querySelector('.task-say')!.getBoundingClientRect();
    const hits = [[box.left + box.width / 2, box.top + 3], [box.left + box.width / 2, box.bottom - 3]].every(([x, y]) => element.contains(document.elementFromPoint(x!, y!)));
    return hits && box.bottom <= say.top;
  });
}

/** What scrolls around the task, and how far. */
const scrolled = (page: Page, to?: number) =>
  page.locator('.task').evaluate((task, to) => {
    let area = task.parentElement!;
    while (!/auto|scroll/.test(getComputedStyle(area).overflowY)) area = area.parentElement!;
    if (to !== undefined) area.scrollTop = to;
    return area.scrollTop;
  }, to);

for (const width of [860, 1360]) {
  test(`a question of an agent is never behind the box for the next words: ${width}px`, async ({ page, world }) => {
    test.slow();
    world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    repo.commit('feat: start');
    for (const name of ['new', 'more', 'last']) repo.write(`${name}.txt`, 'x\n');
    await open(page, world, [repo]);
    const { projects } = await call(page, 'GET', '/projects');
    await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], ai_policy: 'allow', agent_policy: 'allow' });
    // Its message about what is left would lie on the question.
    await call(page, 'PUT', '/plans/claude', { watched: false, threshold: null });
    await page.setViewportSize({ width, height: 600 });
    await page.reload();
    await openView(page, 'Tasks');
    await page.getByRole('textbox', { name: 'What should be done?' }).fill("git add new.txt\ngit commit -m 'feat: new'\ngit add more.txt\ngit commit -m 'feat: more'");
    await pickModel(page, 'Claude Code');
    await permit(page, 'Ask me');
    await page.getByRole('button', { name: 'Start task', exact: true }).click();

    // It comes into sight by itself, one after the other.
    for (const what of ['Stage files', 'Commit']) {
      const asks = question(page, what);
      await expect(asks).toBeVisible();
      await expect(page.locator('.flip-ghost')).toHaveCount(0);
      await settled(page);
      for (const name of ['Go ahead', 'Don’t']) await expect.poll(() => isFree(asks.getByRole('button', { name })), `${what}: ${name}`).toBe(true);
      if (what === 'Stage files') await asks.getByRole('button', { name: 'Go ahead' }).click();
    }

    // The box grows with its words, and the question makes room.
    const asks = question(page, 'Commit');
    await words(page).fill('one\ntwo\nthree\nfour\nfive');
    await expect.poll(() => isFree(asks.getByRole('button', { name: 'Go ahead' }))).toBe(true);
    await words(page).fill('');

    // With the keyboard, every button in it stops above the box.
    await scrolled(page, 0);
    await page.locator('.task h2').first().click();
    const seen: string[] = [];
    for (let at = 0; at < 60 && !seen.includes('Don’t'); at++) {
      await page.keyboard.press('Tab');
      const now = asks.locator(':focus');
      if (!(await now.count())) continue;
      seen.push((await now.textContent())!.trim());
      await expect.poll(() => isFree(now), `Tab to ${seen.at(-1)}`).toBe(true);
    }
    expect(seen).toEqual(expect.arrayContaining(['Go ahead', 'Don’t']));
    // The preview above it plays and gets higher. That does not push it back behind the box.
    await asks.locator(':focus').evaluate((button) => {
      const higher = document.createElement('div');
      higher.style.height = '60px';
      button.parentElement!.before(higher);
    });
    await settled(page);
    await expect.poll(() => isFree(asks.locator(':focus')), 'after the preview got higher').toBe(true);

    // Whoever reads further up stays there.
    await scrolled(page, 0);
    // Also if a button further down still has the focus, and something gets higher.
    await asks.evaluate((question) => {
      const higher = document.createElement('div');
      higher.style.height = '40px';
      question.before(higher);
    });
    await settled(page);
    expect(await scrolled(page), 'with the focus further down').toBeLessThan(5);
    await asks.getByRole('button', { name: 'Go ahead' }).dispatchEvent('click');
    await expect(question(page, 'Stage files')).toBeVisible();
    await settled(page);
    expect(await scrolled(page)).toBeLessThan(5);
  });
}
