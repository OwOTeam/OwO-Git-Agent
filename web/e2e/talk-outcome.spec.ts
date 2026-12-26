import type { Locator, Page } from '@playwright/test';
import { details, list, LOOKS, parts } from './atWork';
import { check, colourOf, settled } from './checks';
import { mistakes } from './client';
import { outcomes, ROWS, WEEK } from './outcomes';
import { call, expect, open, openView, speak, test, type World } from './world';

const named = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const line = (page: Page, name: string) => list(page, 'Claude Code').getByRole('listitem').filter({ has: named(page, name) });
const labelIn = (row: Locator) => row.locator('.tag, .badge').first();
/** What somebody sees who rests on a label. */
const words = (page: Page) => page.locator('.tip__words');
const way = (page: Page, name: string) => page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name });

async function show(page: Page, world: World) {
  await open(page, world, [outcomes(world)]);
  await openView(page, 'Board');
  await parts(page).getByRole('button', { name: 'Conversations' }).click();
  await expect(line(page, 'Export the invoices')).toBeVisible();
}

test('the list says of each conversation how its last turn came out', async ({ page, world }) => {
  await show(page, world);
  await expect(list(page, 'Claude Code').getByRole('listitem')).toHaveCount(ROWS.length);
  for (const row of ROWS) {
    const label = labelIn(line(page, row.title));
    await expect(label, row.id).toHaveText(row.label);
    expect(await colourOf(label), row.id).toBe(row.colour);
    const why = line(page, row.title).locator('.actor__why');
    if ('why' in row) await expect(why).toHaveText(row.why);
    else await expect(why).toHaveCount(0);
  }

  // The tiles say the same, and so do both maps.
  await way(page, 'Tiles').click();
  for (const { title, label } of ROWS) await expect(labelIn(line(page, title))).toHaveText(label);
  await way(page, 'Map').click();
  const map = page.getByRole('region', { name: 'Map' });
  for (const arrangement of ['Mind map', 'Network']) {
    await page.getByRole('group', { name: 'Arrangement' }).getByRole('button', { name: arrangement }).click();
    for (const { title, label } of ROWS) {
      const box = map.locator('[data-box]').filter({ has: named(page, title) });
      await expect(labelIn(box), arrangement).toHaveText(label);
    }
  }
});

interface Came {
  state: string;
  doing: object;
}

test('the list and the desks never say different things', async ({ page, world }) => {
  await show(page, world);
  const { projects } = await call(page, 'GET', '/projects');
  const board = `/projects/${projects[0].id}/board`;
  // Read one after the other, somebody can have been quiet for a minute more.
  await expect(async () => {
    const work = await call(page, 'GET', `${board}/work`);
    expect(mistakes('WorkView', work)).toEqual([]);
    const { desks } = await call(page, 'GET', `${board}/desks?since=${WEEK()}`);
    const said = Object.fromEntries(work.actors.map(({ id, outcome }: { id: string; outcome: Came | null }) => [id, outcome && { state: outcome.state, doing: outcome.doing }]));
    const sitting = desks.map(({ id, spells }: { id: string; spells: Came[] }) => {
      const { state, doing } = spells.at(-1)!;
      return [id, state === 'working' || state === 'in_line' ? null : { state, doing }];
    });
    expect(said).toEqual(Object.fromEntries(sitting));
    // The helper has a desk as well.
    expect(desks).toHaveLength(ROWS.length + 1);
  }).toPass();
});

test('a label says what it means, to the mouse, the keyboard and a screen reader', async ({ page, world }) => {
  await show(page, world);
  const left = line(page, 'Number the pages');
  const name = named(page, 'Number the pages');
  const means = 'It has said its last words, but steps are left on its own list. Say a word, and it goes on.';
  await expect(name).toHaveAccessibleDescription(`Stopped with 3 steps left ${means}`);
  // What stands below the name is not read twice.
  await expect(named(page, 'Choose the paper')).toHaveAccessibleDescription('Waits for your answer Asked at the end: A4 or A5?');
  await expect(named(page, 'Test the printer')).toHaveAccessibleDescription('Working');

  await labelIn(left).hover();
  await expect(words(page)).toHaveText(means);
  await page.mouse.move(0, 0);
  await expect(words(page)).toHaveCount(0);

  // The keyboard comes to the name, not to the label.
  await left.getByRole('button').last().focus();
  await page.keyboard.press('Shift+Tab');
  await expect(name).toBeFocused();
  await expect(words(page)).toHaveText(means);
  await page.keyboard.press('Escape');
  await expect(words(page)).toHaveCount(0);
  await expect(name).toBeFocused();

  // The label is a part of the line, and a click on it opens the same.
  await labelIn(left).click();
  await expect(details(page, 'Number the pages')).toContainText(means);
  await page.mouse.move(0, 0);
  await page.keyboard.press('Escape');
  await expect(details(page, 'Number the pages')).toBeHidden();
  await expect(name).toBeFocused();
  // Nobody has asked for the words now. They would come after a moment.
  await page.waitForTimeout(600);
  await expect(words(page)).toHaveCount(0);
});

/** How far the words of a label are above the line on which the name beside it stands. */
const above = (row: Locator) =>
  row.evaluate((element) => {
    const lineOf = (area: Element) => {
      const text = document.createTreeWalker(area, NodeFilter.SHOW_TEXT).nextNode()!;
      const [holder, mark] = [document.createElement('span'), document.createElement('span')];
      // An empty box in a line stands on it.
      mark.style.display = 'inline-block';
      text.parentNode!.replaceChild(holder, text);
      holder.append(text, mark);
      return mark.getBoundingClientRect().bottom;
    };
    return lineOf(element.querySelector('.actor-thing')!) - lineOf(element.querySelector('.tag, .badge')!);
  });

test('the details explain it in words, and the labels there stand on their line', async ({ page, world }) => {
  await show(page, world);
  await named(page, 'Printing 2.0').click();
  const lead = details(page, 'Printing 2.0');
  const sent = (name: string) => lead.locator('.actor-thing__line').filter({ has: named(page, name) });
  await expect(labelIn(sent('Two sizes'))).toHaveText('Working');
  await settled(page);
  for (const name of ['Two sizes', 'Find the ends']) expect(Math.abs(await above(sent(name))), name).toBeLessThan(1);
  await page.reload();
  await openView(page, 'Board');

  // The helper asks as well, but the user has nothing to do with it.
  await named(page, 'Printing 2.0').click();
  await sent('Find the ends').getByRole('button').click();
  const helper = details(page, 'Find the ends');
  await expect(helper).toContainText('Asked at the end: There are two. Shall I name more?');
  const label = labelIn(helper.locator('.facts'));
  await expect(label).toHaveText('Stopped');
  expect(await colourOf(label)).toBe('grey');
  await page.keyboard.press('Escape');
  await expect(helper).toBeHidden();

  for (const [name, why] of [
    ['Fold the paper', 'its record does not say what came of it'],
    ['Draw the logo', 'a mark in its title, such as [WIP], says that the work goes on'],
    ['Export the invoices', 'The last thing you asked for is done'],
    ['Sort the drawers', 'It was stopped and has not gone on since.'],
    ['Print both sides', 'Asks you: Shall I print on both sides?'],
  ] as const) {
    await named(page, name).click();
    await expect(details(page, name)).toContainText(why);
    await page.keyboard.press('Escape');
    await expect(details(page, name)).toBeHidden();
  }
});

test('the usage notes say what the labels mean', async ({ page, world }) => {
  await show(page, world);
  await parts(page).getByRole('button').first().click();
  await page.getByRole('button', { name: 'How it works' }).click();
  await expect(page.getByRole('dialog')).toContainText('Orange means it is your turn.');
});

for (const { language, scheme, width } of LOOKS) {
  test(`every outcome looks right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await open(page, world, [outcomes(world)]);
    const { projects } = await call(page, 'GET', '/projects');
    await page.evaluate((project) => localStorage.setItem(`owo-board-part:${project}`, 'talks'), projects[0].id);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, language === 'zh-CN' ? '看板' : 'Board');
    await expect(page.locator('.actor')).toHaveCount(ROWS.length);
    const name = `${ui}-outcome-${language}-${scheme}-${width}`;
    await check(page, `${name}-list`);
    await labelIn(page.locator('.actor').filter({ has: named(page, 'Number the pages') })).hover();
    await expect(words(page)).toBeVisible();
    await check(page, `${name}-why`);
    await page.mouse.move(0, 0);
    const ways = page.locator('.actors__ways').getByRole('button');
    await ways.nth(1).click();
    await expect(page.locator('.actor-tiles > .actor')).toHaveCount(ROWS.length);
    await check(page, `${name}-tiles`);
    await named(page, 'Printing 2.0').click();
    await expect(page.locator('.actor-page .actor-thing__line').first()).toBeVisible();
    await check(page, `${name}-details`);
    await page.keyboard.press('Escape');
    await ways.nth(2).click();
    await page.locator('.talk-map__bar').getByRole('group').first().getByRole('button').nth(2).click();
    await expect(page.locator('.talk-free > li')).toHaveCount(ROWS.length);
    await check(page, `${name}-network`);
  });
}
