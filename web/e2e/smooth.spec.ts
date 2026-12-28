import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { between, faded, fading, film, firstOf, goOn, halfway, lastOf, named, slowDown, withoutMotion } from './frames';
import { call, expect, open, openView, test, type World } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');

const FILES = ['a.txt', 'b.txt', 'c.txt', 'd.txt'];

/** Four files that are not staged, and one that is. */
function shop(world: World, list?: string) {
  const repo = world.repo('shop');
  if (list) repo.write('TODO.md', list);
  for (const file of [...FILES, 'src/one.txt', 'src/two.txt', 'e.txt']) repo.write(file, 'old\n');
  repo.commit('feat: start');
  repo.write('e.txt', 'staged\n');
  repo.git('add', 'e.txt');
  for (const file of FILES) repo.write(file, `new ${file}\n`);
  return repo;
}

const parts = (page: Page) => page.locator('.change-part');
const row = (name: string) => `[data-key="row ${name}"]`;

/** The first part of the changes, its button, and the names under which both parts are filmed. */
async function changes(page: Page) {
  const first = parts(page).first();
  await expect(first.locator(row('b.txt'))).toBeVisible();
  const watched = { part: await named(first, 'part'), below: await named(parts(page).last(), 'below') };
  return { first, watched, button: first.locator('.change-part__fold') };
}

test('a part is pushed open and shut, and what is below moves along', async ({ page, world }) => {
  await open(page, world, [shop(world)]);
  const { first, watched, button } = await changes(page);
  const words = await first.innerText();
  await slowDown(page);

  const shut = await film(page, watched, () => button.click());
  expect(between(shut.part, 'height')).toBeGreaterThan(2);
  expect(between(shut.below, 'top')).toBeGreaterThan(2);
  // At no time is there a hole between the two, nor do they cover each other.
  const spaces = shut.part.map((part, at) => shut.below[at]!.top - part!.bottom);
  expect(Math.max(...spaces) - Math.min(...spaces)).toBeLessThanOrEqual(1);

  // Folded, it is not there: neither for the keyboard nor for a screen reader.
  await expect(button).toHaveAttribute('aria-expanded', 'false');
  await expect(first.locator('.unfold')).toHaveCount(0);

  const opened = await film(page, watched, () => button.click());
  expect(between(opened.part, 'height')).toBeGreaterThan(2);
  expect(lastOf(opened.part, 'height')).toBeCloseTo(firstOf(shut.part, 'height'), 0);
  expect(await first.innerText()).toBe(words);
  await expect(page.locator('[data-gliding]')).toHaveCount(0);

  // The keys that press a button do the same.
  await button.focus();
  expect(between((await film(page, watched, () => page.keyboard.press('Enter'))).part, 'height')).toBeGreaterThan(2);
});

for (const [who, still] of [
  ['the setting', withoutMotion],
  ['the system', (page: Page) => page.emulateMedia({ reducedMotion: 'reduce' })],
] as const) {
  test(`without motion everything is in its place at once, and the same is there: ${who}`, async ({ page, world }) => {
    await open(page, world, [shop(world)]);
    const { first } = await changes(page);
    const words = await first.innerText();
    await still(page);
    const { watched, button } = await changes(page);
    await slowDown(page);
    const shut = await film(page, watched, () => button.click());
    const opened = await film(page, watched, () => button.click());
    for (const { part, below, moving } of [shut, opened]) {
      expect(firstOf(part, 'height')).not.toBe(lastOf(part, 'height'));
      expect(between(part, 'height')).toBe(0);
      expect(between(below, 'top')).toBe(0);
      expect(moving.flat()).toEqual([]);
    }
    expect(await first.innerText()).toBe(words);

    const staged = await film(page, { row: row('b.txt'), next: row('c.txt') }, async () => {
      await page.getByRole('button', { name: 'Stage b.txt', exact: true }).click();
      await expect(parts(page).last().locator(row('b.txt'))).toBeVisible();
    });
    expect(firstOf(staged.row, 'top')).not.toBe(lastOf(staged.row, 'top'));
    expect([between(staged.row, 'top'), between(staged.next, 'top')]).toEqual([0, 0]);
    expect(staged.moving.flat()).toEqual([]);

    // Not for a single picture either: a page that is not there for a moment blinks.
    const menu = page.locator('.context-menu');
    const question = page.getByRole('dialog');
    const steps = {
      'a menu': async () => {
        await first.locator(row('c.txt')).click({ button: 'right' });
        await expect(menu).toBeVisible();
      },
      'no menu': async () => {
        await page.keyboard.press('Escape');
        await expect(menu).toBeHidden();
      },
      'a question': async () => {
        await page.getByRole('button', { name: 'Discard changes in c.txt' }).click();
        await expect(question).toBeVisible();
      },
      'no question': async () => {
        await question.getByRole('button', { name: 'Cancel' }).click();
        await expect(question).toHaveCount(0);
      },
      'another page': async () => {
        await openView(page, 'History');
        await expect(page.getByRole('list', { name: 'Files in this commit' })).toBeVisible();
      },
    };
    for (const [name, step] of Object.entries(steps)) expect((await film(page, {}, step)).moving.flat(), name).toEqual([]);
  });
}

test('a second click turns it round, and during the movement everything can be used', async ({ page, world, ui }) => {
  await open(page, world, [shop(world)]);
  const { first, watched, button } = await changes(page);
  const box = first.locator('.unfold');
  const height = () => first.evaluate((element) => element.getBoundingClientRect().height);
  const whole = await height();
  await slowDown(page, 2_000);

  // Halfway shut: it can still be seen, but nobody can use it any more.
  await button.click();
  await halfway(page);
  const middle = await height();
  expect(middle).toBeLessThan(whole - 10);
  expect(await box.evaluate((element: HTMLElement) => element.inert)).toBe(true);
  if (process.env.SCREENSHOTS) await page.screenshot({ path: `${process.env.SCREENSHOTS}/${ui}-smooth-halfway.png` });

  // It goes back from there, not from the end.
  await button.click();
  await expect(button).toHaveAttribute('aria-expanded', 'true');
  expect(await height()).toBeGreaterThan(middle - 10);
  await halfway(page);
  await first.locator(row('a.txt')).getByRole('button', { name: /a\.txt/ }).first().click();
  await expect(page.getByText('new a.txt')).toBeVisible();
  expect(await height()).toBeLessThan(whole);
  await goOn(page);
  await settled(page);
  expect(await height()).toBeCloseTo(whole, 0);

  // Several clicks, faster than anything can move, end where the last one leads to.
  const many = await film(page, watched, async () => {
    for (let time = 0; time < 4; time++) await button.click();
  });
  expect(lastOf(many.part, 'height')).toBeCloseTo(whole, 0);
  await expect(button).toHaveAttribute('aria-expanded', 'true');
  expect(await box.evaluate((element: HTMLElement) => element.inert)).toBe(false);
});

test('what folds gives the focus back to its button', async ({ page, world }) => {
  await open(page, world, [shop(world)]);
  const { first, button } = await changes(page);
  const file = first.locator(row('b.txt')).getByRole('button').first();
  await slowDown(page, 2_000);
  // Folded by something else than the mouse, which would take the focus along.
  await file.click();
  await expect(file).toBeFocused();
  await button.evaluate((element: HTMLElement) => element.click());
  await expect(button).toBeFocused();
  await page.keyboard.press('Tab');
  // Whatever comes next, it is not in the part that is about to shut.
  expect(await page.evaluate(() => document.activeElement!.closest('.unfold[inert]'))).toBeNull();
});

test('rows slide to their new places, also into another list', async ({ page, world, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await changes(page);
  await slowDown(page);
  const moved = await film(page, { row: row('b.txt'), next: row('c.txt') }, async () => {
    await page.getByRole('button', { name: 'Stage b.txt', exact: true }).click();
    await expect(parts(page).last().locator(row('b.txt'))).toBeVisible();
  });
  expect(between(moved.row, 'top')).toBeGreaterThan(2);
  expect(between(moved.next, 'top')).toBeGreaterThan(2);
  await check(page, `${ui}-smooth-staged`);

  // What is gone fades in its place. It is only a picture, and nobody finds it.
  await page.getByRole('button', { name: 'Discard changes in c.txt' }).click();
  await slowDown(page, 3_000);
  await page.getByRole('dialog').getByRole('button', { name: 'Discard changes' }).click();
  const picture = page.locator('.gone-row');
  await expect(picture).toHaveCount(1);
  expect(await picture.evaluate((element: HTMLElement) => [element.inert, element.ariaHidden, element.dataset.key])).toEqual([true, 'true', undefined]);
  await expect(parts(page).first().getByRole('listitem')).toHaveCount(2);
  await settled(page);
  await expect(picture).toHaveCount(0);
});

test('nothing glides when somebody types, uses the arrow keys, or does nothing at all', async ({ page, world }) => {
  const repo = shop(world, ['# To do', '', '- [ ] Paging', '- [ ] Export as a spreadsheet', '- [ ] Describe the interface', ''].join('\n'));
  repo.write('src/one.txt', 'new\n');
  repo.write('src/two.txt', 'new\n');
  await open(page, world, [repo]);
  const { first, watched } = await changes(page);
  await slowDown(page);

  // News from outside
  const news = await film(page, watched, async () => {
    repo.write('another.txt', 'new\n');
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(first.locator(row('another.txt'))).toBeVisible();
  });
  expect(firstOf(news.part, 'height')).not.toBe(lastOf(news.part, 'height'));
  expect(between(news.part, 'height')).toBe(0);

  // A folder in the tree: the arrow key folds it at once, a click pushes the rows below up.
  await page.getByRole('button', { name: 'Folders', exact: true }).click();
  const folder = first.getByRole('treeitem', { name: /^src/ });
  await expect(folder).toHaveAttribute('aria-expanded', 'true');
  await folder.focus();
  const byKey = await film(page, watched, () => page.keyboard.press('ArrowLeft'));
  await expect(folder).toHaveAttribute('aria-expanded', 'false');
  expect(firstOf(byKey.part, 'height')).not.toBe(lastOf(byKey.part, 'height'));
  expect(between(byKey.part, 'height')).toBe(0);
  const byClick = await film(page, watched, () => folder.click());
  await expect(folder).toHaveAttribute('aria-expanded', 'true');
  expect(between(byClick.part, 'height')).toBeGreaterThan(2);

  // Results of a search
  await openView(page, 'Board');
  const find = page.getByRole('combobox', { name: 'Find cards' });
  await find.click();
  const card = await named(page.locator('[data-key^="card "]').filter({ hasText: 'Describe the interface' }), 'card');
  // Each letter can take cards away, and the others jump to their new places every time.
  const tops: number[] = [];
  for (const letter of 'describe') {
    const found = await film(page, { card }, () => page.keyboard.press(letter));
    expect(between(found.card, 'top'), letter).toBe(0);
    expect(found.moving.flat(), letter).toEqual([]);
    tops.push(firstOf(found.card, 'top'), lastOf(found.card, 'top'));
  }
  await expect(page.locator('.card-open').filter({ visible: true })).toHaveCount(1);
  expect(tops[0]).not.toBe(tops.at(-1));
});

test('a folded text opens in the same way, and what is long only fades', async ({ page, world, ui }) => {
  await open(page, world, [world.repo('shop')]);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'About' }).click();
  const folded = (name: string | RegExp) => page.locator('details').filter({ has: page.locator('summary').getByText(name) });
  const license = folded('Full text of the licence');
  const text = page.getByRole('region', { name: 'Full text of the licence' });
  const part = await named(license, 'license');
  await slowDown(page);
  const opened = await film(page, { part }, async () => {
    await license.locator('summary').click();
    // It is asked for only now, and the part grows with it.
    await expect(text).toBeVisible();
  });
  expect(between(opened.part, 'height')).toBeGreaterThan(2);
  await check(page, `${ui}-smooth-details`);
  await license.locator('summary').focus();
  const shut = await film(page, { part }, () => page.keyboard.press('Enter'));
  expect(between(shut.part, 'height')).toBeGreaterThan(2);
  await expect(license).not.toHaveAttribute('open');
  await expect(text).toBeHidden();
  expect(lastOf(shut.part, 'height')).toBeCloseTo(firstOf(opened.part, 'height'), 0);

  // Hundreds of rows
  const needed = folded(/that these need$/);
  await needed.locator('summary').click();
  await expect(needed.getByRole('listitem').first()).toBeVisible();
  await settled(page);
  await needed.locator('summary').click();
  await settled(page);
  const long = { part: await named(needed, 'needed'), box: '[data-film="needed"] > .unfold' };
  const all = await film(page, long, () => needed.locator('summary').click());
  expect(between(all.part, 'height')).toBe(0);
  // With so many rows, a busy computer draws only one or two pictures on the way.
  expect(faded(all.box)).toBeGreaterThan(0);
  // For whoever reads the report: the longest time between two pictures. A busy computer needs longer, so it decides nothing.
  const longest = Math.max(...all.at.slice(1).map((at, before) => at - all.at[before]!));
  test.info().annotations.push({ type: 'longest picture', description: `${Math.round(longest)} ms for ${await needed.getByRole('listitem').count()} rows` });
});

test('another page fades in', async ({ page, world }) => {
  await open(page, world, [shop(world)]);
  await changes(page);
  await slowDown(page, 3_000);
  await openView(page, 'History');
  await expect(page.getByRole('list', { name: 'Files in this commit' })).toBeVisible();
  await expect.poll(() => fading(page)).toBeGreaterThan(0);
  await settled(page);
  expect(await fading(page)).toBe(0);
});

test.describe('the form for a new task', () => {
  test.beforeEach(async ({ page, world }) => {
    world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
    world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
    await open(page, world, [shop(world)]);
    const { projects } = await call(page, 'GET', '/projects');
    await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], agent_policy: 'allow' });
    await page.reload();
    await openView(page, 'Tasks');
    await slowDown(page);
  });

  test('the check slides open while Start task stays in place', async ({ page, ui }) => {
    // In one column the height is independent of the model picker beside it.
    await page.setViewportSize({ width: 860, height: 720 });
    const begin = page.getByRole('button', { name: 'Start task', exact: true });
    const more = page.getByRole('checkbox', { name: 'Run a check' });
    const command = page.getByRole('textbox', { name: 'Command' });
    await page.getByRole('group', { name: 'Permissions' }).getByRole('button', { name: 'Ask me' }).click();
    const watched = { begin: await named(begin, 'begin'), after: await named(page.locator('.new-task__parts > .unfold'), 'after') };
    const below = async (act: () => Promise<unknown>) => {
      const seen = await film(page, watched, act);
      expect(lastOf(seen.begin, 'top')).toBeCloseTo(firstOf(seen.begin, 'top'), 0);
      return seen.after;
    };

    const opened = await below(() => more.click());
    await expect(command).toBeVisible();
    expect(lastOf(opened, 'height')).toBeGreaterThan(firstOf(opened, 'height'));
    expect(between(opened, 'height')).toBeGreaterThan(2);
    await check(page, `${ui}-smooth-task`);

    // With the space bar, too. What was written is still there when it opens again.
    await command.fill('npm test');
    await more.focus();
    const shut = await below(() => page.keyboard.press(' '));
    expect(between(shut, 'height')).toBeGreaterThan(2);
    expect(lastOf(shut, 'height')).toBeCloseTo(firstOf(opened, 'height'), 0);
    await expect(command).toHaveCount(0);
    await more.click();
    await expect(command).toHaveValue('npm test');

    // All of it goes, together with what is open in it.
    const without = await below(() => page.getByRole('group', { name: 'Permissions' }).getByRole('button', { name: 'Plan', exact: true }).click());
    expect(between(without, 'height')).toBeGreaterThan(2);
    await expect(more).toHaveCount(0);
  });
});
