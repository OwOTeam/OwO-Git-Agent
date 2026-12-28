import { realpathSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { list, parts, placeOf, user, write } from './atWork';
import { check } from './checks';
import { widths } from './phones';
import { expect, test, type Repo, type World } from './world';
import { desk, desks, dismissQuota, says } from './workshop';

const TEAMS = 'Which conversation’s team to show';
const teamsOf = (page: Page) => page.getByRole('group', { name: TEAMS, exact: true }).getByRole('button');

/** The record of a conversation that leads others and has ended. */
const recordIn = (world: World, repo: Repo) => {
  const cwd = realpathSync(repo.path);
  return (id: string, title: string, [first, ...rest]: object[]) =>
    write(join(placeOf(world, cwd), `${id}.jsonl`), [{ type: 'custom-title', customTitle: `[done-PM] ${title}` }, { ...first, cwd }, ...rest]);
};

test('teams with the same name are told apart, and one that goes on in a new record stays', async ({ page, world, ui }) => {
  const repo = await desks(page, world);
  await expect(page.getByText(TEAMS)).toHaveCount(0);
  const record = recordIn(world, repo);
  const shared = [user(160, 'Then the pictures'), says(150, 't2', 'They are there, too.')];
  record('tablet', 'Notepad 2.0', [user(170, 'Bring the notepad to the tablet'), says(165, 't1', 'It runs on the tablet.'), ...shared]);

  // Only a second one needs more than the name.
  const teams = teamsOf(page);
  await expect(teams).toHaveCount(2, { timeout: 15_000 });
  await expect(page.getByText(TEAMS)).toBeVisible();
  await expect(teams.filter({ hasText: /^Notepad 2\.0, since .*\d/ })).toHaveCount(1);
  const other = teams.filter({ hasText: /^Notepad 2\.0, until .*\d/ });
  const before = (await other.textContent())!;
  await other.click();
  await expect(other).toHaveAttribute('aria-pressed', 'true');
  await expect(desk(page, before)).toBeVisible();

  // Its agent goes on in a new record, which begins with a copy of the last messages.
  record('phone', 'Notepad 2.0', [...shared, user(40, 'Now the phone'), says(10, 't3', 'It runs on the **phone**.\n\nOpen:\n- the pictures\n- the sounds')]);
  await expect(other).not.toHaveText(before, { timeout: 15_000 });
  await expect(teams).toHaveCount(2);
  await expect(other).toHaveAttribute('aria-pressed', 'true');
  await desk(page, (await other.textContent())!).getByRole('button').click();
  const card = page.getByRole('dialog', { name: /^Notepad 2\.0, until/ });
  // As it is meant, without the signs of Markdown.
  await expect(card).toContainText('It runs on the phone.');
  await expect(card.getByRole('listitem').filter({ hasText: /^the pictures$/ })).toHaveCSS('list-style-type', 'disc');
  await check(page, `${ui}-desks-last-words`);
  await page.keyboard.press('Escape');

  await dismissQuota(page);
  await page.getByRole('region', { name: 'For you' }).getByRole('button', { name: 'Open “Icons for the places”' }).click();
  await expect(other).toHaveAttribute('aria-pressed', 'false');
  await expect(page.getByRole('dialog', { name: 'Icons for the places' })).toBeVisible();
  await page.keyboard.press('Escape');

  // The list has it once, too.
  await parts(page).getByRole('button', { name: 'Conversations' }).click();
  await expect(list(page, 'Claude Code').getByRole('button', { name: /^Notepad 2\.0/ })).toHaveCount(2);
});

test('the choice of a team says what it is for, also with long names', async ({ page, world, ui }) => {
  const repo = await desks(page, world);
  const record = recordIn(world, repo);
  const long = 'Everything the notepad needs before the first release, from the import of old notes to the printed page';
  record('early', long, [user(170, 'Begin with the import'), says(165, 'n1', 'The import works.')]);
  record('late', long, [user(100, 'Go on with the printed page'), says(90, 'n2', 'It prints.')]);
  const teams = teamsOf(page);
  await expect(teams).toHaveCount(3, { timeout: 15_000 });
  const chosen = teams.filter({ hasText: /^Everything .*, until .*\d/ }).first();
  await chosen.click();
  await expect(chosen).toHaveAttribute('aria-pressed', 'true');
  for (const width of widths([1280, 860, 320])) {
    await page.setViewportSize({ width, height: 860 });
    const label = page.getByText(TEAMS);
    await label.scrollIntoViewIfNeeded();
    await expect(label).toBeVisible();
    // On a narrow page, there is no room beside it.
    const [words, first] = [(await label.boundingBox())!, (await teams.first().boundingBox())!];
    if (width === 320) expect(first.y).toBeGreaterThanOrEqual(words.y + words.height);
    await check(page, `${ui}-desks-teams-${width}`);
  }
});
